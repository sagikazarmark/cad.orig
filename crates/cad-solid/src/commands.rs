use super::*;
use std::collections::VecDeque;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub expected_revision: u64,
    pub action: Action,
}
impl Command {
    /// Bounded JSON ingress shared by single-Apply and transcript clients.
    pub fn parse(bytes: &[u8], single: bool) -> Check<Vec<Self>> {
        if single {
            cad_input::preflight(bytes, cad_input::DESIGN_BYTES)?;
        } else {
            cad_input::preflight_transcript(bytes)?;
        }
        let value: serde_json::Value = serde_json::from_slice(bytes)
            .map_err(|e| issue("edit.syntax", "", "command", e, "check JSON syntax"))?;
        let rows = if single {
            std::slice::from_ref(&value)
        } else {
            value.as_array().map(Vec::as_slice).unwrap_or_default()
        };
        if !(1..=128).contains(&rows.len()) {
            return Err(issue(
                "edit.length",
                "",
                "transcript",
                rows.len(),
                "use 1–128 commands",
            ));
        }
        rows.iter()
            .enumerate()
            .map(|(index, row)| {
                let prefix = if single {
                    String::new()
                } else {
                    format!("/{index}")
                };
                let command: Self = parameters::decode(row).map_err(|mut d| {
                    d.path = format!("{prefix}{}", d.path);
                    d.code = "edit.syntax".into();
                    d
                })?;
                check_wire(row, &serde_json::json!(command), &prefix)?;
                Ok(command)
            })
            .collect()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Batch { edits: Vec<Edit> },
    Undo,
    Redo,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    Add {
        parameter: Parameter,
    },
    Set {
        id: String,
        expr: Expr,
    },
    Formula {
        id: String,
        text: String,
    },
    Symbol {
        id: String,
        symbol: String,
    },
    Insert {
        feature: Feature,
    },
    Select {
        source: String,
        id: String,
        label: String,
        target: Link,
        reference: Box<Reference>,
    },
    Reselect {
        source: String,
        id: String,
        target: Link,
        reference: Box<Reference>,
    },
    /// Append a finish on the current solid and make its result the output.
    Finish {
        source: String,
        id: String,
        label: String,
        op: Operation,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parameter: Option<Parameter>,
    },
    /// Full property set of the same kind; connectivity changes are explicit.
    Properties {
        id: String,
        op: Operation,
    },
    Rewire {
        id: String,
        port: Port,
        source: Link,
    },
    Rename {
        id: String,
        label: String,
    },
    Suppress {
        id: String,
        suppressed: bool,
    },
    Delete {
        id: String,
    },
    Reorder {
        id: String,
        index: usize,
    },
    Root {
        source: Link,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Port {
    Input,
    Sketch,
    Target,
    Cutter { index: usize },
    Left,
    Right,
}

#[derive(Serialize)]
pub struct Change {
    pub revision: u64,
    pub affected: BTreeSet<String>,
    pub geometry_changed: bool,
    pub plan: Explanation,
}

#[derive(Clone)]
pub struct Session {
    source: Document,
    revision: u64,
    undo: VecDeque<Document>,
    redo: Vec<Document>,
    used: BTreeSet<String>,
}

fn missing(id: &str) -> Diagnostic {
    issue(
        "edit.missing",
        "/id",
        id,
        "absent ID",
        "supply an existing object of the correct kind",
    )
}

fn finish_error(id: &str) -> Diagnostic {
    issue(
        "edit.finish",
        "",
        id,
        "invalid finish or changed edge binding",
        "use a separate Finish edit with the current source, output and saved edge; remove dependent finishes before replacing an edge",
    )
}

fn selection_error(id: &str) -> Diagnostic {
    issue(
        "edit.selection",
        "",
        id,
        "invalid or stale selection command",
        "select or reselect on the current output as one separate edit using the current source digest",
    )
}

impl Document {
    fn parameter(&mut self, id: &str) -> Check<&mut Parameter> {
        self.parameters
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| missing(id))
    }
    fn feature(&mut self, id: &str) -> Check<&mut Feature> {
        self.history
            .iter_mut()
            .find(|f| f.id == id)
            .ok_or_else(|| missing(id))
    }
    fn edit(&mut self, e: Edit, used: &mut BTreeSet<String>) -> Check<()> {
        use Edit::*;
        use Operation::*;
        match e {
            Add { parameter } => {
                reserve(used, &parameter.id, "/add/parameter/id")?;
                self.parameters.push(parameter)
            }
            Set { id, expr } => self.parameter(&id)?.expr = expr,
            Formula { id, text } => self.parameter(&id)?.expr = self.parse_expression(&text)?,
            Symbol { id, symbol } => self.parameter(&id)?.symbol = symbol,
            Select {
                id,
                label,
                target,
                reference,
                ..
            } => {
                reserve(used, &id, "/select/id")?;
                self.history.push(Feature {
                    id,
                    label,
                    suppressed: false,
                    op: Selection { target, reference },
                });
            }
            Reselect {
                id,
                target,
                reference,
                ..
            } => {
                let old = &mut self.feature(&id)?.op;
                if !matches!(old, Selection { .. }) {
                    return Err(selection_error(&id));
                }
                *old = Selection { target, reference };
            }
            Finish {
                id,
                label,
                op,
                parameter,
                ..
            } => {
                reserve(used, &id, "/finish/id")?;
                if let Some(p) = parameter {
                    if op.properties() != [(p.id.as_str(), Unit::Mm)] {
                        return Err(finish_error(&id));
                    }
                    reserve(used, &p.id, "/finish/parameter/id")?;
                    self.parameters.push(p);
                }
                self.root = Link {
                    id: id.clone(),
                    role: Role::Solid,
                };
                self.history.push(Feature {
                    id,
                    label,
                    suppressed: false,
                    op,
                });
            }
            Insert { feature } => {
                if feature.op.finish_binding().is_some() {
                    return Err(finish_error(&feature.id));
                }
                if matches!(feature.op, Selection { .. }) {
                    return Err(selection_error(&feature.id));
                }
                reserve(used, &feature.id, "/insert/feature/id")?;
                if let Sketch(sketch) = &feature.op {
                    reserve_members(None, sketch, used, "/insert/feature/op/sketch")?;
                }
                self.history.push(feature)
            }
            Properties { id, op } => {
                let old = &mut self.feature(&id)?.op;
                if old.finish_binding() != op.finish_binding() {
                    return Err(finish_error(&id));
                }
                if matches!(old, Selection { .. }) || matches!(op, Selection { .. }) {
                    return Err(selection_error(&id));
                }
                if std::mem::discriminant(old) != std::mem::discriminant(&op)
                    || old.links() != op.links()
                {
                    return Err(issue(
                        "edit.properties",
                        "/op",
                        &id,
                        "changed kind or links",
                        "use rewire for connections or insert a new feature",
                    ));
                }
                if let (Sketch(before), Sketch(next)) = (&*old, &op) {
                    reserve_members(Some(before), next, used, "/properties/op/sketch")?;
                }
                *old = op;
            }
            Rewire { id, port, source } => {
                let dest = match (&mut self.feature(&id)?.op, port) {
                    (Fillet { .. } | Chamfer { .. }, _) => return Err(finish_error(&id)),
                    (Selection { .. }, _) => return Err(selection_error(&id)),
                    (
                        Translate { input, .. }
                        | Mirror { input, .. }
                        | Rotate { input, .. }
                        | RectangularPattern { input, .. },
                        Port::Input,
                    ) => Some(input),
                    (
                        Difference { target, .. } | Additive { target, .. } | Pocket { target, .. },
                        Port::Target,
                    ) => Some(target),
                    (
                        Extrude { sketch, .. }
                        | Additive { sketch, .. }
                        | Pocket { sketch, .. }
                        | Revolve { sketch, .. },
                        Port::Sketch,
                    ) => Some(sketch),
                    (Difference { cutters, .. }, Port::Cutter { index }) => cutters.get_mut(index),
                    (Union { left, .. } | Intersection { left, .. }, Port::Left) => Some(left),
                    (Union { right, .. } | Intersection { right, .. }, Port::Right) => Some(right),
                    _ => None,
                }
                .ok_or_else(|| {
                    issue(
                        "edit.port",
                        "/port",
                        &id,
                        "unknown input",
                        "choose an existing input port",
                    )
                })?;
                *dest = source;
            }
            Rename { id, label } => {
                if let Ok(p) = self.parameter(&id) {
                    p.label = label
                } else {
                    self.feature(&id)?.label = label
                }
            }
            Suppress { id, suppressed } => self.feature(&id)?.suppressed = suppressed,
            Delete { id } => {
                if self.feature(&id).is_err() {
                    self.parameter(&id)?;
                }
                self.parameters.retain(|p| p.id != id);
                self.history.retain(|p| p.id != id);
            }
            Reorder { id, index } => {
                let pos = self
                    .history
                    .iter()
                    .position(|f| f.id == id)
                    .ok_or_else(|| missing(&id))?;
                if index >= self.history.len() {
                    return Err(issue(
                        "edit.index",
                        "/index",
                        &id,
                        index,
                        "choose a zero-based history position",
                    ));
                }
                let f = self.history.remove(pos);
                self.history.insert(index, f);
            }
            Root { source } => self.root = source,
        }
        Ok(())
    }
}

// A batch may delete a new object before final document validation.
// Bound every reservation, including those transient objects.
fn reserve(used: &mut BTreeSet<String>, id: &str, path: &str) -> Check<()> {
    if !compile::name(id) {
        return Err(issue(
            "doc.id",
            path,
            "allocation",
            id.len(),
            "use 1–32 ASCII letters, digits or underscores",
        ));
    }
    if used.len() >= 4096 || !used.insert(id.to_owned()) {
        return Err(issue(
            "edit.id",
            path,
            id,
            "reserved ID or exhausted session",
            "use a fresh ID or reopen after 4096 allocations",
        ));
    }
    Ok(())
}

fn reserve_members(
    before: Option<&Sketch>,
    next: &Sketch,
    used: &mut BTreeSet<String>,
    path: &str,
) -> Check<()> {
    let existing: BTreeSet<_> = before.into_iter().flat_map(Sketch::members).collect();
    for (id, kind) in next.members() {
        if !existing.contains(&(id, kind)) {
            reserve(used, id, path)?;
        }
    }
    Ok(())
}

impl Session {
    pub fn history_lengths(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    pub fn reserved(&self, id: &str) -> bool {
        self.used.contains(id)
    }
    pub fn new(source: Document) -> Check<Self> {
        source.compile()?;
        let mut used: BTreeSet<_> = source
            .history
            .iter()
            .map(|f| f.id.clone())
            .chain(source.parameters.iter().map(|p| p.id.clone()))
            .collect();
        for feature in &source.history {
            if let Operation::Sketch(sketch) = &feature.op {
                reserve_members(None, sketch, &mut used, "/op/sketch")?;
            }
        }
        Ok(Self {
            source,
            revision: 0,
            undo: VecDeque::new(),
            redo: vec![],
            used,
        })
    }
    pub fn document(&self) -> &Document {
        &self.source
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn apply(&mut self, command: Command) -> Check<Change> {
        if command.expected_revision != self.revision || self.revision == u64::MAX {
            return Err(issue(
                "edit.revision",
                "/expected_revision",
                "session",
                command.expected_revision,
                &format!("refresh and use current revision {}", self.revision),
            ));
        }
        let old = self.source.compile()?;
        let mut used = self.used.clone();
        let empty = || {
            issue(
                "edit.history",
                "/action",
                "session",
                "empty history",
                "choose an available action",
            )
        };
        let next = match &command.action {
            Action::Undo => self.undo.back().ok_or_else(empty)?.clone(),
            Action::Redo => self.redo.last().ok_or_else(empty)?.clone(),
            Action::Batch { edits } => {
                if !(1..=128).contains(&edits.len()) {
                    return Err(issue(
                        "budget.edits",
                        "/action/batch/edits",
                        "batch",
                        edits.len(),
                        "supply 1–128 edits",
                    ));
                }
                let mut next = self.source.clone();
                for (i, e) in edits.iter().enumerate() {
                    if let Edit::Finish { source, id, op, .. } = e
                        && (edits.len() != 1
                            || *source != old.source
                            || op
                                .finish_binding()
                                .is_none_or(|(target, _, _)| *target != self.source.root))
                    {
                        let mut d = finish_error(id);
                        d.path = format!("/action/batch/edits/{i}");
                        return Err(d);
                    }
                    if let Edit::Select {
                        source, target, id, ..
                    }
                    | Edit::Reselect {
                        source, target, id, ..
                    } = e
                        && (edits.len() != 1
                            || *source != old.source
                            || *target != self.source.root)
                    {
                        let mut d = selection_error(id);
                        d.path = format!("/action/batch/edits/{i}");
                        return Err(d);
                    }
                    next.edit(e.clone(), &mut used).map_err(|mut d| {
                        d.path = format!("/action/batch/edits/{i}{}", d.path);
                        d
                    })?;
                }
                next
            }
        };
        // Check the final operands, including batches which rewire both ports.
        // Older files can still be opened and repaired or suppressed.
        for feature in &next.history {
            if !feature.suppressed
                && let Operation::Difference { target, cutters } = &feature.op
                && cutters.iter().any(|c| c.id == target.id)
            {
                return Err(issue(
                    "edit.cutter",
                    "/history",
                    &feature.id,
                    "the target cannot cut itself",
                    "choose a different solid or create a new cutter",
                ));
            }
        }
        let plan = next.compile()?;
        // A zero seed can acquire a direction on first solve. Compare the
        // accepted and proposed drives too: a property batch must not bypass
        // branch protection by replacing a seed. History restores a previously
        // checked state, including the original aligned position.
        if matches!(command.action, Action::Batch { .. }) {
            for (id, sketch) in &plan.sketches {
                let Some(before) = old.sketches.get(id) else {
                    continue;
                };
                sketch.check_directions(id, before, &old.values, &plan.values)?;
            }
        }
        let mut affected = BTreeSet::new();
        for (a, b) in [(&self.source, &next), (&next, &self.source)] {
            for p in &a.parameters {
                if !b
                    .parameters
                    .iter()
                    .any(|q| q.id == p.id && q.expr == p.expr)
                {
                    affected.insert(p.id.clone());
                }
            }
            for f in &a.history {
                if !b
                    .history
                    .iter()
                    .any(|g| g.id == f.id && g.op == f.op && g.suppressed == f.suppressed)
                {
                    affected.insert(f.id.clone());
                }
            }
        }
        for graph in [&old, &plan] {
            graph.include_consumers(&mut affected);
        }
        let previous = std::mem::replace(&mut self.source, next);
        match command.action {
            Action::Undo => {
                self.undo.pop_back();
                self.redo.push(previous);
            }
            Action::Redo => {
                self.redo.pop();
                self.undo.push_back(previous);
            }
            Action::Batch { .. } => {
                self.redo.clear();
                self.undo.push_back(previous);
                if self.undo.len() > 64 {
                    self.undo.pop_front();
                }
            }
        }
        self.used = used;
        self.revision += 1;
        Ok(Change {
            revision: self.revision,
            geometry_changed: old.signature != plan.signature,
            affected,
            plan,
        })
    }
}

impl Sketch {
    /// Both sketches must have been solved against their respective values.
    pub(super) fn check_directions(
        &self,
        id: &str,
        before: &Self,
        old: &Values,
        new: &Values,
    ) -> Check<()> {
        for c in &self.constraints {
            let Rule::Distance {
                start,
                end,
                axis,
                value,
            } = &c.rule
            else {
                continue;
            };
            let Some(same_id) = before.constraints.iter().find(|r| r.id == c.id) else {
                // Removing a drive and defining one with a fresh ID is
                // the explicit way to change direction.
                continue;
            };
            let span = |r: &Constraint| match &r.rule {
                Rule::Distance {
                    start: a,
                    end: b,
                    axis: dir,
                    value: v,
                } if dir == axis && ((a, b) == (start, end) || (a, b) == (end, start)) => {
                    // Compare in the original direction even if the endpoints moved.
                    let proposed = new[value].1;
                    Some((old[v].1, if start == a { proposed } else { -proposed }))
                }
                _ => None,
            };
            // A whole-sketch Properties edit can exchange IDs between
            // rules. A reused ID cannot turn an old span into a new one.
            // A redundant zero equation may coexist with a tiny nonzero
            // drive. Keep an unchanged zero, but if it acquires a direction
            // check it against every established drive on this span.
            if span(same_id) == Some((0., 0.)) {
                continue;
            }
            for (from, to) in before.constraints.iter().filter_map(span) {
                if from != 0. && (to == 0. || from.is_sign_positive() != to.is_sign_positive()) {
                    return Err(issue(
                        "sketch.branch",
                        "/action/batch",
                        &c.id,
                        format!("{id}: {from} → {to} mm"),
                        "keep the direction or remove the constraint and define a new one",
                    ));
                }
            }
        }
        Ok(())
    }
}
