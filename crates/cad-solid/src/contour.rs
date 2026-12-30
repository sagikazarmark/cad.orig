//! Opt-in checks on supplied UV coordinates. An unfinished sketch may still be saved.
use super::{Check, Diagnostic, Point, Profile, Rule, Sketch, Solution, compile::name};
use std::collections::{BTreeMap, BTreeSet};

const MAX_LINES: usize = 16;
const JOIN_TOLERANCE: f64 = 1e-7;
// In mm, independent of display scale. This never joins distinct point IDs.
const CLEARANCE: f64 = 1e-6;

impl Solution {
    /// Boundary endpoints after merging explicit coincidence chains.
    pub fn open_ends(&self) -> Vec<&Point> {
        let s = &self.sketch;
        let mut vertices = BTreeMap::new();
        let mut counts = BTreeMap::new();
        for line in s.lines.iter().filter(|l| !l.construction) {
            for id in [&line.start, &line.end] {
                if let Some(point) = s.points.iter().find(|p| &p.id == id)
                    && let Ok(vertex) = s.contour_vertex(point, &mut vertices)
                {
                    let (_, n) = counts.entry(&vertex.id).or_insert((vertex, 0));
                    *n += 1;
                }
            }
        }
        counts
            .into_values()
            .filter_map(|(p, n)| (n == 1).then_some(p))
            .collect()
    }

    /// Include rounding from the constraint arithmetic at the edge length limit.
    pub fn contour(&self) -> Check<Vec<String>> {
        self.sketch.check_contour_budget()?;
        self.sketch.trace_contour(None, Some(self))
    }

    pub(super) fn profile_contour(&self, id: &str) -> Check<Vec<String>> {
        self.sketch.trace_profile(id, Some(self))
    }
}

impl Sketch {
    /// Trace all non-construction geometry as one simple loop. Start with the
    /// first boundary line in sketch order, following its start to its end.
    /// Lines connect in either direction by shared ID or a chain of explicit
    /// coincidences. Each component must already fit within 1e-7 mm per
    /// axis; this check does not solve the sketch. A circle returns just its ID.
    pub fn contour(&self) -> Result<Vec<String>, Diagnostic> {
        self.check_contour_budget()?;
        self.trace_contour(None, None)
    }

    /// Trace only this profile. Its edge list must already follow the loop,
    /// up to rotation and reversal. Return the same ordering as `contour`
    /// would give with only these edges in the sketch.
    pub fn profile_contour(&self, id: &str) -> Result<Vec<String>, Diagnostic> {
        self.trace_profile(id, None)
    }

    fn trace_profile(&self, id: &str, solution: Option<&Solution>) -> Check<Vec<String>> {
        self.check_contour_budget()?;
        self.check_contour_id(id, "/profiles")?;
        let Some(profile) = self.profiles.iter().find(|p| p.id == id) else {
            return Err(Diagnostic::error(
                "/profiles",
                "contour.reference",
                format!("{id} is not a profile; select a profile in this sketch"),
            ));
        };
        self.trace_contour(Some(profile), solution)
    }

    // Bound namespace and coincidence scans even when called before structural
    // validation. These are the sketch container limits, independent of MAX_LINES.
    fn check_contour_budget(&self) -> Check<()> {
        if self.points.len() > 16
            || self.lines.len() > 32
            || self.circles.len() > 16
            || self.constraints.len() > 48
            || self.profiles.len() > 16
        {
            return Err(Diagnostic::error(
                "",
                "contour.limit",
                "Use ≤16 points, 32 lines, 16 circles, 48 constraints and 16 profiles",
            ));
        }
        Ok(())
    }

    // Public callers can supply raw sketches. Check the namespace for each
    // ID we use, without requiring unrelated geometry to be complete.
    fn check_contour_id(&self, id: &str, path: &str) -> Check<()> {
        if !name(id) || self.members().filter(|(other, _)| *other == id).count() > 1 {
            return Err(Diagnostic::error(
                path,
                "contour.reference",
                format!("Use a unique local ID of 1–32 ASCII letters, digits or _: {id:.32}"),
            ));
        }
        Ok(())
    }

