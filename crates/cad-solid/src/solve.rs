//! Bounded scalar differences in the sketch plane. A solve owns its scratch
//! space; discarding an edit or a failed solve cannot change the input.
use super::*;

const EPS_MM: f64 = 1e-7;
const PATH: &str = "/sketch";

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Solution {
    pub sketch: Sketch,
    pub freedom: usize,
    /// Rules whose every scalar equation was implied by earlier rules.
    pub redundant: Vec<String>,
    pub residual_mm: f64,
    /// Point U/V or circle radius/unused. Several free axes can share one DOF.
    pub free: BTreeMap<String, [bool; 2]>,
    #[serde(skip)]
    components: BTreeMap<String, [Option<usize>; 2]>,
    // A redundant zero offset can have a sub-tolerance residual. Never
    // materialize that residual as a new signed branch on the next edit.
    #[serde(skip)]
    aligned: BTreeMap<String, [Option<f64>; 2]>,
    // Scale of the arithmetic that produced each solved coordinate. A
    // small offset can result from subtracting two much larger operands.
    #[serde(skip)]
    pub(super) operand_scale: BTreeMap<String, [f64; 2]>,
}

fn validate(sketch: &Sketch) -> Check<()> {
    sketch.check_structure(
        PATH,
        "sketch",
        &mut BTreeSet::new(),
        &mut Default::default(),
    )
}

fn rule_path(i: usize) -> String {
    format!("{PATH}/constraints/{i}")
}

impl Solution {
    /// Adding a drive picks its direction from what the user sees, before
    /// numerical residuals are removed from the stored coordinates.
    pub(super) fn constrained(&self, constraint: Constraint, values: &Values) -> Check<Sketch> {
        let mut next = self.edit_seeds();
        let distance = matches!(constraint.rule, Rule::Distance { .. });
        next.constraints.push(constraint);
        if !distance || self.aligned.is_empty() {
            return Ok(next);
        }
        // Leave malformed or incomplete bindings to normal draft validation.
        let Ok(system) = System::new(&next, values) else {
            return Ok(next);
        };
        let row = system.rows.last().unwrap();
        let Rule::Distance {
            start, end, axis, ..
        } = &next.constraints[row.source].rule
        else {
            unreachable!()
        };
        let coord = |id: &str| {
            let p = self.sketch.points.iter().find(|p| p.id == id).unwrap();
            if *axis == Direction::U { p.u } else { p.v }
        };
        let visible = coord(end) - coord(start);
        if reverses(visible, row.mm) {
            return Err(issue(
                "sketch.branch",
                &rule_path(row.source),
                &next.constraints[row.source].id,
                format!("{} mm for a visible span of {visible} mm", row.mm),
                "keep the visible direction or exchange the endpoints",
            ));
        }
        if reverses(system.seed[row.b] - system.seed[row.a], row.mm) {
            // The new edge can join free groups. Respect the resulting
            // anchors, and include the edge when ordering the old seeds.
            let mut basis = system.propagate();
            basis.x.clone_from(&system.seed);
            let coords = system.edit_coordinates(&basis).ok_or_else(|| {
                issue(
                    "sketch.branch",
                    &rule_path(row.source),
                    &next.constraints[row.source].id,
                    "distance order conflicts with an anchor",
                    "release the fixed point or change the distance",
                )
            })?;
            let slots: Vec<_> = next
                .points
                .iter()
                .map(|p| system.index[p.id.as_str()])
                .collect();
            for (p, i) in next.points.iter_mut().zip(slots) {
                p.u = coords[i];
                p.v = coords[i + 1];
            }
        }
        Ok(next)
    }

    pub(super) fn edit_seeds(&self) -> Sketch {
        let mut next = self.sketch.clone();
        self.restore_seeds(&mut next);
        next
    }

    pub(super) fn restore_seeds(&self, next: &mut Sketch) {
        for p in &mut next.points {
            if let Some([u, v]) = self.aligned.get(&p.id) {
                p.u = u.unwrap_or(p.u);
                p.v = v.unwrap_or(p.v);
            }
        }
    }

