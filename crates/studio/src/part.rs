//! All editor-only state lives for one keyed mount. No history in the Design.
use crate::projects::{self, Desk};
use dioxus::prelude::*;
use generators::solid_part::{Action, editing::*, *};
use wasm_bindgen::{JsCast, closure::Closure};
mod holes;
mod operations;
use operations::*;

fn element(id: &str) -> Option<web_sys::HtmlElement> {
    web_sys::window()?
        .document()?
        .get_element_by_id(id)?
        .dyn_into()
        .ok()
}
pub fn click(id: &str) {
    if let Some(b) = element(id) {
        b.click();
    }
}
pub fn focus(id: String) {
    let cb = Closure::once_into_js(move || {
        if web_sys::window()
            .unwrap()
            .document()
            .unwrap()
            .active_element()
            .is_some_and(|e| e.tag_name() == "INPUT" && e.id() != id)
        {
            return;
        }
        if let Some(b) = element(&id) {
            let _ = b.focus();
            if matches!(
                id.as_str(),
                "export-heading" | "assembly-heading" | "parameters" | "back-to-design"
            ) {
                b.scroll_into_view();
            } else if id == "properties"
                && let Some(panel) = element("part-output")
            {
                panel.set_scroll_top(0);
            }
        }
    });
    let _ = web_sys::window()
        .unwrap()
        .request_animation_frame(cb.unchecked_ref());
}

const PRIMITIVES: [&str; 6] = [
    "Box",
    "Rounded box",
    "Cylinder",
    "Obround",
    "Stepped",
    "Tapered",
];

fn shape_icon(kind: &str) -> Element {
    let path = match kind {
        "Box" => "M3 7l9-5 9 5v10l-9 5-9-5z M3 7l9 5 9-5M12 12v10",
        "Rounded box" => {
            "M3 9Q3 7 5 6L10 3Q12 2 14 3L19 6Q21 7 21 9V15Q21 17 19 18L14 21Q12 22 10 21L5 18Q3 17 3 15Z M4 8L10 11Q12 12 14 11L20 8M12 12V21"
        }
        "Cylinder" => "M4 6a8 3.5 0 1 0 16 0a8 3.5 0 1 0-16 0 M4 6v12a8 3.5 0 0 0 16 0V6",
        "Obround" => "M5 10l8-6c5-4 11 2 6 6l-8 6c-5 4-11-2-6-6z M3 13v4c0 4 5 6 8 3l8-6q2-1 2-4V7",
        "Stepped" => "M3 4H21V10H16V21H8V10H3Z M8 10H16",
        "Tapered" => "M3 4H21L16 11V21H8V11Z M8 11H16",
        _ => return rsx! {},
    };
    rsx! {svg { width: "20", height: "20", view_box: "0 0 24 24", fill:"none",
        stroke:"currentColor",stroke_width:"1.6",stroke_linejoin:"round", "aria-hidden":"true",
        path { d:path }
    }}
}

fn dimension_unit(key: &str) -> Unit {
    match key {
        "count_x" | "count_y" => Unit::Scalar,
        "angle" => Unit::Deg,
        _ => Unit::Mm,
    }
}

// Show the downstream operations from the committed graph, without running a
// second build on every keystroke or committing the draft.
fn changes(doc: &Document, plan: &Explanation, id: &str, form: &Form) -> Vec<String> {
    let old = Form::selected(doc, id);
    let mut result = vec![];
    let mut affected = std::collections::BTreeSet::from([id.to_owned()]);
    if form.kind == "Parameter" && old.text != form.text {
        result.push(format!("{}: {} → {}", old.symbol, old.text, form.text));
    }
    if form.options.existing {
        let bindings = doc
            .history
            .iter()
            .find(|f| f.id == id)
            .unwrap()
            .op
            .properties();
        for (i, ((key, before), (_, after))) in old.fields.iter().zip(&form.fields).enumerate() {
            if before != after || form.options.detached.contains(&i) {
                let local = form.options.detached.contains(&i);
                let scope = if local { " (local copy)" } else { "" };
                result.push(format!("{key}: {before} → {after}{scope}"));
                if !local
                    && let Some(&(pid, _)) = bindings.get(i)
                    && !matches!(doc.parse_expression(after), Ok(Expr::Ref { .. }))
                {
                    affected.insert(pid.to_owned());
                }
            }
        }
    }
    if !result.is_empty() {
        for key in &plan.order {
            if !affected.is_disjoint(&plan.dependencies[key]) {
                affected.insert(key.clone());
            }
        }
        let labels = names(
            doc,
            doc.history
                .iter()
                .filter(|f| affected.contains(&f.id))
                .map(|f| f.id.clone()),
        );
        if !labels.is_empty() {
            result.push(format!("Affects: {labels}"));
        }
    }
    result
}

#[derive(Default, Clone)]
struct Form {
    kind: String,
    label: String,
    symbol: String,
    text: String,
    fields: Vec<(String, String)>,
    options: Options,
    table: Vec<(String, String)>,
    hole: holes::Settings,
}

impl Form {
    fn new(kind: &str) -> Self {
        let fields: &[(&str, &str)] = match kind {
            "Box" => &[("width", "40mm"), ("depth", "30mm"), ("height", "5mm")],
            "Rounded box" => &[
                ("width", "40mm"),
                ("depth", "30mm"),
                ("height", "5mm"),
                ("radius", "2mm"),
            ],
            "Cylinder" => &[("diameter", "10mm"), ("height", "5mm")],
            "Obround" => &[("width", "5mm"), ("length", "12mm"), ("height", "8mm")],
            "Stepped" | "Tapered" => &[
                ("diameter", "4mm"),
                ("head", "8mm"),
                ("height", "8mm"),
                ("recess", "3mm"),
            ],
            "Mirror" => &[("offset", "0mm")],
            "Translate" => &[("x", "0mm"), ("y", "0mm"), ("z", "0mm")],
            "Rotate" => &[("angle", "90deg")],
            "Rectangular pattern" => &[
                ("pitch_x", "20mm"),
                ("pitch_y", "20mm"),
                ("count_x", "2"),
                ("count_y", "2"),
            ],
            _ => &[],
        };
        Self {
            kind: kind.into(),
            label: kind.into(),
            table: if kind == "Parameter table" {
                vec![Default::default(); 8]
            } else {
                vec![]
            },
            options: Options {
                output: matches!(kind, "Union" | "Subtract" | "Intersection"),
                ..Default::default()
            },
            fields: fields
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..Default::default()
        }
    }