    fn contour_point(&self, id: &str, owner: &str) -> Check<&Point> {
        self.check_contour_id(id, "/points")?;
        let Some(p) = self.points.iter().find(|p| p.id == id) else {
            return Err(Diagnostic::error(
                "/points",
                "contour.reference",
                format!("{owner}: replace {id} with a point in this sketch"),
            ));
        };
        if ![p.u, p.v].iter().all(|v| (-1000.0..=1000.0).contains(v)) {
            return Err(Diagnostic::error(
                "/points",
                "contour.degenerate",
                format!("{id}: use finite U and V coordinates within ±1000 mm"),
            ));
        }
        Ok(p)
    }

    // Choose a stable representative independent of edge order. Check the
    // spread of the whole component, including intermediate points outside
    // the profile: pairwise residuals alone can accumulate across a chain.
    pub(super) fn contour_vertex<'a>(
        &'a self,
        point: &'a Point,
        vertices: &mut BTreeMap<&'a str, &'a Point>,
    ) -> Check<&'a Point> {
        if self.constraints.is_empty() {
            return Ok(point);
        }
        if let Some(&vertex) = vertices.get(point.id.as_str()) {
            return Ok(vertex);
        }
        vertices.insert(&point.id, point);
        let mut pending = vec![point];
        let mut members = vec![point];
        let (mut min_u, mut max_u, mut min_v, mut max_v) = (point.u, point.u, point.v, point.v);
        while let Some(current) = pending.pop() {
            for c in &self.constraints {
                let Rule::Coincident { start, end } = &c.rule else {
                    continue;
                };
                let other = if start == &current.id {
                    end
                } else if end == &current.id {
                    start
                } else {
                    continue;
                };
                self.check_contour_id(&c.id, "/constraints")?;
                if start == end {
                    return Err(Diagnostic::error(
                        "/constraints",
                        "contour.reference",
                        format!("{}: select two distinct point IDs", c.id),
                    ));
                }
                let next = self.contour_point(other, &c.id)?;
                min_u = min_u.min(next.u);
                max_u = max_u.max(next.u);
                min_v = min_v.min(next.v);
                max_v = max_v.max(next.v);
                if max_u - min_u > JOIN_TOLERANCE || max_v - min_v > JOIN_TOLERANCE {
                    return Err(Diagnostic::error(
                        "/constraints",
                        "contour.unresolved",
                        format!(
                            "{}: keep the entire coincidence group at {start} and {end} within {JOIN_TOLERANCE} mm per axis",
                            c.id
                        ),
                    ));
                }
                if vertices.insert(&next.id, point).is_none() {
                    members.push(next);
                    pending.push(next);
                }
            }
        }
        let representative = *members.iter().min_by_key(|p| &p.id).unwrap();
        for member in members {
            vertices.insert(&member.id, representative);
        }
        Ok(representative)
    }

    fn trace_contour(
        &self,
        profile: Option<&Profile>,
        solution: Option<&Solution>,
    ) -> Check<Vec<String>> {
        let mut wanted = BTreeSet::new();
        if let Some(p) = profile {
            if p.edges.len() > MAX_LINES {
                return Err(limit());
            }
            for id in &p.edges {
                if !name(id) || !wanted.insert(id.as_str()) {
                    return Err(Diagnostic::error(
                        "/profiles",
                        "contour.reference",
                        format!("{}: use each valid edge ID once; check {id:.32}", p.id),
                    ));
                }
            }
        }

        let mut vertices = BTreeMap::new();
        let mut lines = Vec::new();
        let mut original = Vec::new();
        for line in &self.lines {
            if line.construction || (profile.is_some() && !wanted.remove(line.id.as_str())) {
                continue;
            }
            if lines.len() == MAX_LINES {
                return Err(limit());
            }
            self.check_contour_id(&line.id, "/lines")?;
            let a = self.contour_point(&line.start, &line.id)?;
            let b = self.contour_point(&line.end, &line.id)?;
            let start = self.contour_vertex(a, &mut vertices)?;
            let end = self.contour_vertex(b, &mut vertices)?;
            // A join must neither hide a short line nor create one.
            let alias = |p: &Point, vertex: &Point| {
                vertices
                    .get(p.id.as_str())
                    .is_some_and(|v| v.id == vertex.id)
            };
            let too_short = |a: &Point, b: &Point| too_short(a, b, solution);
            if too_short(a, b)
                || too_short(start, end)
                || self.points.iter().any(|p| {
                    alias(p, start) && self.points.iter().any(|q| alias(q, end) && too_short(p, q))
                })
            {
                return Err(Diagnostic::error(
                    "/lines",
                    "contour.degenerate",
                    format!("{}: separate the endpoints by at least 0.1 mm", line.id),
                ));
            }
            lines.push(Segment {
                id: &line.id,
                a: start,
                b: end,
            });
            original.push(Segment { id: &line.id, a, b });
        }
        let mut circle = None;
        for c in &self.circles {
            if c.construction || (profile.is_some() && !wanted.remove(c.id.as_str())) {
                continue;
            }
            self.check_contour_id(&c.id, "/circles")?;
            let center = self.contour_point(&c.center, &c.id)?;
            self.contour_vertex(center, &mut vertices)?;
            if !(0.05..=1000.).contains(&c.radius) {
                return Err(Diagnostic::error(
                    "/circles",
                    "contour.degenerate",
                    format!("{}: set a finite radius of 0.05–1000 mm", c.id),
                ));
            }
            if circle.is_some() || !lines.is_empty() {
                return Err(multiple(&c.id));
            }
            circle = Some(&c.id);
        }
        if let Some(id) = wanted.first() {
            return Err(Diagnostic::error(
                "/profiles",
                "contour.reference",
                format!("{id}: select a non-construction line or circle in this sketch"),
            ));
        }
        if let Some(id) = circle {
            return Ok(vec![id.clone()]);
        }
        let ordered = polygon(lines.clone())?;
        // Check the actual solved segments as well as the joined polygon.
        // A shallow angle can move an actual crossing far from an intended
        // join, even when the endpoint residual is tiny.
        for (i, line) in lines.iter().enumerate() {
            for (j, other) in lines[..i].iter().enumerate() {
                let join = [line.a, line.b]
                    .into_iter()
                    .find(|p| p.id == other.a.id || p.id == other.b.id);
                let conflict = if let Some(join) = join {
                    // Orient the raw edges away from their common vertex.
                    let a = original[i].outward(line.a.id == join.id);
                    let b = original[j].outward(other.a.id == join.id);
                    a.near(b.b)
                        || b.near(a.b)
                        || (a.straddles(&b)
                            && b.straddles(&a)
                            && (a.crossing_distance(&b) > CLEARANCE
                                || b.crossing_distance(&a) > CLEARANCE))
                } else {
                    original[i].contacts(&original[j])
                };
                if conflict {
                    return Err(intersection(line, other));
                }
            }
        }
        if let Some(p) = profile
            && !follows_loop(&p.edges, &ordered)
        {
            return Err(Diagnostic::error(
                "/profiles",
                "contour.reference",
                format!(
                    "{}: reorder the edges to follow {}",
                    p.id,
                    ordered.join(" → ")
                ),
            ));
        }
        Ok(ordered)
    }
}