    /// Per-point drag groups for this solve only. Equal IDs translate
    /// together on the corresponding axis; a locked axis has no group.
    pub fn groups(&self) -> BTreeMap<String, [Option<usize>; 2]> {
        self.sketch
            .points
            .iter()
            .filter_map(|p| Some((p.id.clone(), *self.components.get(&p.id)?)))
            .collect()
    }

    /// Return seeds for the next solve. Move whole free components, projecting
    /// a diagonal drag onto the available axes when one of them is driven.
    pub fn moved(&self, id: &str, to: [f64; 2]) -> Result<Sketch, String> {
        let p = self
            .sketch
            .points
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| format!("Unknown point {id}"))?;
        let from = [p.u, p.v];
        let selected = self.components.get(id).ok_or("Solve the sketch again")?;
        if !to.iter().all(|n| n.is_finite()) {
            return Err("Enter finite point coordinates".into());
        }
        let moving = [0, 1].map(|i| selected[i].is_some() && from[i] != to[i]);
        if from != to && !moving.contains(&true) {
            return Err(format!("Point {id} is constrained; edit its driving rules"));
        }
        let mut next = self.edit_seeds();
        for point in &mut next.points {
            let group = self
                .components
                .get(&point.id)
                .ok_or("Solve the sketch again")?;
            for (i, coord) in [&mut point.u, &mut point.v].into_iter().enumerate() {
                if moving[i] && group[i] == selected[i] {
                    *coord = to[i] + (*coord - from[i]);
                }
            }
        }
        validate(&next).map_err(|e| e.message)?;
        Ok(next)
    }

    pub fn resized(&self, id: &str, radius: f64) -> Result<Sketch, String> {
        let mut next = self.edit_seeds();
        let circle = next
            .circles
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| format!("Unknown circle {id}"))?;
        if self.components.get(id).is_none_or(|c| c[0].is_none()) {
            return Err(format!(
                "Circle {id} is constrained; edit its radius or diameter rule"
            ));
        }
        circle.radius = radius;
        validate(&next).map_err(|e| e.message)?;
        Ok(next)
    }
}

// scale * (x[b] - x[a]) = mm. Keep the original target so the tolerance
// applies to a diameter in diameter units, even when it closes a cycle.
struct Row {
    source: usize,
    a: usize,
    b: usize,
    mm: f64,
    scale: f64,
}

fn reverses(span: f64, target: f64) -> bool {
    (span > 0. && target <= 0.) || (span < 0. && target >= 0.)
}

struct System<'a> {
    index: BTreeMap<&'a str, usize>,
    seed: Vec<f64>, // last slot is the fixed zero datum
    constraints: &'a [Constraint],
    rows: Vec<Row>,
}

struct Basis {
    x: Vec<f64>,
    operand_scale: Vec<f64>,
    root: Vec<usize>,
    cycles: Vec<u64>,
    freedom: usize,
}