    fn selected(doc: &Document, id: &str) -> Self {
        if let Some(p) = doc.parameters.iter().find(|p| p.id == id) {
            return Self {
                kind: "Parameter".into(),
                label: p.label.clone(),
                symbol: p.symbol.clone(),
                text: doc.display_expression(&p.expr).unwrap(),
                ..Default::default()
            };
        }
        let f = doc.history.iter().find(|f| f.id == id).unwrap();
        let mut form = Self::new(kind(&f.op));
        if let Operation::SurfaceHole(h) = &f.op {
            form.hole = holes::Settings::from(h);
            form.fields = form.hole.fields();
        }
        form.label = f.label.clone();
        form.options.existing = true;
        form.options.output = doc.root.id == id;
        if let Operation::Rotate { axis, .. } | Operation::Mirror { axis, .. } = f.op {
            form.options.axis = Some(axis);
        }
        form.options.ports = f.op.links().iter().map(|l| l.id.clone()).collect();
        for ((_, text), (key, _)) in form.fields.iter_mut().zip(f.op.properties()) {
            let p = doc.parameters.iter().find(|p| p.id == key).unwrap();
            *text = doc.display_expression(&p.expr).unwrap();
        }
        form
    }

    fn start(kind: &str, doc: Option<&Document>, selected: &str) -> Self {
        let mut form = Self::new(kind);
        if let Some(doc) = doc {
            let input = link(doc, selected)
                .ok()
                .filter(|l| l.role == Role::Solid || kind == "Rectangular pattern")
                .unwrap_or_else(|| doc.root.clone());
            form.options.ports = match kind {
                "Union" | "Intersection" | "Subtract" => vec![input.id, String::new()],
                "Translate" | "Rotate" | "Mirror" | "Rectangular pattern" => vec![input.id],
                _ => vec![],
            };
        }
        form
    }
    fn cutter_fields(&mut self) {
        self.fields = if self.options.cutter == "Surface hole" {
            self.hole.fields()
        } else {
            Self::new(&self.options.cutter).fields
        };
        if !self.options.cutter.is_empty() {
            self.fields.extend(Self::new("Translate").fields);
            if self.options.pattern {
                self.fields.extend(Self::new("Rectangular pattern").fields);
            }
        }
    }
}

struct State {
    session: Option<Session>,
    selected: String,
    form: Form,
    expected: Authority,
    revision: u64,
    notice: String,
    error: String,
    receipt: String,
    reset: u64,
}

impl State {
    fn select(&mut self, mut id: String) {
        self.error.clear();
        self.reset += 1;
        if let Some(s) = &self.session {
            let doc = s.document();
            if !doc.history.iter().any(|f| f.id == id) && !doc.parameters.iter().any(|p| p.id == id)
            {
                id = doc.root.id.clone();
            }
            self.form = Form::selected(doc, &id);
            self.selected = id;
            self.revision = s.revision();
        } else {
            self.form = Form::default();
        }
    }

    fn prepare(
        &self,
        blank: bool,
        action: Option<Action>,
    ) -> Result<(String, Command, Option<Document>), String> {
        let mut next = self.selected.clone();
        let mut edits = vec![];
        let mut first = None;
        if action.is_none() {
            let f = &self.form;
            if f.options.replace {
                let doc = self.session.as_ref().unwrap().document();
                edits = replace(doc, &self.selected, &f.text)?;
                next = f.text.clone();
            } else if f.kind == "Parameter" {
                let doc = self.session.as_ref().unwrap().document();
                let id = self.selected.clone();
                let old = doc.parameters.iter().find(|p| p.id == id).unwrap();
                if f.text != doc.display_expression(&old.expr).unwrap() {
                    edits.push(Edit::Formula {
                        id: id.clone(),
                        text: f.text.clone(),
                    });
                }
                if f.symbol != old.symbol {
                    edits.push(Edit::Symbol {
                        id: id.clone(),
                        symbol: f.symbol.clone(),
                    });
                }
                if f.label != old.label {
                    edits.push(Edit::Rename {
                        id,
                        label: f.label.clone(),
                    });
                }
            } else if f.kind == "Parameter table" {
                let session = self.session.as_ref().unwrap();
                let mut doc = session.document().clone();
                for (symbol, text) in &f.table {
                    if symbol.is_empty() && text.is_empty() {
                        continue;
                    }
                    if symbol.is_empty() || doc.parameters.iter().any(|p| p.symbol == *symbol) {
                        return Err(format!("Choose a unique symbol for {symbol}"));
                    }
                    let parameter = Parameter {
                        id: fresh(&doc, Some(session), "p"),
                        symbol: symbol.clone(),
                        label: symbol.clone(),
                        expr: doc.parse_expression(text).map_err(explain)?,
                    };
                    next = parameter.id.clone();
                    doc.parameters.push(parameter.clone());
                    edits.push(Edit::Add { parameter });
                }
                if edits.is_empty() {
                    return Err("Enter a symbol and expression".into());
                }
            } else if f.kind == "Add parameter" {
                let session = self.session.as_ref().unwrap();
                let doc = session.document();
                next = fresh(doc, Some(session), "p");
                edits.push(Edit::Add {
                    parameter: Parameter {
                        id: next.clone(),
                        symbol: f.symbol.clone(),
                        label: f.label.clone(),
                        expr: doc.parse_expression(&f.text).map_err(explain)?,
                    },
                });
            } else {
                let mut doc = if blank {
                    Document {
                        history: vec![],
                        parameters: vec![],
                        root: Link {
                            id: "f1".into(),
                            role: Role::Solid,
                        },
                    }
                } else {
                    self.session.as_ref().unwrap().document().clone()
                };
                let mut ids = vec![];
                let session = if blank { None } else { self.session.as_ref() };
                let opts = &f.options;
                let old = doc
                    .history
                    .iter()
                    .find(|item| opts.existing && item.id == self.selected)
                    .cloned();
                let bindings = old
                    .as_ref()
                    .map(|item| item.op.properties())
                    .unwrap_or_default();
                // A detached dimension can temporarily put the candidate over
                // budget or contain an invalid expression. Only inspect the
                // committed graph for sharing; validate the full batch below.
                let original = old
                    .as_ref()
                    .map(|_| doc.compile())
                    .transpose()
                    .map_err(explain)?;
                for (i, (key, value)) in f.fields.iter().enumerate() {
                    if let Some(&(id, _)) = bindings.get(i)
                        && !opts.detached.contains(&i)
                    {
                        let p = doc.parameters.iter().find(|p| p.id == id).unwrap();
                        if value == &doc.display_expression(&p.expr).unwrap() {
                            ids.push(id.to_owned());
                            continue;
                        }
                        if let Expr::Ref { id } = doc.parse_expression(value).map_err(explain)? {
                            ids.push(id);
                            continue;
                        }
                        if consumers(original.as_ref().unwrap(), id).len() > 1
                            || bindings.iter().filter(|b| b.0 == id).count() > 1
                        {
                            return Err(format!(
                                "{key} uses shared {}. Select Local copy or edit the parameter in the list.",
                                p.symbol
                            ));
                        }
                        edits.push(Edit::Formula {
                            id: id.into(),
                            text: value.clone(),
                        });
                        ids.push(id.to_owned());
                        continue;
                    }
                    let expr = doc.parse_expression(value).map_err(explain)?;
                    if let Expr::Ref { id } = expr.clone()
                        && !opts.detached.contains(&i)
                    {
                        ids.push(id);
                        continue;
                    }
                    let symbol = (1..)
                        .map(|i| {
                            if i == 1 {
                                key.clone()
                            } else {
                                format!("{key}{i}")
                            }
                        })
                        .find(|name| !doc.parameters.iter().any(|p| p.symbol == *name))
                        .unwrap();
                    let id = fresh(&doc, session, "p");
                    ids.push(id.clone());
                    let parameter = Parameter {
                        id,
                        label: symbol.clone(),
                        symbol,
                        expr,
                    };
                    doc.parameters.push(parameter.clone());
                    edits.push(Edit::Add { parameter });
                }
                let mut links = opts
                    .ports
                    .iter()
                    .map(|id| link(&doc, id))
                    .collect::<Result<Vec<_>, _>>()?;
                let axis = opts.axis.unwrap_or(Axis::Z);
                if !opts.cutter.is_empty() {
                    let (n, primitive) = if opts.cutter == "Surface hole" {
                        if !f.hole.accepted {
                            return Err("Confirm the new reader requirement first".into());
                        }
                        (
                            f.hole.fields().len(),
                            Operation::SurfaceHole(f.hole.bind(&ids)),
                        )
                    } else {
                        (
                            Form::new(&opts.cutter).fields.len(),
                            operation(&opts.cutter, &ids, &[], axis)?,
                        )
                    };
                    let tool = insert(&mut doc, session, &mut edits, &opts.cutter, primitive);
                    let placed = operation("Translate", &ids[n..], &[tool], axis)?;
                    let mut cutter = insert(&mut doc, session, &mut edits, "Placement", placed);
                    if opts.pattern {
                        let op = operation("Rectangular pattern", &ids[n + 3..], &[cutter], axis)?;
                        cutter = insert(&mut doc, session, &mut edits, "Pattern", op);
                    }
                    links.push(cutter);
                }
                let op = if f.kind == "Surface hole" {
                    Operation::SurfaceHole(f.hole.bind(&ids))
                } else {
                    operation(&f.kind, &ids, &links, axis)?
                };
                if let Some(old) = old {
                    let id = old.id;
                    for (i, (before, after)) in old.op.links().iter().zip(&links).enumerate() {
                        if *before != after {
                            edits.push(Edit::Rewire {
                                id: id.clone(),
                                port: port(&f.kind, i).0,
                                source: after.clone(),
                            });
                        }
                    }
                    if old.op != op {
                        edits.push(Edit::Properties { id: id.clone(), op });
                    }
                    if old.label != f.label {
                        edits.push(Edit::Rename {
                            id,
                            label: f.label.clone(),
                        });
                    }
                } else {
                    let source = insert(&mut doc, session, &mut edits, &f.label, op);
                    next = source.id.clone();
                    if blank {
                        doc.root = source;
                        first = Some(doc);
                    } else if opts.output {
                        edits.push(Edit::Root { source });
                    }
                }
            }
        }
        let cmd = Command {
            expected_revision: self.revision,
            action: action.unwrap_or(Action::Batch { edits }),
        };
        Ok((next, cmd, first))
    }