fn limit() -> Diagnostic {
    Diagnostic::error(
        "/lines",
        "contour.limit",
        "Use at most 16 boundary lines or one circle",
    )
}

fn multiple(id: &str) -> Diagnostic {
    Diagnostic::error(
        "",
        "contour.multiple",
        format!("Extra edge {id}: keep one loop; separate or nested loops are unsupported"),
    )
}

fn follows_loop(given: &[String], ordered: &[String]) -> bool {
    if given.len() != ordered.len() {
        return false;
    }
    let Some((first, rest)) = given.split_first() else {
        return false;
    };
    let Some(start) = ordered.iter().position(|id| id == first) else {
        return false;
    };
    let tail = ordered.iter().cycle().skip(start + 1).take(rest.len());
    tail.clone().eq(rest) || tail.eq(rest.iter().rev())
}

#[derive(Clone, Copy)]
struct Segment<'a> {
    id: &'a str,
    a: &'a Point,
    b: &'a Point,
}

fn polygon(mut lines: Vec<Segment<'_>>) -> Check<Vec<String>> {
    let Some(first) = lines.first().copied() else {
        return Err(Diagnostic::error(
            "",
            "contour.empty",
            "Draw a closed loop of boundary lines or one non-construction circle",
        ));
    };
    let mut degree = BTreeMap::new();
    for line in &lines {
        for p in [line.a, line.b] {
            let n = degree.entry(p.id.as_str()).or_insert(0);
            *n += 1;
            if *n > 2 {
                return Err(Diagnostic::error(
                    "/lines",
                    "contour.branch",
                    format!(
                        "At {} keep only two boundary lines; check {}",
                        p.id, line.id
                    ),
                ));
            }
        }
    }
    let ends: Vec<_> = degree
        .into_iter()
        .filter_map(|(id, n)| (n == 1).then_some(id))
        .collect();
    if !ends.is_empty() {
        return Err(open(&ends.join(", ")));
    }

    // With degree two there is a unique continuation at each step. Closing
    // early proves that another component remains, even if it is nested.
    let mut ordered = vec![lines.remove(0)];
    let mut end = first.b;
    while end.id != first.a.id {
        let Some(i) = lines
            .iter()
            .position(|l| l.a.id == end.id || l.b.id == end.id)
        else {
            return Err(open(&end.id));
        };
        let mut next = lines.swap_remove(i);
        if next.b.id == end.id {
            std::mem::swap(&mut next.a, &mut next.b);
        }
        end = next.b;
        ordered.push(next);
    }
    if let Some(extra) = lines.first() {
        return Err(multiple(extra.id));
    }

    // Translate to the first vertex before summing signed triangle areas.
    // For a triangle the area/perimeter test alone bounds all three heights.
    let mut twice_area = 0.;
    let mut perimeter = 0.;
    for (i, line) in ordered.iter().enumerate() {
        twice_area += orient(first.a, line.a, line.b);
        perimeter += distance(line.a, line.b);
        if ordered.len() > 3
            && let Some(other) = ordered[..i].iter().find(|other| line.contacts(other))
        {
            return Err(intersection(line, other));
        }
    }
    if ordered.len() < 3 || !twice_area.is_finite() || twice_area.abs() <= CLEARANCE * perimeter {
        return Err(Diagnostic::error(
            "/lines",
            "contour.degenerate",
            format!(
                "At {} spread at least three vertices to enclose a clear area",
                first.id
            ),
        ));
    }
    Ok(ordered.iter().map(|line| line.id.to_owned()).collect())
}