impl<'a> System<'a> {
    fn new(sketch: &'a Sketch, values: &Values) -> Check<Self> {
        // Also called outside document compilation. Validate all local links,
        // the 32/48 budgets and every parameter before using any as indices.
        validate(sketch)?;
        for (i, c) in sketch.constraints.iter().enumerate() {
            let id = match &c.rule {
                Rule::Distance { value, .. }
                | Rule::Radius { value, .. }
                | Rule::Diameter { value, .. } => value,
                _ => continue,
            };
            let (unit, _) = values
                .get(id)
                .filter(|_| compile::name(id))
                .ok_or_else(|| {
                    issue(
                        "param.missing",
                        &rule_path(i),
                        &c.id,
                        id,
                        "bind an existing millimetre parameter",
                    )
                })?;
            if *unit != Unit::Mm {
                return Err(issue(
                    "param.units",
                    &rule_path(i),
                    &c.id,
                    format!("{id}={unit:?}"),
                    "supply mm",
                ));
            }
        }
        sketch.check_dimensions(PATH, values)?;

        // Number slots by entity ID, independent of display order. U and V
        // never join one another except through the fixed datum.
        let mut index = BTreeMap::new();
        for p in &sketch.points {
            index.insert(p.id.as_str(), 2);
        }
        for c in &sketch.circles {
            index.insert(c.id.as_str(), 1);
        }
        let mut zero = 0;
        for slot in index.values_mut() {
            zero += std::mem::replace(slot, zero);
        }
        let mut seed = vec![0.; zero + 1];
        for p in &sketch.points {
            let i = index[p.id.as_str()];
            seed[i] = p.u;
            seed[i + 1] = p.v;
        }
        for c in &sketch.circles {
            seed[index[c.id.as_str()]] = c.radius;
        }
        let lines: BTreeMap<_, _> = sketch.lines.iter().map(|l| (&l.id, l)).collect();
        let point = |id: &str| index[id];
        let mut rows = Vec::with_capacity(sketch.constraints.len());
        for (source, c) in sketch.constraints.iter().enumerate() {
            let scale = if matches!(c.rule, Rule::Diameter { .. }) {
                2.
            } else {
                1.
            };
            let mut add = |a, b, mm| {
                rows.push(Row {
                    source,
                    a,
                    b,
                    mm,
                    scale,
                })
            };
            match &c.rule {
                Rule::Fixed { point: id } => {
                    let i = point(id);
                    add(zero, i, seed[i]);
                    add(zero, i + 1, seed[i + 1]);
                }
                Rule::Coincident { start, end } => {
                    add(point(start), point(end), 0.);
                    add(point(start) + 1, point(end) + 1, 0.);
                }
                Rule::Horizontal { line } | Rule::Vertical { line } => {
                    let l = lines[line];
                    let i = usize::from(matches!(c.rule, Rule::Horizontal { .. }));
                    add(point(&l.start) + i, point(&l.end) + i, 0.);
                }
                Rule::Distance {
                    start,
                    end,
                    axis,
                    value,
                } => {
                    let i = usize::from(*axis == Direction::V);
                    add(point(start) + i, point(end) + i, values[value].1);
                }
                Rule::Radius { circle, value } | Rule::Diameter { circle, value } => {
                    add(zero, index[circle.as_str()], values[value].1);
                }
            }
        }
        Ok(Self {
            index,
            seed,
            constraints: &sketch.constraints,
            rows,
        })
    }

    fn propagate(&self) -> Basis {
        let mut x = self.seed.clone();
        let mut operand_scale = vec![0_f64; x.len()];
        let zero = x.len() - 1;
        let mut freedom = zero;
        let mut root: Vec<_> = (0..=zero).collect();
        let mut path = vec![0_u64; zero + 1];
        let mut cycles = vec![0; self.rows.len()];
        for (i, row) in self.rows.iter().enumerate() {
            let (a, b) = (row.a, row.b);
            // Paths are edge sets. XOR cancels their common tail, leaving
            // exactly the witness cycle or the new path between the roots.
            let link = path[a] ^ path[b] ^ (1_u64 << i);
            if root[a] == root[b] {
                cycles[i] = link;
                continue;
            }
            let delta = row.mm / row.scale;
            let (moving, fixed, target) = if root[a] < root[b] {
                (a, root[b], x[b] - delta)
            } else {
                (b, root[a], x[a] + delta)
            };
            // Preserve offsets relative to the moving endpoint. In particular
            // a new fixed coordinate or radius takes its target exactly.
            let (old, origin) = (root[moving], x[moving]);
            let anchor = if moving == a { b } else { a };
            // Accumulate the scale along a run of additions, including any
            // later cancellation. Fixed inputs reset the chain. For a group
            // translation count the shared prior displacement only once.
            let scale = if anchor == zero {
                0.
            } else {
                operand_scale[anchor] + x[anchor].abs().max(delta.abs())
            };
            let origin_scale = operand_scale[moving];
            for j in 0..zero {
                if root[j] == old {
                    root[j] = fixed;
                    operand_scale[j] = if j == moving {
                        scale
                    } else {
                        scale + origin_scale.max(operand_scale[j]) + x[j].abs().max(origin.abs())
                    };
                    x[j] = target + (x[j] - origin);
                    path[j] ^= link;
                }
            }
            freedom -= 1;
        }
        Basis {
            x,
            operand_scale,
            root,
            cycles,
            freedom,
        }
    }

