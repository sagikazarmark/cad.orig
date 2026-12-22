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
        crate::input::scan(bytes, crate::project::DESIGN_BYTES, !single)?;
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
        if let Add {
            parameter: Parameter { id, .. },
        }
        | Insert {
            feature: Feature { id, .. },
        } = &e
            && (!used.insert(id.clone()) || used.len() > 4096)
        {
            return Err(issue(
                "edit.id",
                "/id",
                id,
                "reserved ID or exhausted session",
                "use a fresh ID or reopen after 4096 allocations",
            ));
        }
        match e {
            Add { parameter } => self.parameters.push(parameter),
            Set { id, expr } => self.parameter(&id)?.expr = expr,
            Formula { id, text } => self.parameter(&id)?.expr = self.parse_expression(&text)?,
            Symbol { id, symbol } => self.parameter(&id)?.symbol = symbol,
            Insert { feature } => self.history.push(feature),
            Properties { id, op } => {
                let old = &mut self.feature(&id)?.op;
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
                *old = op;
            }
            Rewire { id, port, source } => {
                let dest = match (&mut self.feature(&id)?.op, port) {
                    (
                        Translate { input, .. }
                        | Mirror { input, .. }
                        | Rotate { input, .. }
                        | RectangularPattern { input, .. },
                        Port::Input,
                    ) => Some(input),
                    (Difference { target, .. }, Port::Target) => Some(target),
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

impl Session {
    pub fn history_lengths(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    pub fn reserved(&self, id: &str) -> bool {
        self.used.contains(id)
    }
    pub fn new(source: Document) -> Check<Self> {
        source.compile()?;
        let used = source
            .history
            .iter()
            .map(|f| f.id.clone())
            .chain(source.parameters.iter().map(|p| p.id.clone()))
            .collect();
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
                    next.edit(e.clone(), &mut used).map_err(|mut d| {
                        d.path = format!("/action/batch/edits/{i}{}", d.path);
                        d
                    })?;
                }
                next
            }
        };
        let plan = next.compile()?;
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
            for id in &graph.order {
                if !affected.is_disjoint(&graph.dependencies[id]) {
                    affected.insert(id.clone());
                }
            }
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