fn intersection(line: &Segment<'_>, other: &Segment<'_>) -> Diagnostic {
    Diagnostic::error(
        "/lines",
        "contour.intersection",
        format!(
            "{} and {}: remove crossings or overlap; leave more than {CLEARANCE} mm between unconnected edges",
            line.id, other.id
        ),
    )
}

fn open(ids: &str) -> Diagnostic {
    Diagnostic::error(
        "/lines",
        "contour.open",
        format!("Open at {ids}: share a point ID or constrain the endpoints to coincide"),
    )
}

fn distance(a: &Point, b: &Point) -> f64 {
    (b.u - a.u).hypot(b.v - a.v)
}

fn too_short(a: &Point, b: &Point, solution: Option<&Solution>) -> bool {
    // Endpoints are rounded to binary64 before subtraction. Allow
    // only the coordinate rounding error at the inclusive limit.
    let mut magnitude = a.u.abs().max(a.v.abs()).max(b.u.abs()).max(b.v.abs());
    if let Some(s) = solution {
        for p in [a, b] {
            if let Some([u, v]) = s.operand_scale.get(&p.id) {
                if a.u != b.u {
                    magnitude = magnitude.max(*u);
                }
                if a.v != b.v {
                    magnitude = magnitude.max(*v);
                }
            }
        }
    }
    distance(a, b) + 2. * f64::EPSILON * magnitude < 0.1
}

fn orient(a: &Point, b: &Point, p: &Point) -> f64 {
    (b.u - a.u) * (p.v - a.v) - (b.v - a.v) * (p.u - a.u)
}