    // Seed order for a positive distance is start <= end; a zero drive
    // requires both directions. Keep fixed coordinates and the one free
    // anchor per component exact. A new drive may introduce an order
    // that cannot be represented without changing an anchor.
    fn edit_coordinates(&self, basis: &Basis) -> Option<Vec<f64>> {
        let mut x = basis.x.clone();
        let mut upper = vec![f64::INFINITY; x.len()];
        for (i, &root) in basis.root.iter().enumerate() {
            if root == i {
                upper[i] = self.seed[i];
            }
        }
        let mut order = Vec::new();
        for row in &self.rows {
            match self.constraints[row.source].rule {
                Rule::Fixed { .. } => {
                    x[row.b] = self.seed[row.b];
                    upper[row.b] = x[row.b];
                }
                Rule::Distance { .. } => {
                    if row.mm >= 0. {
                        order.push((row.a, row.b));
                    }
                    if row.mm <= 0. {
                        order.push((row.b, row.a));
                    }
                }
                _ => {}
            }
        }
        // Propagate predecessor maxima forward and anchor caps backward.
        // Every reachable pair has a simple path of at most n-1 edges.
        // Both results respect the order, so their pointwise minimum does too.
        for _ in 1..x.len() {
            for &(a, b) in &order {
                x[b] = x[b].max(x[a]);
                upper[a] = upper[a].min(upper[b]);
            }
        }
        for (coord, cap) in x.iter_mut().zip(upper) {
            *coord = coord.min(cap);
        }
        let moved = |i: usize| x[i] != self.seed[i];
        if basis
            .root
            .iter()
            .enumerate()
            .any(|(i, &r)| i == r && moved(i))
            || self.rows.iter().any(|row| {
                matches!(self.constraints[row.source].rule, Rule::Fixed { .. }) && moved(row.b)
            })
        {
            return None;
        }
        Some(x)
    }

    fn check(&self, basis: &Basis) -> Check<(f64, Vec<String>)> {
        let mut worst = 0_f64;
        let mut conflicts = 0_u64;
        let mut worst_rule = 0;
        let mut implied = vec![true; self.constraints.len()];
        for (row, &cycle) in self.rows.iter().zip(&basis.cycles) {
            implied[row.source] &= cycle != 0;
            let actual = basis.x[row.b] - basis.x[row.a];
            let residual = (row.scale * actual - row.mm).abs();
            if !residual.is_finite() || (residual > EPS_MM && cycle == 0) {
                return Err(issue(
                    "sketch.residual",
                    &rule_path(row.source),
                    &self.constraints[row.source].id,
                    format!("residual {residual} mm"),
                    "check the dimensions and coordinate range",
                ));
            }
            if residual > worst {
                worst = residual;
                worst_rule = row.source;
            }
            if residual > EPS_MM {
                conflicts |= cycle;
            }
        }
        if conflicts != 0 {
            let mut ids = Vec::new();
            for (i, row) in self.rows.iter().enumerate() {
                if conflicts & (1_u64 << i) != 0 {
                    ids.push(self.constraints[row.source].id.as_str());
                }
            }
            ids.dedup();
            return Err(issue(
                "sketch.conflict",
                &rule_path(worst_rule),
                &ids.join(", "),
                format!("residual {worst} mm"),
                "edit a driving value or remove a conflicting rule",
            ));
        }
        for row in &self.rows {
            let constraint = &self.constraints[row.source];
            if matches!(constraint.rule, Rule::Distance { .. }) {
                let seed = self.seed[row.b] - self.seed[row.a];
                let actual = basis.x[row.b] - basis.x[row.a];
                // A redundant equation can have a small enough residual
                // while the actual span has collapsed or crossed zero.
                // Even with aligned seeds the signed target picks a side.
                if reverses(seed, row.mm) || reverses(row.mm, actual) {
                    return Err(issue(
                        "sketch.branch",
                        &rule_path(row.source),
                        &constraint.id,
                        format!("{} mm for a signed span of {seed} mm", row.mm),
                        "keep the original direction and a nonzero span",
                    ));
                }
            }
        }
        let redundant = self
            .constraints
            .iter()
            .zip(implied)
            .filter(|(_, redundant)| *redundant)
            .map(|(c, _)| c.id.clone())
            .collect();
        Ok((worst, redundant))
    }
}

