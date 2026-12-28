//! Transient, plane-local edits. Snapping belongs to the viewport; authored
//! coordinates are compared exactly here. Only the finished sketch is saved.
use crate::{
    Circle, Constraint, Line, Plane, Point, Profile, Rule, Sketch, Solution, Values,
    editing::explain,
};
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawTool {
    Line,
    Rectangle,
    Circle,
}

#[derive(Clone, Debug)]
pub struct Drawing {
    original: Sketch,
    draft: Draft,
    profile: Option<String>,
    values: Values,
    undo: VecDeque<Checkpoint>,
    redo: Vec<Checkpoint>,
}

#[derive(Clone, Debug)]
enum Checkpoint {
    Geometry(Sketch),
    Drivers(Values),
}

// An edit stages the sketch and allocation cursors together. History restores
// only geometry, so branching after undo never reassigns an accepted ID.
#[derive(Clone, Debug)]
struct Draft {
    sketch: Sketch,
    points: Ids,
    lines: Ids,
    circles: Ids,
    rules: Ids,
}

#[derive(Clone, Debug)]
struct Ids {
    prefix: &'static str,
    available: Arc<[u16]>,
    next: usize,
}

impl Ids {
    fn take(&mut self) -> Result<String, String> {
        let suffix = self
            .available
            .get(self.next)
            .ok_or("No more drawing IDs; finish and reopen the sketch")?;
        self.next += 1;
        Ok(format!("{}{suffix}", self.prefix))
    }
}