    fn apply(&mut self, desk: Desk, blank: bool, action: Option<Action>) -> Result<(), String> {
        let (next, cmd, first) = self.prepare(blank, action)?;
        let request = if let Some(doc) = first {
            Request::First(doc, projects::new_id())
        } else {
            Request::Edit(
                self.session.as_ref().ok_or("Create a part first")?,
                cmd.clone(),
            )
        };
        let a = desk.part(&self.expected, request)?;
        self.receipt = if blank {
            String::new()
        } else {
            serde_json::to_string(&cmd).unwrap()
        };
        let doc = a.session.document();
        let changed = names(
            doc,
            doc.history
                .iter()
                .filter(|f| a.affected.contains(&f.id))
                .map(|f| f.id.clone()),
        );
        self.notice = if blank {
            format!("Created {}", names(doc, [doc.root.id.clone()]))
        } else if changed.is_empty() {
            "Changes applied".into()
        } else {
            format!("Updated: {changed}")
        };
        self.session = Some(a.session);
        self.expected = desk.authority();
        self.select(next);
        Ok(())
    }
}

fn fresh(doc: &Document, s: Option<&Session>, prefix: &str) -> String {
    (1..)
        .map(|i| format!("{prefix}{i}"))
        .find(|id| {
            !s.is_some_and(|s| s.reserved(id))
                && !doc.parameters.iter().any(|p| p.id == *id)
                && !doc.history.iter().any(|f| f.id == *id)
        })
        .unwrap()
}

#[derive(Clone, Copy, PartialEq)]
struct Ui {
    state: Signal<State>,
    desk: Desk,
    blank: Signal<bool>,
    draft: Signal<bool>,
    panel: Signal<&'static str>,
}

impl Ui {
    fn edit(self, edit: Edit) {
        self.submit(Some(Action::Batch { edits: vec![edit] }));
    }
    fn start(self, kind: &str) {
        let form = {
            let s = self.state.peek();
            Form::start(
                kind,
                s.session
                    .as_ref()
                    .filter(|_| !*self.blank.peek())
                    .map(Session::document),
                &s.selected,
            )
        };
        let target = match form.fields.first() {
            Some((key, _)) => format!("dim-{key}"),
            None if kind == "Parameter table" => "symbol-0".into(),
            None => "part-label".into(),
        };
        // The operation button disappears or becomes disabled on the next
        // render. Keep keyboard events in Studio until its new field mounts.
        if let Some(heading) = element("properties") {
            let _ = heading.focus();
        }
        self.change(|f| *f = form);
        focus(target);
    }
    fn change(mut self, edit: impl FnOnce(&mut Form)) {
        self.panel.set("Inspector");
        if !*self.draft.peek() {
            self.state.write().expected = self.desk.authority();
            self.desk.editor.import_id += 1;
            self.desk.editor.engine.set_draft(true);
            self.draft.set(true);
        }
        let mut s = self.state.write();
        s.error.clear();
        edit(&mut s.form);
    }
    fn submit(mut self, action: Option<Action>) {
        let mut s = self.state.write();
        if !*self.draft.peek() {
            s.expected = self.desk.authority();
        }
        let blank = *self.blank.peek();
        match s.apply(self.desk, blank, action) {
            Ok(()) => {
                self.draft.set(false);
                self.blank.set(false);
                self.panel.set("Inspector");
                focus("properties".into());
            }
            Err(error) => {
                s.error = error;
                if s.form.kind == "Parameter" && s.error.starts_with("param.units") {
                    focus("part-text".into());
                }
                if let Some(input) = web_sys::window()
                    .unwrap()
                    .document()
                    .unwrap()
                    .query_selector(".modeling .output input[aria-invalid=true]")
                    .ok()
                    .flatten()
                    .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
                {
                    let _ = input.focus();
                }
            }
        }
    }
    fn cancel(mut self) {
        let mut s = self.state.write();
        let id = s.selected.clone();
        s.select(id);
        if *self.blank.peek() && !*self.draft.peek() {
            self.blank.set(false);
            if self.desk.editor.engine.status() == "CAD idle" {
                self.desk.editor.engine.open((self.desk.editor.design)());
            }
        }
        self.draft.set(false);
        self.desk.editor.engine.set_draft(*self.blank.peek());
        if *self.blank.peek() {
            self.panel.set("History");
            focus("find-operation".into());
        } else {
            self.panel.set("Inspector");
            focus("properties".into());
        }
    }
}