impl Sketch {
    /// Solve the authored rules without requiring a closed profile.
    pub fn solve(&self, values: &BTreeMap<String, (Unit, f64)>) -> Result<Solution, Diagnostic> {
        let system = System::new(self, values)?;
        let basis = system.propagate();
        let (residual_mm, redundant) = system.check(&basis)?;
        let zero = system.seed.len() - 1;
        let component = |i: usize| (basis.root[i] != zero).then_some(basis.root[i]);
        let mut components = BTreeMap::new();
        let mut operand_scale = BTreeMap::new();
        let mut sketch = self.clone();
        let mut aligned = BTreeMap::<String, [Option<f64>; 2]>::new();
        // For an already checked sketch the authored coordinates are a
        // feasible ordering. Keep those seeds if projection cannot preserve
        // every anchor exactly.
        let seeds = (residual_mm > 0.).then(|| {
            system
                .edit_coordinates(&basis)
                .unwrap_or_else(|| system.seed.clone())
        });
        for p in &mut sketch.points {
            let i = system.index[p.id.as_str()];
            p.u = basis.x[i];
            p.v = basis.x[i + 1];
            if let Some(coords) = &seeds {
                for axis in 0..2 {
                    if coords[i + axis] != basis.x[i + axis] {
                        aligned.entry(p.id.clone()).or_default()[axis] = Some(coords[i + axis]);
                    }
                }
            }
            components.insert(p.id.clone(), [component(i), component(i + 1)]);
            operand_scale.insert(
                p.id.clone(),
                [basis.operand_scale[i], basis.operand_scale[i + 1]],
            );
        }
        for c in &mut sketch.circles {
            let i = system.index[c.id.as_str()];
            c.radius = basis.x[i];
            components.insert(c.id.clone(), [component(i), None]);
        }
        validate(&sketch)?;
        let free = components
            .iter()
            .map(|(id, pair)| (id.clone(), pair.map(|c| c.is_some())))
            .collect();
        Ok(Solution {
            operand_scale,
            aligned,
            sketch,
            freedom: basis.freedom,
            redundant,
            residual_mm,
            free,
            components,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sketch(points: &[(&str, f64, f64)]) -> Sketch {
        Sketch {
            plane: Plane::Xy,
            points: points
                .iter()
                .map(|&(id, u, v)| Point {
                    id: id.into(),
                    u,
                    v,
                })
                .collect(),
            lines: vec![],
            circles: vec![],
            constraints: vec![],
            profiles: vec![],
        }
    }

    fn rule(id: &str, rule: Rule) -> Constraint {
        Constraint {
            id: id.into(),
            rule,
        }
    }

    fn distance(start: &str, end: &str, axis: Direction, value: &str) -> Rule {
        Rule::Distance {
            start: start.into(),
            end: end.into(),
            axis,
            value: value.into(),
        }
    }

    fn mm(params: &[(&str, f64)]) -> Values {
        params
            .iter()
            .map(|&(id, value)| (id.into(), (Unit::Mm, value)))
            .collect()
    }

    fn plate() -> Sketch {
        let mut s = sketch(&[
            ("a", 0., 0.),
            ("b", 79., 3.),
            ("c", 81., 48.),
            ("d", 2., 47.),
        ]);
        s.constraints
            .push(rule("pin", Rule::Fixed { point: "a".into() }));
        for (start, end) in [("a", "b"), ("c", "d"), ("b", "c"), ("d", "a")] {
            let line = format!("{start}{end}");
            s.lines.push(Line {
                id: line.clone(),
                start: start.into(),
                end: end.into(),
                construction: false,
            });
            let id = format!("align_{line}");
            let relation = if matches!(start, "a" | "c") {
                Rule::Horizontal { line }
            } else {
                Rule::Vertical { line }
            };
            s.constraints.push(rule(&id, relation));
        }
        s.constraints
            .push(rule("width", distance("a", "b", Direction::U, "w")));
        s.constraints
            .push(rule("height", distance("b", "c", Direction::V, "h")));
        s
    }

    // Independent ordered Gaussian elimination oracle. The last column is
    // the augmented RHS. Track row combinations separately from the pivots.
    fn compare_elimination(sketch: &Sketch, values: &Values) {
        let system = System::new(sketch, values).unwrap();
        let n = system.seed.len() - 1;
        let mut pivots = vec![vec![0.; n + 1]; n];
        let mut sources = vec![0_u64; n];
        let mut cycles = vec![];
        for (i, eq) in system.rows.iter().enumerate() {
            let mut row = vec![0.; n + 1];
            row[eq.a] -= eq.scale;
            row[eq.b] += eq.scale;
            row[n] = eq.mm;
            let mut mask = 1_u64 << i;
            for col in 0..n {
                let factor = row[col];
                if factor == 0. {
                    continue;
                }
                if sources[col] == 0 {
                    for entry in &mut row {
                        *entry /= factor;
                    }
                    pivots[col] = row;
                    sources[col] = mask;
                    mask = 0;
                    break;
                }
                for (entry, &pivot) in row.iter_mut().zip(&pivots[col]) {
                    *entry -= factor * pivot;
                }
                mask ^= sources[col];
            }
            cycles.push(mask);
        }
        let mut x = system.seed.clone();
        for col in (0..n).rev() {
            if sources[col] != 0 {
                let pivot = &pivots[col];
                let mut v = pivot[n];
                for j in col + 1..n {
                    v -= pivot[j] * x[j];
                }
                x[col] = v;
            }
        }
        let result = system.propagate();
        assert_eq!(result.freedom, sources.iter().filter(|&&m| m == 0).count());
        assert_eq!(result.cycles, cycles);
        for (a, b) in x.iter().zip(result.x) {
            assert!((a - b).abs() <= EPS_MM, "{a} vs {b}");
        }
    }

    #[test]
    fn plate_replay_redundancy_and_conflict_witnesses() {
        let mut s = plate();
        for w in [80., 100., 0.1, 76.34, 1000.] {
            let values = mm(&[("w", w), ("h", 50.)]);
            compare_elimination(&s, &values);
            let result = s.solve(&values).unwrap();
            assert_eq!(result.freedom, 0);
            assert!(result.residual_mm <= EPS_MM);
            assert!(result.redundant.is_empty());
            assert!(result.groups().values().all(|g| *g == [None; 2]));
            assert_eq!(result.moved("a", [0., 0.]).unwrap(), result.sketch);
            assert!(result.moved("a", [1., 0.]).is_err());
            let p = &result.sketch.points;
            assert_eq!([p[0].u, p[0].v, p[1].v, p[3].u], [0.; 4]);
            assert_eq!([p[1].u, p[2].u, p[2].v, p[3].v], [w, w, 50., 50.]);
        }
        let values = mm(&[("w", 80.), ("h", 50.), ("other", 81.)]);
        s.constraints
            .push(rule("copy", distance("a", "b", Direction::U, "w")));
        assert_eq!(s.solve(&values).unwrap().redundant, ["copy"]);
        for (start, end, ids) in [
            ("a", "b", "width, wrong"),
            ("d", "c", "align_bc, align_da, width, wrong"),
        ] {
            s.constraints
                .push(rule("wrong", distance(start, end, Direction::U, "other")));
            compare_elimination(&s, &values);
            let err = s.solve(&values).unwrap_err();
            assert_eq!(err.code, "sketch.conflict");
            assert_eq!(err.path, "/sketch/constraints/8");
            assert!(
                err.message
                    .starts_with(&format!("{ids}: got residual 1 mm"))
            );
            s.constraints.pop();
        }
    }

    #[test]
    fn groups_project_drags_and_cancel_without_changing_the_seed() {
        let mut s = plate();
        s.constraints.pop();
        let values = mm(&[("w", 100.)]);
        let accepted = s.solve(&values).unwrap();
        assert_eq!(accepted.freedom, 1);
        assert_eq!(accepted.free["c"], [false, true]);
        let groups = accepted.groups();
        assert_eq!(groups["c"], groups["d"]);
        assert!(groups["d"][1].is_some());
        assert_eq!(groups["a"], [None; 2]);
        assert_eq!(accepted.sketch.points[2].v, 47.);
        assert!(accepted.moved("c", [120., 47.]).is_err());
        assert!(accepted.moved("c", [100., f64::NAN]).is_err());
        assert!(accepted.moved("missing", [0.; 2]).is_err());
        let moved = accepted.moved("c", [120., 75.]).unwrap();
        let p = &moved.points;
        assert_eq!([p[1].u, p[2].u, p[2].v, p[3].v], [100., 100., 75., 75.]);
        assert_eq!(moved.solve(&values).unwrap().sketch, moved);
        drop(moved);
        assert_eq!(s.solve(&values).unwrap(), accepted);
        s.points.reverse();
        compare_elimination(&s, &values);
        let reordered = s.solve(&values).unwrap();
        assert_eq!(reordered.groups(), groups);
        assert_eq!(reordered.sketch.points[1].v, 47.);
        assert!(
            serde_json::to_value(reordered)
                .unwrap()
                .get("components")
                .is_none()
        );
    }

    #[test]
    fn free_offsets_and_partial_coincidence() {
        let mut s = sketch(&[("z", 10., 4.), ("a", 2., 2.), ("b", 3., 1.)]);
        s.lines.push(Line {
            id: "ab".into(),
            start: "a".into(),
            end: "b".into(),
            construction: true,
        });
        let join = Rule::Coincident {
            start: "a".into(),
            end: "b".into(),
        };
        s.constraints = vec![
            rule("level", Rule::Horizontal { line: "ab".into() }),
            rule("join", join.clone()),
            rule("again", join),
            rule("offset", distance("z", "a", Direction::U, "d")),
        ];
        let values = mm(&[("d", -12.)]);
        compare_elimination(&s, &values);
        let result = s.solve(&values).unwrap();
        assert_eq!(result.redundant, ["again"]);
        assert_eq!(result.freedom, 3);
        assert_eq!(result.sketch.points[1].u, -2.);
        let moved = result.moved("a", [5., 8.]).unwrap();
        let p = &moved.points;
        assert_eq!([p[0].u, p[0].v, p[2].u, p[2].v], [17., 4., 5., 8.]);
        assert!(result.moved("a", [990., 1.]).is_err());
        assert_eq!(result.moved("a", [-2., 1.]).unwrap(), result.sketch);
    }

    #[test]
    fn circle_radius_and_diameter_use_their_own_units() {
        let mut s = sketch(&[("center", 68., 15.)]);
        s.circles.push(Circle {
            id: "bore".into(),
            center: "center".into(),
            radius: 1000.,
            construction: false,
        });
        let free = s.solve(&Values::new()).unwrap();
        assert_eq!(free.freedom, 3);
        assert_eq!(free.free["bore"], [true, false]);
        assert!(!free.groups().contains_key("bore"));
        assert_eq!(free.resized("bore", 4.).unwrap().circles[0].radius, 4.);
        for radius in [0., 1001., f64::NAN] {
            assert!(free.resized("bore", radius).is_err());
        }
        s.constraints = vec![
            rule(
                "radius",
                Rule::Radius {
                    circle: "bore".into(),
                    value: "r".into(),
                },
            ),
            rule(
                "diameter",
                Rule::Diameter {
                    circle: "bore".into(),
                    value: "d".into(),
                },
            ),
        ];
        let d = 8. + 0.75 * EPS_MM;
        let values = mm(&[("r", 4.), ("d", d)]);
        compare_elimination(&s, &values);
        let result = s.solve(&values).unwrap();
        assert_eq!(result.residual_mm, d - 8.);
        assert_eq!(result.redundant, ["diameter"]);
        assert_eq!(result.free["bore"], [false; 2]);
        assert!(result.resized("bore", 5.).is_err());
        let values = mm(&[("r", 4.), ("d", 8. + 1.5 * EPS_MM)]);
        assert_eq!(s.solve(&values).unwrap_err().code, "sketch.conflict");
        s.constraints.reverse();
        compare_elimination(&s, &values);
        let result = s.solve(&values).unwrap();
        assert_eq!(result.redundant, ["radius"]);
        assert!(result.residual_mm < EPS_MM);
        s.constraints.pop();
        let small = s.solve(&mm(&[("d", 0.1)])).unwrap();
        assert_eq!(small.sketch.circles[0].radius, 0.05);
        assert!(s.solve(&mm(&[("d", 2001.)])).is_err());
    }

    #[test]
    fn reject_invalid_inputs_and_signed_branch_changes_before_publication() {
        let mut s = sketch(&[("a", 10., 1.), ("b", 10., -1.)]);
        s.constraints = vec![
            rule("pin", Rule::Fixed { point: "a".into() }),
            rule("span", distance("a", "b", Direction::V, "h")),
        ];
        let valid = mm(&[("h", -2.)]);
        let accepted = s.solve(&valid).unwrap();
        for h in [0., 2.] {
            let err = s.solve(&mm(&[("h", h)])).unwrap_err();
            assert_eq!(err.code, "sketch.branch");
            assert_eq!(err.path, "/sketch/constraints/1");
        }
        for h in [f64::NAN, f64::INFINITY, -1002., -2001.] {
            assert!(s.solve(&mm(&[("h", h)])).is_err());
        }
        assert_eq!(s.solve(&Values::new()).unwrap_err().code, "param.missing");
        let deg = Values::from([("h".into(), (Unit::Deg, -2.))]);
        assert_eq!(s.solve(&deg).unwrap_err().code, "param.units");
        assert_eq!(s.solve(&valid).unwrap(), accepted);
        s.points[1].v = 1.;
        assert_eq!(s.solve(&valid).unwrap().sketch.points[1].v, -1.);
        s.points[1].id = "a".into();
        assert_eq!(s.solve(&valid).unwrap_err().code, "doc.id");
        s.points.pop();
        assert_eq!(s.solve(&valid).unwrap_err().code, "sketch.constraint");
    }

    #[test]
    fn full_budget_high_mask_replay_and_recovery() {
        let mut s = sketch(&[]);
        assert_eq!(s.solve(&Values::new()).unwrap().freedom, 0);
        for i in 0..16 {
            let id = format!("p{i:02}");
            s.points.push(Point {
                id: id.clone(),
                u: i as f64,
                v: 0.,
            });
            if i != 0 {
                s.constraints.push(rule(
                    &format!("link{i}"),
                    distance(&format!("p{:02}", i - 1), &id, Direction::U, "step"),
                ));
            }
        }
        for i in 0..16 {
            s.constraints.push(rule(
                &format!("fix{i}"),
                Rule::Fixed {
                    point: format!("p{i:02}"),
                },
            ));
        }
        s.constraints
            .push(rule("last", distance("p00", "p15", Direction::U, "total")));
        let valid = mm(&[("step", 1.), ("total", 15.)]);
        let invalid = mm(&[("step", 1.), ("total", 16.)]);
        compare_elimination(&s, &valid);
        compare_elimination(&s, &invalid);
        let accepted = s.solve(&valid).unwrap();
        assert_eq!(accepted.freedom, 0);
        assert_eq!(accepted.redundant, ["last"]);
        for _ in 0..32 {
            let conflict = s.solve(&invalid).unwrap_err();
            assert_eq!(conflict.code, "sketch.conflict");
            assert!(conflict.message.contains("link15, last"));
            assert!(!conflict.message.contains("fix"));
            assert_eq!(s.solve(&valid).unwrap(), accepted);
        }
        s.constraints
            .push(rule("extra", distance("p00", "p01", Direction::U, "step")));
        assert_eq!(s.solve(&valid).unwrap_err().code, "budget.sketch");
        s.constraints.pop();
        s.circles.push(Circle {
            id: "extra".into(),
            center: "p00".into(),
            radius: 1.,
            construction: false,
        });
        assert_eq!(s.solve(&valid).unwrap_err().code, "budget.sketch");
        s.circles.pop();
        assert_eq!(s.solve(&valid).unwrap(), accepted);
    }
}
