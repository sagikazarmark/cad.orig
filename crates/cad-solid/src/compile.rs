use super::*;
use sha2::{Digest, Sha256};

type Graph = BTreeMap<String, BTreeSet<String>>;

#[derive(Debug, Serialize)]
pub struct Explanation {
    /// Full pre-command identity, distinct from the shape signature.
    pub source: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub selectable: BTreeMap<String, SelectionMap>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub selections: BTreeMap<String, Reference>,
    pub dependencies: Graph,
    pub order: Vec<String>,
    pub values: Values,
    pub sketches: BTreeMap<String, Sketch>,
    /// Evaluated geometry for this plan only. The Design retains the seeds.
    pub solutions: BTreeMap<String, Solution>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) extrusions: BTreeMap<String, extrusion::Plan>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) revolves: BTreeMap<String, revolve::Plan>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) finishes: BTreeMap<String, finish::Plan>,
    pub active: Vec<String>,
    pub signature: String,
    pub placements: usize,
    pub transforms: usize,
    pub booleans: usize,
}

impl Explanation {
    /// Include all consumers, including inactive features and parameter aliases.
    /// A topological pass is sufficient because dependencies precede consumers.
    pub fn include_consumers(&self, affected: &mut BTreeSet<String>) {
        for id in &self.order {
            if !affected.is_disjoint(&self.dependencies[id]) {
                affected.insert(id.clone());
            }
        }
    }

    /// The shape signature omits disconnected operations. Their validation
    /// must still run on a signature hit, including for CLI evaluation rows.
    pub fn can_reuse_evaluation(&self) -> bool {
        self.selections.is_empty()
            && self
                .extrusions
                .keys()
                .chain(self.revolves.keys())
                .all(|id| self.active.contains(id))
    }

    /// Keep the public output signature independent of inactive geometry.
    /// Assembly hits also stand in for live checks on inactive profile bodies.
    #[cfg(feature = "kernel")]
    pub fn assembly_signature(self) -> String {
        if self.can_reuse_evaluation() {
            return self.signature;
        }
        let mut hash = Sha256::new();
        hash.update(b"checked-profiles/");
        hash.update(self.signature);
        hash.update(serde_json::to_vec(&self.extrusions).unwrap());
        if !self.revolves.is_empty() {
            hash.update(serde_json::to_vec(&self.revolves).unwrap());
        }
        if !self.selections.is_empty() {
            hash.update(b"/selections/");
            hash.update(serde_json::to_vec(&self.selections).unwrap());
        }
        if !self.finishes.is_empty() {
            hash.update(b"/finishes/");
            hash.update(serde_json::to_vec(&self.finishes).unwrap());
        }
        format!("{:x}", hash.finalize())
    }
}