impl Drawing {
    /// `reserved` must include the sketch feature's ID and all session
    /// reservations, including objects deleted before opening this draft.
    pub fn new(sketch: Sketch, reserved: impl Fn(&str) -> bool) -> Self {
        let members: BTreeSet<_> = sketch.members().map(|(id, _)| id).collect();
        // The predicate may borrow the session. Snapshot a bounded supply of
        // free suffixes now, allowing for up to 4096 session reservations.
        let pool = |prefix: &'static str, count| Ids {
            prefix,
            available: (1..=8192u16)
                .filter(|i| {
                    let id = format!("{prefix}{i}");
                    !members.contains(id.as_str()) && !reserved(&id)
                })
                .take(count)
                .collect(),
            next: 0,
        };
        Self {
            original: sketch.clone(),
            profile: pool("sr", 1).take().ok(),
            values: Values::new(),
            draft: Draft {
                points: pool("sp", 4096),
                lines: pool("sl", 4096),
                circles: pool("sc", 4096),
                rules: pool("sk", 4096),
                sketch,
            },
            undo: VecDeque::new(),
            redo: Vec::new(),
        }
    }

    pub fn sketch(&self) -> &Sketch {
        &self.draft.sketch
    }

    /// Bind the accepted parameter snapshot for the lifetime of this draft.
    pub fn with_values(mut self, values: Values) -> Self {
        self.values = values;
        self
    }

    pub fn solution(&self) -> crate::Check<Solution> {
        self.sketch().solve(&self.values)
    }

    /// Add one dimension without changing prior drivers or sketch seeds.
    /// History crosses this checkpoint only after undoing rules that use it.
    pub fn add_driver(&mut self, id: String, value: f64) -> Result<(), String> {
        if self.values.contains_key(&id) || !value.is_finite() {
            return Err("Choose a new dimension with a finite length.".into());
        }
        self.solution().map_err(explain)?;
        self.record_history(Checkpoint::Drivers(self.values.clone()));
        self.values.insert(id, (crate::Unit::Mm, value));
        Ok(())
    }

    pub fn driver_count(&self) -> usize {
        self.values.len()
    }

    /// Conflicts remain local and undoable. While unresolved, the only
    /// permitted edits are removing a rule or navigating draft history.
    pub fn constrain(&mut self, rule: Rule) -> Result<String, String> {
        let mut next = self.draft.clone();
        let id = next.rules.take()?;
        next.sketch = self
            .solution()
            .map_err(explain)?
            .constrained(
                Constraint {
                    id: id.clone(),
                    rule,
                },
                &self.values,
            )
            .map_err(explain)?;
        self.record(next)?;
        Ok(id)
    }

    pub fn remove_constraint(&mut self, id: &str) -> Result<(), String> {
        let mut next = self.draft.clone();
        let index = next
            .sketch
            .constraints
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| format!("Unknown constraint {id}"))?;
        if let Ok(solved) = self.solution() {
            next.sketch = solved.edit_seeds();
        } else if let Some(Checkpoint::Geometry(before)) = self.undo.back()
            && index == before.constraints.len()
            && next.sketch.constraints.len() == index + 1
            && next.sketch.constraints[..index] == before.constraints
        {
            // Removing the failed addition must also discard every seed
            // adjustment made solely for that proposal. Restore this draft
            // checkpoint, including any successful edits before the failure.
            next.sketch = before.clone();
            self.commit(next);
            return Ok(());
        }
        next.sketch.constraints.remove(index);
        self.record(next)
    }

    fn edit<T>(
        &mut self,
        apply: impl FnOnce(&mut Draft) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut next = self.draft.clone();
        // Snap, fix and draw in the visible frame. Opening or inspecting a
        // sketch must never rewrite seeds after a parameter edit.
        let solution = self.solution().map_err(explain)?;
        next.sketch = solution.sketch.clone();
        let result = apply(&mut next)?;
        // Resolve endpoint snaps at the displayed coordinates before
        // restoring the exact seed order for the next solve.
        solution.restore_seeds(&mut next.sketch);
        self.record(next)?;
        Ok(result)
    }

    fn record(&mut self, mut next: Draft) -> Result<(), String> {
        next.sketch
            .check_structure(
                "/sketch",
                "sketch",
                &mut BTreeSet::new(),
                &mut Default::default(),
            )
            .map_err(explain)?;
        // Editing in solved space can materialize driven coordinates. A
        // no-op or a repaired draft identical to the opening solution must
        // retain the exact original seeds, including their free anchors.
        if self.solution().is_ok_and(|s| s.edit_seeds() == next.sketch) {
            return Ok(());
        }
        if self
            .original
            .solve(&self.values)
            .is_ok_and(|s| s.edit_seeds() == next.sketch)
        {
            next.sketch = self.original.clone();
        }
        self.commit(next);
        Ok(())
    }

    fn commit(&mut self, next: Draft) {
        if next.sketch != self.draft.sketch {
            let old = std::mem::replace(&mut self.draft, next);
            self.record_history(Checkpoint::Geometry(old.sketch));
        }
    }

    fn record_history(&mut self, before: Checkpoint) {
        self.undo.push_back(before);
        if self.undo.len() > 64 {
            self.undo.pop_front();
        }
        self.redo.clear();
    }

    fn restore(&mut self, checkpoint: Checkpoint) -> Checkpoint {
        match checkpoint {
            Checkpoint::Geometry(sketch) => {
                Checkpoint::Geometry(std::mem::replace(&mut self.draft.sketch, sketch))
            }
            Checkpoint::Drivers(values) => {
                Checkpoint::Drivers(std::mem::replace(&mut self.values, values))
            }
        }
    }

    /// Change the datum plane while keeping all authored local coordinates.
    pub fn set_plane(&mut self, plane: Plane) -> Result<(), String> {
        self.edit(|d| {
            d.sketch.plane = plane;
            Ok(())
        })
    }

    /// Returns the line (first side of a rectangle) or circle to select.
    pub fn add(
        &mut self,
        tool: DrawTool,
        a: [f64; 2],
        b: [f64; 2],
        construction: bool,
    ) -> Result<String, String> {
        match tool {
            DrawTool::Line => self.edit(|d| {
                if a == b {
                    return Err("Choose distinct line endpoints".into());
                }
                let start = d.point(a)?;
                let end = d.point(b)?;
                d.line(&start, &end, construction)
            }),
            DrawTool::Rectangle => self.edit(|d| {
                if a[0] == b[0] || a[1] == b[1] {
                    return Err("Choose a nonzero rectangle width and height".into());
                }
                let p = d.point(a)?;
                let q = d.point([b[0], a[1]])?;
                let r = d.point(b)?;
                let s = d.point([a[0], b[1]])?;
                let first = d.line(&p, &q, construction)?;
                let right = d.line(&q, &r, construction)?;
                let opposite = d.line(&r, &s, construction)?;
                let left = d.line(&s, &p, construction)?;
                for rule in [
                    Rule::Horizontal {
                        line: first.clone(),
                    },
                    Rule::Vertical { line: right },
                    Rule::Horizontal { line: opposite },
                    Rule::Vertical { line: left },
                ] {
                    d.sketch.constraints.push(Constraint {
                        id: d.rules.take()?,
                        rule,
                    });
                }
                Ok(first)
            }),
            DrawTool::Circle => self.circle(a, (b[0] - a[0]).hypot(b[1] - a[1]), construction),
        }
    }

    pub fn circle(
        &mut self,
        center: [f64; 2],
        radius: f64,
        construction: bool,
    ) -> Result<String, String> {
        self.edit(|d| {
            let center = d.point(center)?;
            let id = d.circles.take()?;
            d.sketch.circles.push(Circle {
                id: id.clone(),
                center,
                radius,
                construction,
            });
            Ok(id)
        })
    }

    pub fn move_point(&mut self, id: &str, position: [f64; 2]) -> Result<(), String> {
        let mut next = self.draft.clone();
        next.sketch = self.solution().map_err(explain)?.moved(id, position)?;
        self.record(next)
    }

    pub fn radius(&mut self, id: &str, radius: f64) -> Result<(), String> {
        let mut next = self.draft.clone();
        next.sketch = self.solution().map_err(explain)?.resized(id, radius)?;
        self.record(next)
    }

    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        self.edit(|d| {
            let sketch = &mut d.sketch;
            if let Some(c) = sketch.constraints.iter().find(|c| references(&c.rule, id)) {
                return Err(format!("Constraint {} requires {id}", c.id));
            }
            let candidates = if let Some(i) = sketch.lines.iter().position(|l| l.id == id) {
                let line = sketch.lines.remove(i);
                vec![line.start, line.end]
            } else if let Some(i) = sketch.circles.iter().position(|c| c.id == id) {
                vec![sketch.circles.remove(i).center]
            } else if let Some(i) = sketch.points.iter().position(|p| p.id == id) {
                if attached(sketch, id) {
                    return Err(format!("Delete lines and circles using point {id} first"));
                }
                sketch.points.remove(i);
                return Ok(());
            } else {
                return Err(format!("Unknown point, line or circle {id}"));
            };
            sketch.profiles.retain(|p| !p.edges.iter().any(|e| e == id));
            for point in candidates {
                if !attached(sketch, &point)
                    && !sketch
                        .constraints
                        .iter()
                        .any(|c| references(&c.rule, &point))
                {
                    sketch.points.retain(|p| p.id != point);
                }
            }
            Ok(())
        })
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop_back() else {
            return false;
        };
        let current = self.restore(previous);
        self.redo.push(current);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let current = self.restore(next);
        self.undo.push_back(current);
        true
    }

    pub fn history_lengths(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    /// Preserve authored profiles, including candidates that still need work.
    pub fn finished(&self) -> Sketch {
        let mut sketch = self.sketch().clone();
        if sketch.profiles.is_empty()
            && let Some(id) = &self.profile
            && let Ok(solved) = self.solution()
            && let Ok(edges) = solved.contour()
        {
            sketch.profiles.push(Profile {
                id: id.clone(),
                edges,
            });
        }
        sketch
    }
}