impl Segment<'_> {
    fn outward(mut self, starts_at_join: bool) -> Self {
        if !starts_at_join {
            std::mem::swap(&mut self.a, &mut self.b);
        }
        self
    }

    // Called only for a strict crossing. Signed distance to the other
    // supporting line varies linearly over this edge and changes sign.
    fn crossing_distance(&self, other: &Self) -> f64 {
        let a = orient(other.a, other.b, self.a).abs();
        let b = orient(other.a, other.b, self.b).abs();
        distance(self.a, self.b) * a / (a + b)
    }

    fn straddles(&self, other: &Self) -> bool {
        orient(self.a, self.b, other.a) * orient(self.a, self.b, other.b) < 0.
    }

    fn near(&self, p: &Point) -> bool {
        if p.id == self.a.id || p.id == self.b.id {
            return false;
        }
        let du = self.b.u - self.a.u;
        let dv = self.b.v - self.a.v;
        let u = p.u - self.a.u;
        let v = p.v - self.a.v;
        let t = ((u * du + v * dv) / (du * du + dv * dv)).clamp(0., 1.);
        (u - t * du).hypot(v - t * dv) <= CLEARANCE
    }

    fn contacts(&self, other: &Self) -> bool {
        // Apart from proper crossings, a closest pair includes an endpoint.
        // Test even adjacent lines: their free ends can double back or overlap.
        (self.straddles(other) && other.straddles(self))
            || self.near(other.a)
            || self.near(other.b)
            || other.near(self.a)
            || other.near(self.b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Circle, Constraint, Line, Plane};

    fn ring(coords: &[(f64, f64)]) -> Sketch {
        let mut sketch = Sketch {
            plane: Plane::Xy,
            points: vec![],
            lines: vec![],
            circles: vec![],
            constraints: vec![],
            profiles: vec![],
        };
        append_ring(&mut sketch, coords);
        sketch
    }

    fn append_ring(s: &mut Sketch, coords: &[(f64, f64)]) {
        let offset = s.points.len();
        for (i, &(u, v)) in coords.iter().enumerate() {
            let start = format!("p{}", offset + i);
            s.points.push(Point {
                id: start.clone(),
                u,
                v,
            });
            s.lines.push(Line {
                id: format!("e{}", offset + i),
                start,
                end: format!("p{}", offset + (i + 1) % coords.len()),
                construction: false,
            });
        }
    }

    fn square() -> Sketch {
        ring(&[(0., 0.), (8., 0.), (8., 8.), (0., 8.)])
    }

    fn split_square() -> Sketch {
        let mut s = square();
        s.points.push(Point {
            id: "alias".into(),
            u: 0.,
            v: 0.,
        });
        s.lines[3].end = "alias".into();
        s.profiles.push(profile(&["e2", "e1", "e0", "e3"]));
        s
    }

    fn join(id: &str, start: &str, end: &str) -> Constraint {
        Constraint {
            id: id.into(),
            rule: Rule::Coincident {
                start: start.into(),
                end: end.into(),
            },
        }
    }

    fn circle() -> Circle {
        Circle {
            id: "rim".into(),
            center: "p0".into(),
            radius: 2.,
            construction: false,
        }
    }

    fn profile(ids: &[&str]) -> Profile {
        Profile {
            id: "outline".into(),
            edges: ids.iter().map(|id| id.to_string()).collect(),
        }
    }

    fn fails(result: Check<Vec<String>>, code: &str) {
        let err = result.unwrap_err();
        assert_eq!(err.code, code, "{err:?}");
        assert!(!err.warning && !err.message.is_empty());
    }

    #[test]
    fn trace_uses_the_first_line_and_follows_ids_in_either_direction() {
        let mut s = square();
        s.points.reverse();
        s.lines.swap(0, 2);
        for line in &mut s.lines[1..3] {
            std::mem::swap(&mut line.start, &mut line.end);
        }
        for plane in [Plane::Xy, Plane::Xz, Plane::Yz] {
            s.plane = plane;
            assert_eq!(s.contour().unwrap(), ["e2", "e3", "e0", "e1"]);
        }
        let first = &mut s.lines[0];
        std::mem::swap(&mut first.start, &mut first.end);
        assert_eq!(s.contour().unwrap(), ["e2", "e1", "e0", "e3"]);
    }

    #[test]
    fn profiles_accept_only_cyclic_traversals_and_ignore_outside_edges() {
        let mut s = square();
        s.lines.swap(1, 2);
        let expected = s.contour().unwrap();
        s.lines.insert(
            0,
            Line {
                id: "diagonal".into(),
                start: "p0".into(),
                end: "p2".into(),
                construction: false,
            },
        );
        s.circles.push(circle());
        fails(s.contour(), "contour.multiple");
        s.profiles.push(profile(&["e0", "e1", "e2", "e3"]));
        for _ in 0..2 {
            for _ in 0..4 {
                s.profiles[0].edges.rotate_left(1);
                assert_eq!(s.profile_contour("outline").unwrap(), expected);
            }
            s.profiles[0].edges.reverse();
        }
        s.profiles[0].edges.swap(1, 2);
        fails(s.profile_contour("outline"), "contour.reference");
        s.profiles[0] = profile(&["rim"]);
        s.lines[0].start = "missing".into();
        assert_eq!(s.profile_contour("outline").unwrap(), ["rim"]);
    }

    #[test]
    fn construction_cannot_close_a_loop_or_appear_in_a_profile() {
        let mut s = square();
        s.circles.push(Circle {
            construction: true,
            ..circle()
        });
        assert_eq!(s.contour().unwrap().len(), 4);
        s.lines[0].construction = true;
        fails(s.contour(), "contour.open");
        s.profiles.push(profile(&["e0", "e1", "e2", "e3"]));
        fails(s.profile_contour("outline"), "contour.reference");
        s.profiles[0] = profile(&["rim"]);
        fails(s.profile_contour("outline"), "contour.reference");
        for line in &mut s.lines {
            line.construction = true;
        }
        fails(s.contour(), "contour.empty");
        fails(ring(&[]).contour(), "contour.empty");
    }

    #[test]
    fn coincidence_does_not_close_an_open_end_or_resolve_a_branch() {
        let mut s = square();
        s.points.push(Point {
            id: "alias".into(),
            u: 0.,
            v: 0.,
        });
        s.lines[3].end = "alias".into();
        fails(s.contour(), "contour.open");
        s.lines[3].end = "p0".into();
        s.lines.push(Line {
            id: "spur".into(),
            start: "p1".into(),
            end: "alias".into(),
            construction: false,
        });
        fails(s.contour(), "contour.branch");
    }

    #[test]
    fn explicit_join_closes_both_traces_without_rewriting_ids_or_profile_order() {
        let mut s = split_square();
        fails(s.profile_contour("outline"), "contour.open");
        s.constraints.push(join("close", "alias", "p0"));
        s.points[4].u = JOIN_TOLERANCE;
        s.points[4].v = -JOIN_TOLERANCE;
        let original = s.clone();
        let expected = ["e0", "e1", "e2", "e3"];
        assert_eq!(s.contour().unwrap(), expected);
        assert_eq!(s.profile_contour("outline").unwrap(), expected);
        assert_eq!(s, original);
        s.profiles[0].edges.swap(1, 2);
        fails(s.profile_contour("outline"), "contour.reference");
    }

    #[test]
    fn trace_follows_reversed_joins_through_an_unused_point_and_checks_cycles() {
        let mut s = split_square();
        s.points.push(Point {
            id: "bridge".into(),
            u: 0.,
            v: 0.,
        });
        s.constraints = vec![join("a", "bridge", "alias"), join("b", "bridge", "p0")];
        let first = &mut s.lines[0];
        std::mem::swap(&mut first.start, &mut first.end);
        let expected = ["e0", "e3", "e2", "e1"];
        assert_eq!(s.contour().unwrap(), expected);
        s.constraints.reverse();
        assert_eq!(s.profile_contour("outline").unwrap(), expected);
        s.constraints.push(join("c", "alias", "p0"));
        assert_eq!(s.contour().unwrap(), expected);
        // Both neighbors agree with p0, but disagree with each other.
        s.points[4].u = 8e-8;
        s.points[5].u = -8e-8;
        fails(s.contour(), "contour.unresolved");
        fails(s.profile_contour("outline"), "contour.unresolved");
    }

    #[test]
    fn unresolved_joins_fail_on_either_axis_even_inside_clearance() {
        for (u, v) in [(1.01e-7, 0.), (0., -1.01e-7)] {
            let mut s = split_square();
            s.constraints.push(join("close", "p0", "alias"));
            s.points[4].u = u;
            s.points[4].v = v;
            fails(s.contour(), "contour.unresolved");
            fails(s.profile_contour("outline"), "contour.unresolved");
        }
    }

    #[test]
    fn only_reachable_coincidences_require_valid_distinct_local_points() {
        let mut s = square();
        s.profiles.push(profile(&["e0", "e1", "e2", "e3"]));
        s.constraints.push(join("bad", "outside", "missing"));
        assert!(s.profile_contour("outline").is_ok());
        s.points.push(Point {
            id: "outside".into(),
            u: 0.,
            v: 0.,
        });
        s.constraints.push(join("link", "p0", "outside"));
        for bad in ["missing", "e0", "outside", "", "invalid!", "outline"] {
            s.constraints[0] = join("bad", bad, "outside");
            fails(s.contour(), "contour.reference");
            fails(s.profile_contour("outline"), "contour.reference");
        }
        s.constraints[0] = join("link", "outside", "p0");
        fails(s.contour(), "contour.reference");
        s.constraints.remove(0);
        s.points[4].v = f64::NAN;
        fails(s.contour(), "contour.degenerate");
        s.points.push(s.points[4].clone());
        fails(s.contour(), "contour.reference");
    }

    #[test]
    fn joined_vertices_still_reject_branches_and_short_edges() {
        let mut s = split_square();
        s.constraints.push(join("close", "p0", "alias"));
        s.points.push(Point {
            id: "tip".into(),
            u: -1.,
            v: 0.,
        });
        s.lines.push(Line {
            id: "spur".into(),
            start: "alias".into(),
            end: "tip".into(),
            construction: false,
        });
        fails(s.contour(), "contour.branch");
        assert!(s.profile_contour("outline").is_ok());
        s.lines.pop();
        s.points[3].v = 0.1;
        for (start, end) in [(0., 5e-8), (5e-8, 0.)] {
            s.points[0].v = start;
            s.points[4].v = end;
            fails(s.contour(), "contour.degenerate");
            fails(s.profile_contour("outline"), "contour.degenerate");
        }
        s.points[3].v = 0.;
        s.constraints.push(join("collapse", "p3", "p0"));
        fails(s.contour(), "contour.degenerate");
        fails(s.profile_contour("outline"), "contour.degenerate");
    }

    #[test]
    fn circle_checks_coincidences_reachable_from_its_center() {
        let mut s = split_square();
        s.lines.clear();
        s.circles.push(circle());
        s.profiles[0] = profile(&["rim"]);
        s.constraints.push(join("center", "p0", "alias"));
        assert_eq!(s.profile_contour("outline").unwrap(), ["rim"]);
        s.points[4].v = 1.;
        fails(s.contour(), "contour.unresolved");
        fails(s.profile_contour("outline"), "contour.unresolved");
    }

    #[test]
    fn oversized_raw_coincidence_graph_is_rejected_before_tracing() {
        let mut s = split_square();
        s.constraints = vec![join("close", "p0", "alias"); 49];
        fails(s.contour(), "contour.limit");
        fails(s.profile_contour("outline"), "contour.limit");
    }

    #[test]
    fn disjoint_and_nested_loops_require_a_selection() {
        for x in [1., 10.] {
            let mut s = square();
            append_ring(&mut s, &[(x, 1.), (x + 2., 1.), (x, 4.)]);
            fails(s.contour(), "contour.multiple");
            s.profiles.push(profile(&["e5", "e4", "e6"]));
            assert_eq!(s.profile_contour("outline").unwrap(), ["e4", "e5", "e6"]);
        }
        let mut s = square();
        s.lines.clear();
        s.circles.push(circle());
        s.circles.push(Circle {
            id: "hole".into(),
            radius: 1.,
            ..circle()
        });
        fails(s.contour(), "contour.multiple");
    }

    #[test]
    fn crossing_precedes_area_cancellation_and_also_fails_in_a_profile() {
        for x in [8., 6.] {
            let mut s = ring(&[(0., 0.), (8., 8.), (0., 8.), (x, 0.)]);
            s.profiles.push(profile(&["e0", "e1", "e2", "e3"]));
            fails(s.contour(), "contour.intersection");
            fails(s.profile_contour("outline"), "contour.intersection");
        }
    }

    #[test]
    fn reject_endpoint_contact_near_misses_and_backtracking() {
        let notch = |v| ring(&[(0., 0.), (8., 0.), (8., 8.), (4., v), (0., 8.)]);
        for v in [0., CLEARANCE / 2., -CLEARANCE / 2.] {
            fails(notch(v).contour(), "contour.intersection");
        }
        assert!(notch(10. * CLEARANCE).contour().is_ok());
        let touch = ring(&[(0., 0.), (8., 0.), (3., 3.), (0., 0.), (-3., 3.), (-8., 0.)]);
        fails(touch.contour(), "contour.intersection");
        let overlap = ring(&[(0., 0.), (8., 0.), (3., 0.), (3., 8.), (0., 8.)]);
        fails(overlap.contour(), "contour.intersection");
        let straight = ring(&[(0., 0.), (3., 0.), (8., 0.), (8., 8.), (0., 8.)]);
        assert!(straight.contour().is_ok());
    }

    #[test]
    fn enforce_length_clearance_and_area_even_for_triangles() {
        for coords in [
            [(0., 0.), (0., 0.), (1., 1.)],
            [(0., 0.), (0.099, 0.), (1., 1.)],
            [(0., 0.), (1., 1.), (2., 2.)],
            [(-1000., 0.), (1000., 0.), (0., CLEARANCE)],
        ] {
            fails(ring(&coords).contour(), "contour.degenerate");
        }
        fails(ring(&[(0., 0.), (2., 1.)]).contour(), "contour.degenerate");
        assert!(ring(&[(0., 0.), (0.1, 0.), (0., 0.1)]).contour().is_ok());
        for (x, y) in [(0.2, 0.3), (-998.6, -998.5), (999.8, 999.9)] {
            assert!(
                ring(&[(x, 0.), (y, 0.), (y, 1.), (x, 1.)])
                    .contour()
                    .is_ok()
            );
            fails(
                ring(&[(x, 0.), (y - 1e-10, 0.), (y, 1.), (x, 1.)]).contour(),
                "contour.degenerate",
            );
        }
        let shifted = ring(&[(1000., 1000.), (999.8, 1000.), (1000., 999.8)]);
        assert!(shifted.contour().is_ok());
    }

    #[test]
    fn point_and_circle_bounds_are_finite_and_inclusive() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1001., 1001.] {
            let mut s = square();
            s.points[0].v = bad;
            fails(s.contour(), "contour.degenerate");
            s.lines.clear();
            s.circles.push(circle());
            fails(s.contour(), "contour.degenerate");
        }
        let mut s = square();
        s.lines.clear();
        s.points[0].u = -1000.;
        s.points[0].v = 1000.;
        s.circles.push(circle());
        for radius in [0.05, 1000.] {
            s.circles[0].radius = radius;
            assert_eq!(s.contour().unwrap(), ["rim"]);
        }
        for radius in [f64::NAN, f64::INFINITY, 0.049, 1000.001] {
            s.circles[0].radius = radius;
            fails(s.contour(), "contour.degenerate");
        }
    }

    #[test]
    fn malformed_or_ambiguous_references_are_recoverable() {
        let mut s = square();
        fails(s.profile_contour("missing"), "contour.reference");
        for ids in [&["e1", "e1"][..], &["missing"], &["p0"], &[""]] {
            s.profiles = vec![profile(ids)];
            fails(s.profile_contour("outline"), "contour.reference");
        }
        s.profiles = vec![profile(&[])];
        fails(s.profile_contour("outline"), "contour.empty");
        s.profiles.push(profile(&["e1"]));
        fails(s.profile_contour("outline"), "contour.reference");
        for bad in ["missing", "e1", "", "p0!"] {
            let mut s = square();
            s.lines[0].start = bad.into();
            fails(s.contour(), "contour.reference");
            s.lines.clear();
            s.circles.push(Circle {
                center: bad.into(),
                ..circle()
            });
            fails(s.contour(), "contour.reference");
        }
        let mut s = square();
        s.points.push(s.points[0].clone());
        fails(s.contour(), "contour.reference");
        let mut s = square();
        s.lines[1].id = "e0".into();
        fails(s.contour(), "contour.reference");
        let mut s = square();
        s.circles.push(Circle {
            id: "e2".into(),
            ..circle()
        });
        fails(s.contour(), "contour.reference");
    }

    #[test]
    fn line_budget_applies_to_the_selected_boundary() {
        let coords: Vec<_> = (0..16)
            .map(|i| (f64::from(i) * std::f64::consts::TAU / 16.).sin_cos())
            .collect();
        let mut s = ring(&coords);
        let edges = s.contour().unwrap();
        assert_eq!(edges.len(), 16);
        s.profiles.push(Profile {
            id: "outline".into(),
            edges: edges.clone(),
        });
        s.lines.push(Line {
            id: "extra".into(),
            start: "p1".into(),
            end: "p9".into(),
            construction: false,
        });
        fails(s.contour(), "contour.limit");
        assert_eq!(s.profile_contour("outline").unwrap(), edges);
        s.profiles[0].edges.push("extra".into());
        fails(s.profile_contour("outline"), "contour.limit");
        s.lines[16].construction = true;
        assert_eq!(s.contour().unwrap(), edges);
    }
}