impl Operation {
    pub fn links(&self) -> Vec<&Link> {
        use Operation::*;
        match self {
            Selection { target, .. } => vec![target],
            Fillet {
                target, selection, ..
            }
            | Chamfer {
                target, selection, ..
            } => vec![target, selection],
            Extrude { sketch, .. } | Revolve { sketch, .. } => vec![sketch],
            Additive { target, sketch, .. } | Pocket { target, sketch, .. } => vec![target, sketch],
            Translate { input, .. }
            | Mirror { input, .. }
            | Rotate { input, .. }
            | RectangularPattern { input, .. } => {
                vec![input]
            }
            Difference { target, cutters } => std::iter::once(target).chain(cutters).collect(),
            Union { left, right } | Intersection { left, right } => vec![left, right],
            _ => vec![],
        }
    }
    pub fn properties(&self) -> Vec<(&str, Unit)> {
        use Operation::*;
        use Unit::*;
        let mm: Vec<&String> = match self {
            Fillet { radius, .. } => vec![radius],
            Chamfer { setback, .. } => vec![setback],
            Extrude { depth, .. }
            | Additive { depth, .. }
            | Pocket {
                depth: PocketDepth::Blind(depth),
                ..
            } => vec![depth],
            Sketch(s) => return s.dimensions().map(|id| (id, Mm)).collect(),
            SurfaceHole(h) => return h.fields().into_iter().map(|(_, id, u)| (id, u)).collect(),
            Box {
                width,
                depth,
                height,
            } => vec![width, depth, height],
            RoundedBox {
                width,
                depth,
                height,
                radius,
            } => vec![width, depth, height, radius],
            Cylinder { diameter, height } => vec![diameter, height],
            Obround {
                width,
                length,
                height,
            } => vec![width, length, height],
            Stepped {
                diameter,
                head,
                height,
                recess,
            }
            | Tapered {
                diameter,
                head,
                height,
                recess,
            } => vec![diameter, head, height, recess],
            Mirror { offset, .. } => vec![offset],
            Translate { x, y, z, .. } => vec![x, y, z],
            Rotate { angle, .. } | Revolve { angle, .. } => return vec![(angle, Deg)],
            RectangularPattern {
                pitch_x,
                pitch_y,
                count_x,
                count_y,
                ..
            } => {
                return vec![
                    (pitch_x, Mm),
                    (pitch_y, Mm),
                    (count_x, Scalar),
                    (count_y, Scalar),
                ];
            }
            _ => vec![],
        };
        mm.into_iter().map(|s| (s.as_str(), Mm)).collect()
    }
    pub fn role(&self) -> Role {
        match self {
            Self::RectangularPattern { .. } => Role::Pattern,
            Self::Sketch(_) => Role::Sketch,
            Self::Selection { .. } => Role::Selection,
            _ => Role::Solid,
        }
    }
}