#[component]
pub fn Workspace(
    desk: Desk,
    blank: Signal<bool>,
    draft: Signal<bool>,
    debug: bool,
    children: Element,
) -> Element {
    let mut state = use_signal(|| {
        let session = Document::open(&desk.editor.design.peek())
            .ok()
            .and_then(|d| Session::new(d).ok());
        let mut s = State {
            session,
            selected: String::new(),
            expected: desk.authority(),
            revision: 0,
            form: Form::default(),
            notice: String::new(),
            error: String::new(),
            receipt: String::new(),
            reset: 0,
        };
        s.select(String::new());
        s
    });
    let mut panel = use_signal(|| "History");
    let mut more = use_signal(|| false);
    let ui = Ui {
        state,
        desk,
        blank,
        draft,
        panel,
    };
    let s = state.read();
    let doc = s
        .session
        .as_ref()
        .filter(|_| !blank())
        .map(Session::document);
    let (undo, redo) = s
        .session
        .as_ref()
        .map(Session::history_lengths)
        .unwrap_or_default();
    let f = &s.form;
    let plan = doc.map(|d| d.compile().unwrap());
    let uses = |key: &str| consumers(plan.as_ref().unwrap(), key);
    let selected = doc.and_then(|d| d.history.iter().find(|f| f.id == s.selected));
    let bindings = selected
        .filter(|_| f.options.existing)
        .map(|feature| feature.op.properties())
        .unwrap_or_default();
    let diagnostics = desk.editor.engine.failure() == Some(cad_runtime::FailureKind::Modeling);
    let id = s.selected.clone();
    let bound = f.options.existing || f.kind == "Parameter";
    let edits = if bound
        && draft()
        && !f.options.replace
        && let Some(doc) = doc
    {
        changes(doc, plan.as_ref().unwrap(), &id, f)
    } else {
        vec![]
    };
    let initial = blank().then(|| initial_values(&f.fields));
    let mut collapsed = use_signal(|| false);
    let mut preview = use_signal(|| false);
    let probe = cad_runtime::use_cad_engine();
    let mut isolate = use_signal(|| false);
    let mut show_dimensions = use_signal(|| false);
    let mut fine = use_signal(|| false);
    let mut composing = use_signal(|| false);
    let mut search = use_signal(String::new);
    let mut filter = use_signal(String::new);
    let mut related = use_signal(String::new);
    let crate::views::Settings {
        mut inspection,
        mut marker,
        mut dimensions,
        ..
    } = use_context();
    use_drop(move || {
        inspection.set(None);
        dimensions.set(Vec::new());
        marker.set(None);
    });
    let revision = s.revision;
    // The box kernel is centred in XY, with its bottom on Z=0.
    let box_size = selected.and_then(|feature| {
        if doc?.root.id != feature.id || feature.suppressed || f.kind != "Box" {
            return None;
        }
        let Operation::Box {
            width,
            depth,
            height,
        } = &feature.op
        else {
            return None;
        };
        let values = &plan.as_ref()?.values;
        Some([width, depth, height].map(|key| values[key].1))
    });
    let active_size = box_size.filter(|_| {
        show_dimensions()
            && !draft()
            && !isolate()
            && !fine()
            && !composing()
            && desk.editor.engine.can_export()
    });
    use_effect(use_reactive(&active_size, move |size| {
        let labels = size
            .map(|[w, d, h]| {
                let a = [-w / 2., -d / 2., 0.];
                let ends = [[w / 2., a[1], 0.], [a[0], d / 2., 0.], [a[0], a[1], h]];
                ["Width", "Depth", "Height"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, name)| dioxus_viewport::Dimension {
                        id: i as u32,
                        anchors: [a, ends[i]],
                        label: format!("{name} {} mm", [w, d, h][i]),
                        editable: true,
                    })
                    .collect()
            })
            .unwrap_or_default();
        dimensions.set(labels);
    }));
    use_effect(use_reactive(&revision, move |_| {
        marker.set(None);
        isolate.set(false);
    }));
    let trial = if composing() || blank() {
        None
    } else if draft() && preview() {
        s.prepare(false, None)
            .ok()
            .and_then(|(_, cmd, _)| {
                desk.preview_part(&s.expected, Request::Edit(s.session.as_ref()?, cmd))
                    .ok()
            })
            .map(|d| (d, String::from("Temporary draft")))
    } else if !draft() && isolate() {
        selected
            .filter(|f| f.op.role() == Role::Solid)
            .and_then(|f| {
                let mut d = doc?.clone();
                d.root = link(&d, &f.id).ok()?;
                Some((parameters::Design::new(&d), format!("Isolated {}", f.label)))
            })
    } else if fine() && !draft() && desk.editor.engine.can_export() {
        Some(((desk.editor.design)(), String::from("Fine mesh")))
    } else {
        None
    };
    let highlight = |key: &str| {
        let focus = related.read();
        plan.as_ref().is_some_and(|p| {
            p.dependencies
                .get(&*focus)
                .is_some_and(|deps| deps.contains(key))
                || p.dependencies
                    .get(key)
                    .is_some_and(|deps| deps.contains(&*focus))
        })
    };
    let active = if blank() && !draft() {
        "History"
    } else {
        panel()
    };
    let expanded = blank() || more() || !search.read().is_empty();
    rsx! {
        if blank() {
            article { class:"flex min-h-0 min-w-0 flex-col", aria_label:"Model preview",
                div {class:"new-solid grid flex-1 place-content-center justify-items-center gap-3 text-center p-6",
                    if draft() {
                        {shape_icon(&f.kind)}
                        h1{class:"text-2xl font-bold","{f.kind}"}
                        p{"Set dimensions in the Inspector, then choose Apply."}
                        p{"Include units for lengths, for example 20mm."}
                    } else {
                        svg { class:"stock-diagram", "aria-hidden":"true", view_box:"0 0 180 140", fill:"none",
                            stroke:"currentColor", stroke_width:"1.6", stroke_linejoin:"round",
                            path { d:"M24 89 90 55l66 34-66 35zM90 55V10", stroke_dasharray:"4 4", opacity:".55" }
                            path { d:"M36 42 90 14l54 28-54 28Z",fill:"#bad4ff" }
                            path { d:"M36 42v46l54 28V70z",fill:"#83a8e8" }
                            path { d:"M144 42v46l-54 28V70z",fill:"#6283cb" }
                            path { d:"M36 99v12m54 14v12m54-38v12M36 105l54 26 54-26M152 42h12m-12 46h12m-6-46v46",opacity:".8" }
                        }
                        h1{class:"text-2xl font-bold","New part"}
                        p{"Choose a starting shape. Its base sits at the XY origin and grows along +Z."}
                    }
                }
            }
        }
        nav{class:"part-nav",aria_label:"Part panels",
            button{id:"show-history",class:"btn btn-sm",aria_pressed:active=="History",disabled:draft(),
                onclick:move |_|panel.set("History"),if blank(){"Shapes"}else{"History"}}
            button{id:"show-inspector",class:"btn btn-sm",aria_pressed:active=="Inspector",disabled:blank()&&!draft(),
                onclick:move |_|panel.set("Inspector"),"Inspector"}
            if !blank(){
                button{id:"show-export",class:"btn btn-sm",aria_pressed:active=="Export",disabled:draft(),
                    onclick:move |_|panel.set("Export"),"Export"}
            }else if !draft(){
                button{class:"btn btn-sm",onclick:move |_|ui.cancel(),"Cancel"}
            }
        }
        aside{class:"inputs border-r border-base-300 p-4",aria_label:"History and parameters","data-active":active=="History",
            "data-command":if debug{s.receipt.as_str()}else{""},"data-revision":"{s.revision}","data-undo":"{undo}","data-redo":"{redo}",
            h2{class:"panel-title",if blank(){{crate::icon(crate::Icon::Edges)} "First solid"}else{{crate::icon(crate::Icon::History)} "Part history"}}
            if blank() && desk.editor.library.active(){
                p{"Apply adds a new document to this project."}
            }else if blank() && (s.session.is_some() || desk.tabs.peek().contains_key("solid-part")){
                p{role:"status","Apply replaces the solid part in this tab. Cancel to download it first."}
            }
            fieldset{class:"grid gap-1 my-3",disabled:draft(),aria_label:"Add operation",
                input{id:"find-operation",class:"input input-sm w-full",placeholder:"Find operation  /",aria_label:"Find operation",r#type:"search",value:"{search}",oninput:move |e|search.set(e.value().to_lowercase())}
                if !blank() && search.read().is_empty(){
                    div{class:"flex flex-wrap gap-1",
                        if !more(){
                            for kind in ["Subtract","Add parameter","Parameter table"]{
                                button{class:"btn btn-sm",onclick:move |_|ui.start(kind),"{kind}"}
                            }
                        }
                        button{id:"all-operations",class:"btn btn-sm btn-outline",aria_expanded:more(),onclick:move |_|more.toggle(),
                            if more(){"Fewer operations"}else{"All operations"}}
                    }
                }
                for (title,items) in [("Shapes",&PRIMITIVES[..]),("Transform & pattern",&OPERATIONS[..4]),("Booleans",&OPERATIONS[4..7]),("Dimensions",&OPERATIONS[7..])]{
                    if expanded && (!blank()||title=="Shapes") && items.iter().any(|k|k.to_lowercase().contains(search.read().as_str())){
                        div{class:if title=="Shapes"{"shape-list"}else{"flex flex-wrap gap-1"},
                            if !blank(){small{class:"w-full font-semibold","{title}"}}
                            for kind in items.iter().copied().filter(|k|k.to_lowercase().contains(search.read().as_str())){
                                button{class:"btn btn-sm",class:if blank() && draft() && f.kind==kind{"chosen-shape"},onclick:move |_|{search.set(String::new());more.set(false);ui.start(kind);},{shape_icon(kind)}"{kind}"}
                            }
                        }
                    }
                }
                if !PRIMITIVES.iter().chain(OPERATIONS.iter().filter(|_|!blank())).any(|k| k.to_lowercase().contains(search.read().as_str())){
                    p{role:"status","No matches. Clear the search to see available operations."}
                }
            }
            if let Some(doc)=doc{
                div{class:"flex gap-2 my-2",
                    button{id:"part-undo",class:"btn btn-sm",disabled:draft()||undo==0,onclick:move |_|ui.submit(Some(Action::Undo)),"Undo"}
                    button{id:"part-redo",class:"btn btn-sm",disabled:draft()||redo==0,onclick:move |_|ui.submit(Some(Action::Redo)),"Redo"}
                    button{class:"btn btn-sm",aria_expanded:"{!collapsed()}",onclick:move |_|collapsed.toggle(),if collapsed(){"Show tree"}else{"Hide tree"}}
                }
                fieldset{disabled:draft(),hidden:collapsed(),
                    input{class:"input input-xs w-full",r#type:"search",aria_label:"Filter history",placeholder:"Filter features, parameters or ID",value:"{filter}",oninput:move |e|filter.set(e.value().to_lowercase())}
                    details{open:true,
                    summary{class:"text-xs font-semibold cursor-pointer py-1","Features · {doc.history.len()}"}
                    for feature in doc.history.iter().filter(|f|format!("{} {} {}",f.id,f.label,kind(&f.op)).to_lowercase().contains(filter.read().as_str())){
                        {let id=feature.id.clone();let hover=id.clone();let focus_id=id.clone();rsx!{
                            button{key:"{id}",id:"row-{id}",title:"{id}",class:"part-row",class:if highlight(&id){"related"},aria_pressed:"{s.selected==id}",
                                onmouseenter:move |_|related.set(hover.clone()),onmouseleave:move |_|related.set(String::new()),onfocus:move |_|related.set(focus_id.clone()),onblur:move |_|related.set(String::new()),
                                onclick:move |_|{state.write().select(id.clone());panel.set("Inspector");focus("properties".into());},
                                "{feature.label}" if doc.root.id==feature.id{" · Output"}
                                if feature.suppressed{" · Suppressed"}
                                if !plan.as_ref().unwrap().active.contains(&feature.id){" · Inactive"}
                                small{class:"block",if kind(&feature.op)!=feature.label{{kind(&feature.op)}}
                                    if !feature.op.links().is_empty(){" ← "{names(doc,feature.op.links().iter().map(|l|l.id.clone()))}}
                                }
                            }
                        }}
                    }
                    }
                    h3{id:"dimensions",tabindex:"-1",class:"mt-2 font-semibold","Parameters"}
                    for (category,title) in ["Shared or used in formulas","Derived","Used once","Unused"].into_iter().enumerate(){
                        details{class:"parameter-group",open:true,
                        summary{class:"text-xs font-semibold cursor-pointer py-1","{title}"}
                        for p in doc.parameters.iter().filter(|p|{
                            if !format!("{} {} {}",p.id,p.label,p.symbol).to_lowercase().contains(filter.read().as_str()){return false;}
                            let u=uses(&p.id);
                            category==if u.is_empty(){3}else if u.len()>1||doc.parameters.iter().any(|p|u.contains(&p.id)){0}else if matches!(p.expr,Expr::Literal{..}){2}else{1}
                        }){
                        {let id=p.id.clone();let display=doc.display_expression(&p.expr).unwrap();let (unit,value)=plan.as_ref().unwrap().values[&id];rsx!{
                            button{key:"{id}",id:"row-{id}",title:"{id}",class:"part-row",class:if highlight(&id){"related"},aria_pressed:"{s.selected==id}",onclick:move |_|{state.write().select(id.clone());panel.set("Inspector");focus("properties".into());},
                                if p.label!=p.symbol{"{p.label} · "} "{p.symbol} = {display}"
                                small{class:"block",
                                    if !matches!(p.expr,Expr::Literal{..}){"{value} "{suffix(unit)}" · "}
                                    if uses(&id).is_empty(){"Unused"}else{"Used by "{names(doc,uses(&id))}}
                                }
                            }
                        }}
                        }}
                    }
                }
                details{class:"my-3 text-xs",
                    summary{class:"cursor-pointer","Tool frames · inspection only"}
                    button{class:"btn btn-xs",onclick:move |_|marker.set(None),"Clear axes"}
                    for (key,frame) in doc.frames().unwrap(){
                        {let label=key.clone();rsx!{
                        button{class:"block py-1 wrap-anywhere text-left cursor-pointer","data-tool-frame":key.contains(".tool/").then_some(key.clone()),
                            onclick:move |_|{
                                marker.set(Some(dioxus_viewport::Marker{origin:frame.origin_mm,axes:frame.axes(),label:label.clone()}));
                                let mut m=desk.editor.measurement;
                                if m.peek().active && desk.editor.engine.can_export(){m.write().push(frame.origin_mm,true);}
                            },
                            "{key} · {frame.origin_mm:?} mm"}
                        }}
                    }
                }
            }
        }
        aside{id:"part-output",class:"output border-l border-base-300 p-4",aria_label:"Inspector and export","data-panel":active,
            section{class:"inspector grid min-w-0 gap-2 wrap-anywhere",oncompositionstart:move |_|composing.set(true),oncompositionend:move |_|composing.set(false),onkeydown:move |e|{
                if e.key()==Key::Enter && !e.is_composing() && !composing() && draft() && web_sys::window().unwrap().document().unwrap().active_element().is_some_and(|e|e.tag_name()=="INPUT" && e.get_attribute("type").as_deref()!=Some("checkbox")){
                    e.prevent_default();ui.submit(None);
                }
            },
                div{class:"inspector-head flex items-center justify-between",
                    h2{id:"properties",tabindex:"-1",class:"panel-title",{crate::icon(crate::Icon::Inspector)} "Inspector"}
                    if !blank() && !draft(){
                        button{class:"jump-export btn btn-sm",onclick:move |_|focus("export-heading".into()),"Export"}
                    }
                }
                if blank() && !draft(){
                    p{class:"description","Choose a shape to set its dimensions here."}
                }
                if !blank() && !draft() && !s.notice.is_empty(){
                    p{role:"status",class:"text-xs","{s.notice} · Model revision {s.revision}"}
                }
                if diagnostics && !blank(){
                    div{role:"alert",class:"rounded-box bg-error text-error-content p-2",
                        for error in serde_json::from_str::<serde_json::Value>(&desk.editor.engine.diagnostics()).unwrap()["diagnostics"].as_array().cloned().unwrap_or_default(){
                            p{{diagnostic(doc,&error)}}
                        }
                        p{"Change the dimensions or operands, or use Undo. Export blocked."}
                    }
                }
                if f.kind=="Parameter table" {
                    p{class:"text-xs","New dimensions · one undo step. Expressions can use earlier rows."}
                    for (i,(symbol,text)) in f.table.iter().enumerate(){
                        div{class:"grid grid-cols-2 gap-1",key:"table-{i}",
                            input{id:"symbol-{i}",class:"input input-sm w-full",aria_label:"Symbol {i+1}",placeholder:"Symbol",value:"{symbol}",oninput:move |e|ui.change(|f|f.table[i].0=e.value())}
                            input{id:"expression-{i}",class:"input input-sm w-full",aria_label:"Expression {i+1}",placeholder:"Expression",value:"{text}",oninput:move |e|ui.change(|f|f.table[i].1=e.value())}
                        }
                    }
                    button{class:"btn btn-xs",disabled:f.table.len()>=64,onclick:move |_|ui.change(|f|f.table.push(Default::default())),"Add row"}
                }else if f.options.replace{
                    if let Some(d)=doc{
                        p{"Delete {f.label} and rewire every use: "{names(d,uses(&id))} if d.root.id==id{" and printable output"}}
                        label{"Replacement"
                            select{id:"replacement",class:"select select-sm w-full",onchange:move |e|ui.change(|f|f.text=e.value()),
                                option{value:"","Choose…"}
                                for (i,feature) in d.history.iter().enumerate().filter(|(_,item)|item.id!=id){
                                    option{value:"{feature.id}","{i+1}. {feature.label} · {feature.op.role():?}"}
                                }
                            }
                        }
                        small{"Patterns can only feed other patterns or cutter ports. Cycles are rejected."}
                    }
                }else if !blank()||draft(){
                    div{key:"{s.reset}",class:"part-fields grid gap-2 min-w-0",
                        strong{"{f.kind}"}
                        if !f.fields.is_empty(){small{"Use 20mm, 90deg or a formula. Counts take numbers."}}
                        if f.fields.is_empty(){
                            label{"Name" input{id:"part-label",class:"input input-sm w-full",value:"{f.label}",oninput:move |e|ui.change(|f|f.label=e.value())}}
                        }
                        if let Some(d)=doc && bound{
                            if d.root.id==id{small{"Printable output"}}
                            if !uses(&id).is_empty(){small{"Used by: "{names(d,uses(&id))}}}
                            if !plan.as_ref().unwrap().dependencies[&id].is_empty(){small{"Inputs: "{names(d,plan.as_ref().unwrap().dependencies[&id].iter().cloned())}}}
                        }
                        if f.kind=="Parameter"||f.kind=="Add parameter"{
                            if f.kind=="Parameter" && !uses(&id).is_empty(){small{"This updates every use. To change one field, choose Local copy on its feature."}}
                            label{"Symbol" input{id:"part-symbol",class:"input input-sm w-full",value:"{f.symbol}",oninput:move |e|ui.change(|f|f.symbol=e.value())}}
                            label{"Expression" input{id:"part-text",class:"input input-sm w-full",value:"{f.text}",aria_invalid:!s.error.is_empty(),oninput:move |e|ui.change(|f|f.text=e.value())}}
                            if let Some(d)=doc{
                                {match d.parse_expression(&f.text).and_then(|e|d.evaluate_expression(&e)){
                                    Ok((unit,value))=>{
                                        let expected = plan.as_ref().and_then(|p|p.values.get(&id)).map(|v|v.0);
                                        if f.kind=="Parameter" && s.error.starts_with("param.units") && let Some(expected)=expected {
                                            reading(expected,Ok((unit,value)),&f.text)
                                        }else{rsx!{p{"= {value} "{suffix(unit)}}}}
                                    },
                                    Err(e)=>rsx!{p{role:"alert",class:"bg-error text-error-content rounded-field p-2",{explain(e)}}}
                                }}
                            }
                        }
                        if f.kind=="Obround" || f.options.cutter=="Obround"{small{"Length includes both rounded ends along Y. Rotate for other directions."}}
                        if matches!(f.kind.as_str(),"Stepped"|"Tapered") || matches!(f.options.cutter.as_str(),"Stepped"|"Tapered"){
                            small{"Head is the larger diameter at +Z. Recess runs down from the top, including tool overrun."}
                        }
                        if f.kind=="Mirror"{small{"Axis is normal to the mirror plane. Offset is signed from the origin. The result is a separate solid."}}
                        if f.kind=="Rotate"||f.kind=="Mirror"{
                            label{"Axis" select{id:"axis",class:"select select-sm w-full",onchange:move |e|ui.change(|f|f.options.axis=Some(match e.value().as_str(){"X"=>Axis::X,"Y"=>Axis::Y,_=>Axis::Z})),
                                for axis in [Axis::X,Axis::Y,Axis::Z]{option{selected:f.options.axis.unwrap_or(Axis::Z)==axis,"{axis:?}"}}
                            }}
                        }
                        if let Some(d)=doc{
                            for (i,key) in f.options.ports.iter().enumerate(){
                                {let (_,title,collection)=port(&f.kind,i);rsx!{
                                    label{"{title}"
                                        select{id:"port-{i}",class:"select select-sm w-full",onchange:move |e|ui.change(|f|f.options.ports[i]=e.value()),
                                            option{value:"",selected:key.is_empty(),"Choose…"}
                                            for (j,feature) in d.history.iter().enumerate(){
                                                {let pattern=feature.op.role()==Role::Pattern&&!collection;let same=f.options.existing&&feature.id==id;rsx!{
                                                    option{value:"{feature.id}",selected:*key==feature.id,disabled:pattern||same,
                                                        "{j+1}. {feature.label}" if pattern{" · requires one solid"} if same{" · self reference"}
                                                    }
                                                }}
                                            }
                                        }
                                    }
                                }}
                            }
                            if f.kind=="Subtract"&&!f.options.existing{
                                label{"Cutter source"
                                    select{id:"cutter",class:"select select-sm w-full",onchange:move |e|ui.change(|f|{
                                        f.options.cutter=e.value();
                                        f.options.ports.truncate(1);
                                        if f.options.cutter.is_empty(){f.options.ports.push(String::new());}
                                        f.cutter_fields();
                                    }),
                                        option{value:"","Existing tools"}
                                        for kind in PRIMITIVES{option{value:"{kind}","New {kind} + placement"}}
                                        option{value:"Surface hole","Surface hole · plain, counterbore or countersink"}
                                    }
                                }
                                if f.options.cutter.is_empty(){
                                    button{class:"btn btn-sm",disabled:f.options.ports.len()>=33,onclick:move |_|ui.change(|f|f.options.ports.push(String::new())),"Add cutter"}
                                    if f.options.ports.len()>2{button{class:"btn btn-sm",onclick:move |_|ui.change(|f|{f.options.ports.pop();}),"Remove last cutter"}}
                                }else{
                                    label{input{id:"repeat",r#type:"checkbox",class:"checkbox checkbox-sm",checked:f.options.pattern,onchange:move |e|ui.change(|f|{
                                        f.options.pattern=e.checked();
                                        if f.options.pattern{f.fields.extend(Form::new("Rectangular pattern").fields);}else{f.fields.truncate(f.fields.len()-4);}
                                    })}" Pattern this tool"}
                                }
                            }
                            if f.options.cutter=="Surface hole"||f.kind=="Surface hole"{
                                {holes::controls(ui,f,d)}
                            }
                            if !bound && !matches!(f.kind.as_str(),"Rectangular pattern"|"Add parameter"){
                                label{input{id:"publish",r#type:"checkbox",class:"checkbox checkbox-sm",checked:f.options.output,onchange:move |e|ui.change(|f|f.options.output=e.checked())}" Make printable output"}
                            }
                        }
                        div{class:"dimensions-grid",
                        for (i,(key,text)) in f.fields.iter().enumerate(){
                            {let unit=dimension_unit(key);
                            let value=if let Some(d)=doc{
                                d.parse_expression(text).and_then(|e|d.evaluate_expression(&e)).map_err(explain)
                            }else{initial.as_ref().unwrap()[i].clone()};
                            let invalid=!matches!(&value,Ok((u,_)) if *u==unit);
                            rsx!{
                                div{class:"grid min-w-0 gap-1",
                                    label{"{key}" input{id:"dim-{key}",class:"input input-sm w-full",list:"choices-{unit:?}",value:"{text}",aria_invalid:invalid,aria_describedby:"reading-{key}",oninput:move |e|ui.change(|f|f.fields[i].1=e.value())}}
                                    div{id:"reading-{key}",{reading(unit,value,text)}}
                                    if let Some(d)=doc{
                                        if let Some(&(pid,_))=bindings.get(i){
                                            small{"Uses "{d.parameters.iter().find(|p|p.id==pid).unwrap().symbol.clone()}" → "{names(d,uses(pid))}}
                                            label{class:"text-xs",input{r#type:"checkbox",id:"detach-{key}",class:"checkbox checkbox-xs",checked:f.options.detached.contains(&i),onchange:move |e|ui.change(|f|{
                                                if e.checked(){f.options.detached.insert(i);}else{f.options.detached.remove(&i);}
                                            })}" Local copy"}
                                        }
                                    }
                                }
                            }}
                        }
                        }
                        if let Some(d)=doc{
                            for unit in [Unit::Mm,Unit::Deg,Unit::Scalar]{
                                datalist{id:"choices-{unit:?}",
                                    for p in d.parameters.iter().filter(|p|plan.as_ref().unwrap().values[&p.id].0==unit){option{value:"{p.symbol}","{p.label}"}}
                                }
                            }
                        }
                        if !f.fields.is_empty(){
                            label{"Name" input{id:"part-label",class:"input input-sm w-full",value:"{f.label}",oninput:move |e|ui.change(|f|f.label=e.value())}}
                        }
                        if let Some(d)=doc && bound && !draft(){
                            div{class:"flex flex-wrap gap-1",
                                for key in plan.as_ref().unwrap().dependencies[&id].iter().cloned().chain(uses(&id)){
                                    {let label=names(d,[key.clone()]);rsx!{
                                        button{class:"btn btn-xs",title:"{key}",onclick:move |_|{filter.set(String::new());collapsed.set(false);state.write().select(key.clone());focus("properties".into());},"↗ {label}"}
                                    }}
                                }
                            }
                        }
                    }
                }
                if !draft() && !blank(){
                    div{class:"flex flex-wrap gap-2",
                        if let Some(feature)=selected{
                            {let index=doc.unwrap().history.iter().position(|f|f.id==id).unwrap();rsx!{
                                for (label,to) in [("Move up",index.saturating_sub(1)),("Move down",index+1)]{
                                    {let id=feature.id.clone();rsx!{
                                        button{class:"btn btn-sm",disabled:index==to||to>=doc.unwrap().history.len(),onclick:move |_|ui.edit(Edit::Reorder{id:id.clone(),index:to}),"{label}"}
                                    }}
                                }
                            }}
                            if feature.op.role()==Role::Solid&&feature.id!=doc.unwrap().root.id{
                                {let source=link(doc.unwrap(),&id).unwrap();rsx!{button{class:"btn btn-sm",onclick:move |_|ui.edit(Edit::Root{source:source.clone()}),"Set output"}}}
                            }
                            if matches!(feature.op,Operation::Difference{..}){
                                {let id=id.clone();let suppressed=!feature.suppressed;rsx!{button{class:"btn btn-sm",onclick:move |_|ui.edit(Edit::Suppress{id:id.clone(),suppressed}),if suppressed{"Suppress"}else{"Restore"}}}}
                            }
                            if !uses(&id).is_empty()||doc.unwrap().root.id==id{
                                button{class:"btn btn-sm",onclick:move |_|{
                                    ui.change(|f|f.options.replace=true);focus("replacement".into());
                                },"Rewire and delete…"}
                            }
                        }
                        button{class:"btn btn-sm btn-outline",onclick:move |_|ui.edit(Edit::Delete{id:id.clone()}),"Delete"}
                    }
                }
                if s.error.starts_with("param.units"){
                    div{role:"alert",class:"bg-error text-error-content rounded-field p-2",
                        "Check the units on the highlighted dimension."
                        details{summary{class:"cursor-pointer","Details"}"{s.error}"}
                    }
                }else if !s.error.is_empty(){p{role:"alert",class:"bg-error text-error-content rounded-field p-2","{s.error}"}}
                if draft()||blank(){
                    div{class:"sticky bottom-0 flex flex-wrap items-center gap-2 bg-base-100 py-1 z-1",
                        if draft(){button{id:"part-apply",class:"btn btn-primary btn-sm",onclick:move |_|ui.submit(None),"Apply"}}
                        button{id:"part-cancel",class:"btn btn-sm",onclick:move |_|ui.cancel(),"Cancel"}
                        if !edits.is_empty(){
                            div{class:"draft-impact text-xs",aria_live:"polite",
                                for line in edits { p{"{line}"} }
                            }
                        }
                    }
                }
                if !(desk.editor.message)().is_empty(){p{role:"alert","{desk.editor.message}"}}
                if !blank(){
                    div{class:"inspection-tools grid gap-2",
                        if desk.editor.library.active(){
                            button{class:"btn btn-sm",id:"assembly-snapshot",disabled:draft()||!desk.editor.engine.can_export(),onclick:move |_|{
                                if let Ok(assembly)=generators::assembly::v2::Document::snapshot((desk.editor.design)()){
                                    desk.add(parameters::Design::new(&assembly));
                                }
                            },"New assembly from snapshot"}
                        }
                        crate::assembly::Measure{editor:desk.editor,ready:desk.editor.engine.can_export()&&!draft()&&!isolate()&&!fine()}
                        details{class:"inspection-display",
                            summary{class:"cursor-pointer font-semibold py-1","Preview options"}
                            label{class:"text-xs",input{id:"preview-draft",r#type:"checkbox",checked:preview(),onchange:move |e|preview.set(e.checked())}" Preview valid drafts · Apply to keep"}
                            if !draft() && selected.is_some_and(|f|f.op.role()==Role::Solid){
                                label{class:"text-xs",input{id:"isolate",r#type:"checkbox",checked:isolate(),onchange:move |e|isolate.set(e.checked())}" Isolate selection · downloads use output"}
                            }
                            label{class:"text-xs",input{id:"fine",r#type:"checkbox",checked:fine(),onchange:move |e|fine.set(e.checked())}" Fine display mesh · 0.025 mm / 0.12 rad"}
                            if box_size.is_some(){
                                label{input{r#type:"checkbox",checked:show_dimensions(),onchange:move |e|show_dimensions.set(e.checked())}" Show applied box dimensions · select a label to edit"}
                            }
                        }
                        if let Some((design,label))=trial{
                            Trial{probe,design,label,fine:fine()}
                        }
                    }
                }
            }
            {children}
        }
    }
}

// Its own scheduler, worker and Job. The only output is a display mesh.
#[component]
fn Trial(
    probe: cad_runtime::CadEngine,
    design: parameters::Design,
    label: String,
    fine: bool,
) -> Element {
    let crate::views::Settings { mut inspection, .. } = use_context();
    use_drop(move || {
        probe.clear_display();
        inspection.set(None);
    });
    use_effect(use_reactive((&design, &fine), move |(design, fine)| {
        inspection.set(None);
        probe.display(design, fine);
    }));
    use_effect(use_reactive(
        (&label, &design, &fine),
        move |(label, design, fine)| {
            if probe.showing(&design, fine)
                && let Some(scene) = probe.preview()
            {
                inspection.set(Some((dioxus_viewport::Geometry(scene), label)));
            }
        },
    ));
    rsx! {small{role:"status","{label}: {probe.status()}"}}
}

fn suffix(unit: Unit) -> &'static str {
    match unit {
        Unit::Mm => "mm",
        Unit::Deg => "deg",
        Unit::Scalar => "scalar",
    }
}
fn reading(unit: Unit, value: Result<(Unit, f64), String>, text: &str) -> Element {
    match value {
        Ok((u, _))
            if unit == u
                && text
                    .trim()
                    .trim_end_matches(suffix(u))
                    .parse::<f64>()
                    .is_ok() =>
        {
            rsx! {}
        }
        Ok((u, value)) if unit == u => rsx! {small{"= {value} "{suffix(u)}}},
        Ok(_) if unit == Unit::Scalar => {
            rsx! {small{role:"alert","Enter a count without units, e.g. 2."}}
        }
        Ok(_) => {
            let example = if text.trim().parse::<f64>().is_ok() {
                text.trim()
            } else if unit == Unit::Mm {
                "20"
            } else {
                "90"
            };
            let quantity = if unit == Unit::Mm {
                "a length"
            } else {
                "an angle"
            };
            rsx! {small{role:"alert","Enter {example}"{suffix(unit)}" for {quantity}."}}
        }
        Err(error) => rsx! {small{role:"alert","{error}"}},
    }
}