impl Draft {
    fn point(&mut self, [u, v]: [f64; 2]) -> Result<String, String> {
        let mut matches = self.sketch.points.iter().filter(|p| p.u == u && p.v == v);
        if let Some(point) = matches.next() {
            if matches.next().is_some() {
                return Err(format!("Multiple points at ({u}, {v}); move one first"));
            }
            return Ok(point.id.clone());
        }
        let id = self.points.take()?;
        self.sketch.points.push(Point {
            id: id.clone(),
            u,
            v,
        });
        Ok(id)
    }

    fn line(&mut self, start: &str, end: &str, construction: bool) -> Result<String, String> {
        let id = self.lines.take()?;
        self.sketch.lines.push(Line {
            id: id.clone(),
            start: start.into(),
            end: end.into(),
            construction,
        });
        Ok(id)
    }
}

fn attached(sketch: &Sketch, id: &str) -> bool {
    sketch.lines.iter().any(|l| l.start == id || l.end == id)
        || sketch.circles.iter().any(|c| c.center == id)
}

fn references(rule: &Rule, id: &str) -> bool {
    match rule {
        Rule::Fixed { point } => point == id,
        Rule::Coincident { start, end } | Rule::Distance { start, end, .. } => {
            start == id || end == id
        }
        Rule::Horizontal { line } | Rule::Vertical { line } => line == id,
        Rule::Radius { circle, .. } | Rule::Diameter { circle, .. } => circle == id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Constraint;

    fn empty() -> Sketch {
        Sketch {
            plane: Plane::Xy,
            points: vec![],
            lines: vec![],
            circles: vec![],
            constraints: vec![],
            profiles: vec![],
        }
    }

    #[test]
    fn plane_shares_history_and_no_op_preserves_redo() {
        let mut d = Drawing::new(empty(), |_| false);
        d.circle([2., 3.], 4., false).unwrap();
        let xy = d.sketch().clone();
        d.set_plane(Plane::Xz).unwrap();
        d.set_plane(Plane::Yz).unwrap();
        assert!(d.undo());
        d.set_plane(Plane::Xz).unwrap();
        assert_eq!(d.history_lengths(), (2, 1));
        assert!(d.redo());
        assert_eq!(d.sketch().plane, Plane::Yz);
        assert!(d.undo() && d.undo());
        assert_eq!(d.sketch(), &xy);
        assert!(d.undo());
        assert_eq!(d.sketch(), &empty());
    }

    #[test]
    fn inline_length_and_rule_restore_the_solved_rectangle() {
        let mut d = Drawing::new(empty(), |_| false);
        d.add(DrawTool::Rectangle, [0., 0.], [20., 10.], false)
            .unwrap();
        d.add_driver("width".into(), 30.).unwrap();
        d.constrain(Rule::Distance {
            start: "sp1".into(),
            end: "sp2".into(),
            axis: crate::Direction::U,
            value: "width".into(),
        })
        .unwrap();
        let size = |d: &Drawing| {
            d.finished()
                .solve(&d.values)
                .unwrap()
                .extrusion_size("sr1")
                .unwrap()
        };
        assert_eq!(size(&d), [30., 10.]);
        assert!(d.undo() && d.undo());
        assert_eq!(d.driver_count(), 0);
        assert_eq!(size(&d), [20., 10.]);
        assert!(d.redo() && d.redo());
        assert_eq!(size(&d), [30., 10.]);
        assert!(d.undo() && d.undo());
        d.add_driver("width".into(), 42.).unwrap();
        assert!(!d.redo());
    }

    #[test]
    fn rectangle_is_one_edit_and_finishing_is_repeatable() {
        let mut d = Drawing::new(empty(), |id| id == "sr1");
        let a = [7., 2.];
        let b = [-2., 5.];
        let first = d.add(DrawTool::Rectangle, a, b, false).unwrap();
        let s = d.sketch();
        assert_eq!(s.points.len(), 4);
        assert_eq!(s.lines.len(), 4);
        assert_eq!(s.lines[0].id, first);
        for i in 0..4 {
            assert_eq!(s.lines[i].end, s.lines[(i + 1) % 4].start);
        }
        assert!(s.profiles.is_empty());
        let closed = d.finished();
        assert_eq!(d.solution().unwrap().freedom, 4);
        assert_eq!(closed.profiles[0].id, "sr2");
        assert_eq!(closed.profiles[0].edges, s.contour().unwrap());
        assert_eq!(closed, d.finished());
        assert!(d.undo());
        assert_eq!(d.sketch(), &empty());
        assert!(d.redo());
        assert_eq!(d.finished(), closed);
        let mut reopened = Drawing::new(closed.clone(), |_| false);
        reopened.move_point("sp1", [8., 2.]).unwrap();
        assert_eq!(reopened.finished().profiles, closed.profiles);
        reopened
            .remove_constraint(&closed.constraints[0].id)
            .unwrap();
        reopened.delete(&first).unwrap();
        assert!(reopened.finished().profiles.is_empty());
        assert_eq!(reopened.sketch().points.len(), 4);
    }

    #[test]
    fn circle_entry_matches_pointer_and_reuses_construction_endpoint() {
        let mut d = Drawing::new(empty(), |_| false);
        d.add(DrawTool::Line, [0., 0.], [1., 1.], true).unwrap();
        let mut exact = d.clone();
        let circle = d.add(DrawTool::Circle, [1., 1.], [4., 5.], false).unwrap();
        assert_eq!(circle, exact.circle([1., 1.], 5., false).unwrap());
        assert_eq!(d.finished(), exact.finished());
        assert_eq!(
            d.finished().profiles[0].edges,
            std::slice::from_ref(&circle)
        );
        assert_eq!(d.sketch().points.len(), 2);
        assert!(d.delete("sp2").is_err());
        d.radius(&circle, 0.05).unwrap();
        assert_eq!(d.sketch().circles[0].radius, 0.05);
        d.delete(&circle).unwrap();
        assert_eq!(d.sketch().points.len(), 2);
        assert!(d.finished().profiles.is_empty());
    }

    #[test]
    fn line_endpoints_close_without_a_solver_and_can_be_repaired() {
        let mut d = Drawing::new(empty(), |_| false);
        let a = [0., 0.];
        let b = [6., 0.];
        let c = [0., 4.];
        d.add(DrawTool::Line, a, b, false).unwrap();
        d.add(DrawTool::Line, b, c, false).unwrap();
        assert!(d.finished().profiles.is_empty());
        d.add(DrawTool::Line, c, a, false).unwrap();
        let triangle = d.finished();
        assert_eq!(triangle.points.len(), 3);
        assert_eq!(triangle.profiles[0].edges.len(), 3);
        d.move_point("sp3", [3., 0.]).unwrap();
        assert!(d.finished().profiles.is_empty());
        d.move_point("sp3", c).unwrap();
        assert_eq!(d.finished(), triangle);
    }

    #[test]
    fn distinct_nearby_points_can_collapse_but_ambiguous_reuse_fails() {
        let mut d = Drawing::new(empty(), |_| false);
        let origin = [0., 0.];
        d.add(DrawTool::Line, origin, [f64::EPSILON, 0.], false)
            .unwrap();
        assert_eq!(d.sketch().points.len(), 2);
        d.move_point("sp2", origin).unwrap();
        assert!(d.finished().profiles.is_empty());
        assert!(d.circle(origin, 1., true).is_err());
        assert!(d.add(DrawTool::Line, [3., 4.], origin, false).is_err());
        assert_eq!(d.sketch().points.len(), 2);
        assert_eq!(d.history_lengths(), (2, 0));
    }

    #[test]
    fn invalid_edits_do_not_consume_ids_or_history() {
        let mut d = Drawing::new(empty(), |_| false);
        let a = [0., 0.];
        let circle = d.circle(a, 5., false).unwrap();
        let before = d.sketch().clone();
        d.radius(&circle, 1.).unwrap();
        assert!(d.undo());
        assert!(d.add(DrawTool::Line, a, a, false).is_err());
        assert!(d.add(DrawTool::Rectangle, a, [0., 1.], true).is_err());
        assert!(d.add(DrawTool::Rectangle, a, [1., 1001.], false).is_err());
        assert!(d.move_point("sp1", [f64::NAN, 1.]).is_err());
        assert!(d.radius(&circle, f64::INFINITY).is_err());
        assert!(d.circle([1., 2.], 0.049, false).is_err());
        assert!(d.delete("missing").is_err());
        assert_eq!(d.sketch(), &before);
        assert_eq!(d.history_lengths(), (1, 1));
        assert!(d.redo());
        assert_eq!(d.circle([1., 2.], 1., true).unwrap(), "sc2");
        assert_eq!(d.sketch().circles[1].center, "sp2");
        assert!(d.sketch().circles[1].construction);
    }

    #[test]
    fn ids_survive_deletion_and_branching_across_entity_kinds() {
        let mut sketch = empty();
        sketch.points.push(Point {
            id: "sl1".into(),
            u: 9.,
            v: 9.,
        });
        let reserved = ["sl2", "sp1", "sp3", "sc1"];
        let mut d = Drawing::new(sketch, |id| reserved.contains(&id));
        d.delete("sl1").unwrap();
        let a = [0., 0.];
        let b = [1., 1.];
        let first = d.add(DrawTool::Line, a, b, false).unwrap();
        assert_eq!(first, "sl3");
        assert_eq!(d.sketch().lines[0].start, "sp2");
        assert_eq!(d.sketch().lines[0].end, "sp4");
        d.delete(&first).unwrap();
        assert_eq!(d.sketch(), &empty());
        assert_eq!(d.add(DrawTool::Line, a, b, false).unwrap(), "sl4");
        assert!(d.undo());
        assert_eq!(d.add(DrawTool::Line, a, b, false).unwrap(), "sl5");
        assert!(!d.redo());
        assert_eq!(d.sketch().lines[0].start, "sp7");
        assert_eq!(d.circle(a, 2., true).unwrap(), "sc2");
    }

    #[test]
    fn deletion_keeps_rules_their_points_and_unrelated_profiles() {
        let mut d = Drawing::new(empty(), |_| false);
        let edge = d.add(DrawTool::Line, [0., 0.], [1., 0.], false).unwrap();
        let circle = d.circle([4., 5.], 1., false).unwrap();
        let mut s = d.sketch().clone();
        s.profiles = vec![
            Profile {
                id: "side".into(),
                edges: vec![edge.clone()],
            },
            Profile {
                id: "hole".into(),
                edges: vec![circle.clone()],
            },
        ];
        s.constraints = vec![
            Constraint {
                id: "anchor".into(),
                rule: Rule::Fixed {
                    point: "sp1".into(),
                },
            },
            Constraint {
                id: "size".into(),
                rule: Rule::Diameter {
                    circle: circle.clone(),
                    value: "width".into(),
                },
            },
        ];
        let mut d = Drawing::new(s.clone(), |_| false)
            .with_values(Values::from([("width".into(), (crate::Unit::Mm, 2.))]));
        assert!(d.delete(&circle).is_err());
        d.delete(&edge).unwrap();
        assert!(d.delete("sp1").is_err());
        assert_eq!(
            d.sketch().points,
            [s.points[0].clone(), s.points[2].clone()]
        );
        assert_eq!(d.finished().profiles, s.profiles[1..]);
        assert_eq!(d.sketch().constraints, s.constraints);
        assert!(d.undo());
        assert_eq!(d.sketch(), &s);
    }

    #[test]
    fn scalar_limit_rejects_the_whole_rectangle_and_history_is_bounded() {
        let mut d = Drawing::new(empty(), |_| false);
        for i in 0..9 {
            d.circle([i as f64, 0.], 2., true).unwrap();
        }
        let before = d.sketch().clone();
        assert!(
            d.add(DrawTool::Rectangle, [1., 1.], [2., 2.], true)
                .is_err()
        );
        assert_eq!(d.sketch(), &before);
        for i in 1..=70 {
            d.move_point("sp1", [0., i as f64]).unwrap();
        }
        assert_eq!(d.history_lengths(), (64, 0));
        for _ in 0..64 {
            assert!(d.undo());
        }
        assert!(!d.undo());
        assert_eq!(d.sketch().points[0].v, 6.);
        assert_eq!(d.history_lengths(), (0, 64));
    }
}