pub(super) fn name(s: &str) -> bool {
    (1..=32).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn sorted(graph: &Graph, paths: &BTreeMap<String, String>) -> Check<Vec<String>> {
    let mut result = vec![];
    let mut remaining = graph.clone();
    while !remaining.is_empty() {
        let Some((id, _)) = remaining.iter().find(|(_, refs)| refs.is_empty()) else {
            let mut chain = vec![];
            let mut node = remaining.first_key_value().unwrap().0;
            while !chain.contains(node) {
                chain.push(node.clone());
                node = remaining[node].first().unwrap();
            }
            chain.push(node.clone());
            return Err(issue(
                "graph.cycle",
                &paths[node],
                node,
                chain.join(" → "),
                "break the cycle by changing a reference",
            ));
        };
        let id = id.clone();
        remaining.remove(&id);
        for refs in remaining.values_mut() {
            refs.remove(&id);
        }
        result.push(id);
    }
    Ok(result)
}

#[derive(Clone, Copy)]
struct Bound {
    count: usize,
    // Conservative maximum distance from the part origin, invariant under rotation.
    reach: f64,
    leaves: usize,
}
#[derive(Default)]
struct Budget {
    placements: usize,
    transforms: usize,
    booleans: usize,
}
impl Budget {
    fn check(
        &mut self,
        f: &Feature,
        path: &str,
        values: &Values,
        bounds: &BTreeMap<String, Bound>,
        extrusions: &BTreeMap<String, extrusion::Plan>,
        revolves: &BTreeMap<String, revolve::Plan>,
    ) -> Check<Bound> {
        use Operation::*;
        let err = |code, actual: String, repair: &str| issue(code, path, &f.id, actual, repair);
        let v = |id: &String| values[id].1;
        let span = |id: &String| -> Check<f64> {
            let n = v(id);
            if !(0.1..=1000.).contains(&n) {
                return Err(err(
                    "shape.span",
                    format!("{id}={n}"),
                    "set dimensions to 0.1–1000 mm",
                ));
            }
            Ok(n)
        };
        let solid = |reach| Bound {
            count: 1,
            reach,
            leaves: 1,
        };
        let b = match &f.op {
            Fillet { target, .. } | Chamfer { target, .. } => {
                let mut b = bounds[&target.id];
                // Box minus cylinder, then subtract; or rotate and translate a box.
                let rounded = matches!(f.op, Fillet { .. });
                self.transforms += if rounded { 1 } else { 2 };
                let tools = if rounded { 2 } else { 1 };
                self.booleans += tools;
                b.leaves += tools;
                b
            }
            Revolve { .. } => {
                let plan = revolves[&f.id];
                // Three translated cylinders, plus a clipping box on partial turns.
                let partial = usize::from(plan.angle.abs() < 360.);
                self.transforms += 3;
                self.booleans += 2 + partial;
                Bound {
                    count: 1,
                    reach: plan.reach(),
                    leaves: 3 + partial,
                }
            }
            Extrude { .. } | Additive { .. } | Pocket { .. } => {
                let plan = &extrusions[&f.id];
                let mut bound = solid(plan.reach());
                if plan.modified() {
                    self.booleans += 1;
                    bound.leaves += 1;
                }
                self.transforms += usize::from(plan.circular_tool());
                bound
            }
            Sketch(_) | Selection { .. } => {
                if let Sketch(sketch) = &f.op {
                    sketch.check_dimensions(path, values)?;
                }
                Bound {
                    count: 0,
                    reach: 0.,
                    leaves: 0,
                }
            }
            SurfaceHole(h) => {
                let s = h
                    .section(values)
                    .map_err(|why| err("shape.hole", "invalid surface dimensions".into(), why))?;
                self.transforms += 1 + usize::from(h.bottom);
                solid(s.thickness + v(&h.overrun) + s.tool_diameter / 2.)
            }
            Box {
                width,
                depth,
                height,
            }
            | RoundedBox {
                width,
                depth,
                height,
                ..
            } => {
                let (w, d, h) = (span(width)?, span(depth)?, span(height)?);
                if let RoundedBox { radius, .. } = &f.op
                    && (v(radius) < 0.05 || 2. * v(radius) + 0.01 >= w.min(d))
                {
                    return Err(err(
                        "shape.radius",
                        format!("{radius}={} for {w}×{d}", v(radius)),
                        "use R≥0.05 mm with straight runs >0.01 mm",
                    ));
                }
                solid((w + d) / 2. + h)
            }
            Cylinder { diameter, height } => solid(span(diameter)? / 2. + span(height)?),
            Obround {
                width,
                length,
                height,
            } => {
                let (w, l, h) = (span(width)?, span(length)?, span(height)?);
                if l <= w + 0.01 {
                    return Err(err(
                        "shape.obround",
                        format!("width {w}, length {l}"),
                        "make overall length exceed width by more than 0.01 mm",
                    ));
                }
                solid(l / 2. + h)
            }
            Stepped {
                diameter,
                head,
                height,
                recess,
            }
            | Tapered {
                diameter,
                head,
                height,
                recess,
            } => {
                let (a, b, h, r) = (span(diameter)?, span(head)?, span(height)?, span(recess)?);
                if b <= a + 0.02 || h < r + 0.1 {
                    return Err(err(
                        "shape.profile",
                        format!("diameters {a}, {b}; height {h}, recess {r}"),
                        "increase head diameter by more than 0.02 mm and leave at least 0.1 mm of shaft",
                    ));
                }
                solid(b / 2. + h)
            }
            Mirror { input, offset, .. } => {
                self.transforms += 1;
                let mut b = bounds[&input.id];
                b.reach += 2. * v(offset).abs();
                b
            }
            Translate { input, x, y, z } => {
                self.transforms += 1;
                let mut b = bounds[&input.id];
                b.reach += v(x).abs() + v(y).abs() + v(z).abs();
                b
            }
            Rotate { input, angle, .. } => {
                if v(angle).abs() > 3600. {
                    return Err(err(
                        "shape.angle",
                        format!("{angle}={}", v(angle)),
                        "use ±3600 degrees or less",
                    ));
                }
                self.transforms += 1;
                bounds[&input.id]
            }
            RectangularPattern {
                input,
                count_x,
                count_y,
                pitch_x,
                pitch_y,
            } => {
                let mut b = bounds[&input.id];
                for (n, p) in [(count_x, pitch_x), (count_y, pitch_y)] {
                    let k = v(n);
                    if !(1.0..=16.).contains(&k) || k.fract() != 0. || (k > 1. && v(p).abs() < 0.1)
                    {
                        return Err(err(
                            "pattern.range",
                            format!("{n}={k}, {p}={}", v(p)),
                            "use counts 1–16 and pitch magnitude ≥0.1 mm on repeated axes",
                        ));
                    }
                    b.count = b
                        .count
                        .checked_mul(k as usize)
                        .filter(|&x| x <= 64)
                        .ok_or_else(|| {
                            err(
                                "budget.pattern",
                                format!("{} × {k}", b.count),
                                "reduce nested expansion to 64 placements",
                            )
                        })?;
                    b.reach += (k - 1.) * v(p).abs();
                }
                self.placements += b.count;
                self.transforms += b.count;
                b
            }
            Union { left, right } | Intersection { left, right } => {
                self.booleans += 1;
                let (a, b) = (bounds[&left.id], bounds[&right.id]);
                Bound {
                    count: 1,
                    reach: a.reach.max(b.reach),
                    leaves: a.leaves + b.leaves,
                }
            }
            Difference { target, cutters } => {
                let mut b = bounds[&target.id];
                for c in cutters {
                    let tool = bounds[&c.id];
                    self.booleans += tool.count;
                    b.leaves += tool.count * tool.leaves;
                }
                if f.suppressed { bounds[&target.id] } else { b }
            }
        };
        // Every parent has already passed these limits. Even 32 tools ×
        // 64 placements × 128 leaves fits usize on the worker.
        if self.placements > 64
            || self.transforms > 96
            || self.booleans > 32
            || b.reach > 2000.
            || b.leaves > 128
        {
            return Err(err(
                "budget.work",
                format!(
                    "placements {}, transforms {}, Booleans {}, reach {}, leaves {}",
                    self.placements, self.transforms, self.booleans, b.reach, b.leaves
                ),
                "reduce to 64 placements, 96 transforms, 32 Booleans, 2000 mm reach and 128 expanded primitive operands",
            ));
        }
        Ok(b)
    }
}

impl Document {
    pub fn compile(&self) -> Check<Explanation> {
        if self.parameters.len() > 64 || !(1..=32).contains(&self.history.len()) {
            return Err(issue(
                "budget.source",
                "",
                "document",
                format!(
                    "{} parameters and {} features",
                    self.parameters.len(),
                    self.history.len()
                ),
                "use ≤64 parameters and 1–32 features",
            ));
        }
        let mut paths = BTreeMap::new();
        let mut graph = Graph::new();
        let mut symbols = BTreeSet::new();
        let mut work = 0;
        let params: BTreeMap<_, _> = self.parameters.iter().map(|p| (p.id.as_str(), p)).collect();
        let ops: BTreeMap<_, _> = self.history.iter().map(|f| (&f.id, f)).collect();
        for (prefix, i, id, label) in self
            .parameters
            .iter()
            .enumerate()
            .map(|(i, p)| ("parameters", i, &p.id, &p.label))
            .chain(
                self.history
                    .iter()
                    .enumerate()
                    .map(|(i, f)| ("history", i, &f.id, &f.label)),
            )
        {
            let path = format!("/{prefix}/{i}");
            if !name(id) || paths.insert(id.clone(), path.clone()).is_some() {
                return Err(issue(
                    "doc.id",
                    &format!("{path}/id"),
                    id,
                    "invalid or duplicate ID",
                    "choose a unique 1–32 byte ASCII identifier",
                ));
            }
            if label.trim().is_empty() || label.len() > 128 || label.chars().any(char::is_control) {
                return Err(issue(
                    "doc.label",
                    &format!("{path}/label"),
                    id,
                    label.len(),
                    "use 1–128 printable UTF-8 bytes",
                ));
            }
        }
        for p in &self.parameters {
            let path = &paths[&p.id];
            if !name(&p.symbol)
                || p.symbol.as_bytes()[0].is_ascii_digit()
                || !symbols.insert(&p.symbol)
            {
                return Err(issue(
                    "param.symbol",
                    &format!("{path}/symbol"),
                    &p.id,
                    &p.symbol,
                    "choose a unique ASCII identifier beginning with a letter or _",
                ));
            }
            let refs = graph.entry(p.id.clone()).or_default();
            p.expr.inspect(refs, 1, &mut work).map_err(|why| {
                issue(
                    "budget.expression",
                    path,
                    &p.id,
                    format!("node {work} or depth >16"),
                    why,
                )
            })?;
            for r in refs.iter() {
                if !params.contains_key(r.as_str()) {
                    return Err(issue(
                        "param.missing",
                        &format!("{path}/expr"),
                        &p.id,
                        r,
                        "restore the referenced parameter",
                    ));
                }
            }
        }
        let mut ids = paths.keys().cloned().collect();
        let mut sketch_budget = sketch::SketchBudget::default();
        let mut sketches = BTreeMap::new();
        for f in &self.history {
            let path = format!("{}/op", paths[&f.id]);
            if let Operation::Sketch(sketch) = &f.op {
                sketch.check_structure(
                    &format!("{path}/sketch"),
                    &f.id,
                    &mut ids,
                    &mut sketch_budget,
                )?;
                sketches.insert(f.id.clone(), sketch.clone());
            }
            if f.suppressed && !matches!(f.op, Operation::Difference { .. }) {
                return Err(issue(
                    "feature.suppressed",
                    &path,
                    &f.id,
                    "no typed bypass",
                    "restore this feature; only Difference can bypass to target",
                ));
            }
            if let Operation::Difference { cutters, .. } = &f.op
                && !(1..=32).contains(&cutters.len())
            {
                return Err(issue(
                    "budget.cutters",
                    &path,
                    &f.id,
                    cutters.len(),
                    "specify 1–32 cutters",
                ));
            }
            let refs = graph.entry(f.id.clone()).or_default();
            for (i, l) in f.op.links().iter().enumerate() {
                let producer = ops.get(&l.id).ok_or_else(|| {
                    issue(
                        "ref.missing",
                        &path,
                        &f.id,
                        &l.id,
                        "restore or explicitly rewire the producer",
                    )
                })?;
                let collection = matches!(f.op, Operation::RectangularPattern { .. })
                    || i > 0 && matches!(f.op, Operation::Difference { .. });
                let sketch = matches!(
                    (&f.op, i),
                    (Operation::Extrude { .. } | Operation::Revolve { .. }, 0)
                        | (Operation::Additive { .. } | Operation::Pocket { .. }, 1)
                );
                let edge = i == 1 && f.op.finish_binding().is_some();
                let allowed = if edge {
                    l.role == Role::Selection
                } else if sketch {
                    l.role == Role::Sketch
                } else {
                    l.role == Role::Solid || collection && l.role == Role::Pattern
                };
                if producer.op.role() != l.role || !allowed {
                    return Err(issue(
                        "port.type",
                        &path,
                        &f.id,
                        format!("{}.{:?} from {:?}", l.id, l.role, producer.op.role()),
                        if edge {
                            "choose a saved edge selection"
                        } else if sketch {
                            "select a sketch output"
                        } else {
                            "use a solid, or a pattern for cutters and patterns"
                        },
                    ));
                }
                refs.insert(l.id.clone());
            }
            for (id, _) in f.op.properties() {
                if !params.contains_key(id) {
                    return Err(issue(
                        "param.missing",
                        &path,
                        &f.id,
                        id,
                        "bind an existing parameter value",
                    ));
                }
                refs.insert(id.into());
            }
        }
        if self.root.role != Role::Solid
            || ops
                .get(&self.root.id)
                .is_none_or(|f| f.op.role() != Role::Solid)
        {
            return Err(issue(
                "root.invalid",
                "/root",
                &self.root.id,
                format!("{:?}", self.root.role),
                "select an existing solid output",
            ));
        }
        let order = sorted(&graph, &paths)?;
        let mut values = Values::new();
        let mut solutions = BTreeMap::new();
        let mut extrusions = BTreeMap::new();
        let mut revolves = BTreeMap::new();
        let mut bounds = BTreeMap::new();
        let mut budget = Budget::default();
        for id in &order {
            let path = &paths[id];
            if let Some(p) = params.get(id.as_str()) {
                values.insert(
                    id.clone(),
                    p.expr.eval(&values, &format!("{path}/expr"), id)?,
                );
            } else {
                let f = ops[id];
                for (r, unit) in f.op.properties() {
                    if values[r].0 != unit {
                        return Err(issue(
                            "param.units",
                            path,
                            id,
                            format!("{r}={:?}", values[r].0),
                            &format!("supply {unit:?}"),
                        ));
                    }
                }
                if let Some(plan) = extrusion::resolve(f, path, &values, &solutions, &extrusions)? {
                    extrusions.insert(id.clone(), plan);
                }
                if let Some(plan) = revolve::resolve(f, path, &values, &solutions)? {
                    revolves.insert(id.clone(), plan);
                }
                bounds.insert(
                    id.clone(),
                    budget.check(f, path, &values, &bounds, &extrusions, &revolves)?,
                );
                if let Operation::Sketch(sketch) = &f.op {
                    let solved = sketch.solve(&values).map_err(|mut d| {
                        d.path = format!("{path}/op{}", d.path);
                        d.message = format!("{id}: {}", d.message);
                        d
                    })?;
                    solutions.insert(id.clone(), solved);
                }
            }
        }
        let selectable: BTreeMap<_, _> = extrusions
            .keys()
            .filter_map(|id| {
                selection::map(self, id, &solutions, &extrusions).map(|map| (id.clone(), map))
            })
            .collect();
        let mut selections = BTreeMap::new();
        for f in &self.history {
            let Operation::Selection { target, reference } = &f.op else {
                continue;
            };
            let path = format!("{}/op/selection", paths[&f.id]);
            if selections.len() >= 16 {
                return Err(issue(
                    "budget.selections",
                    &path,
                    &f.id,
                    "too many selections",
                    "keep at most 16 saved selections",
                ));
            }
            if !selectable
                .get(&target.id)
                .is_some_and(|map| map.contains(reference))
            {
                return Err(issue(
                    "selection.changed",
                    &path,
                    &f.id,
                    format!("changed or missing boundary on {}", target.id),
                    "cancel and restore the original producer, or remove this selection before editing and select again",
                ));
            }
            selections.insert(f.id.clone(), reference.as_ref().clone());
        }
        let finishes = finish::resolve(self, &order, &values, &selectable, &paths)?;
        let mut design = Design::new(self);
        // Cargo features can change serde_json's map iteration order.
        design.parameters.sort_all_objects();
        if serde_json::to_vec_pretty(&design).unwrap().len() > cad_input::DESIGN_BYTES {
            return Err(issue(
                "budget.bytes",
                "",
                "document",
                "over 1 MiB",
                "shorten the pretty Design",
            ));
        }
        let mut live = BTreeSet::from([&self.root.id]);
        for id in order.iter().rev() {
            if live.contains(id) {
                let f = ops[id];
                for l in
                    f.op.links()
                        .into_iter()
                        .take(if f.suppressed { 1 } else { usize::MAX })
                {
                    live.insert(&l.id);
                }
            }
        }
        let active: Vec<_> = order
            .iter()
            .filter(|id| live.contains(id))
            .cloned()
            .collect();
        let mut hash = Sha256::new();
        hash.update(format!("{}/{}", Self::ID, Self::VERSION));
        hash.update(serde_json::to_vec(&self.root).unwrap());
        for id in &active {
            let f = ops[id];
            if let Operation::Difference { target, .. } = &f.op
                && f.suppressed
            {
                hash.update(serde_json::to_vec(&(id, "bypass", target)).unwrap());
            } else {
                let inputs: Vec<_> =
                    f.op.properties()
                        .iter()
                        .map(|(r, _)| values[*r].1.to_bits())
                        .collect();
                hash.update(serde_json::to_vec(&(id, &f.op, inputs)).unwrap());
            }
        }
        Ok(Explanation {
            source: format!("{:x}", Sha256::digest(serde_json::to_vec(&design).unwrap())),
            selectable,
            selections,
            extrusions,
            revolves,
            finishes,
            solutions,
            sketches,
            dependencies: graph,
            order,
            values,
            active,
            signature: format!("{:x}", hash.finalize()),
            placements: budget.placements,
            booleans: budget.booleans,
            transforms: budget.transforms,
        })
    }
}
