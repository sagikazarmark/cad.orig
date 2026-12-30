//! All editor-only state lives for one keyed mount. No history in the Design.
use cad_documents::editing::{Authority, Request};
use cad_solid::{Action, editing::*, *};
use cad_workspace::focus::{element, focus, focus_then, reveal};
use cad_workspace::projects::{self, Desk};
use dioxus::prelude::*;
use wasm_bindgen::JsCast;
mod check;
mod drawing;
mod finish;
mod history;
mod holes;
mod operations;
mod picking;
mod profiles;
mod selection;
use operations::*;

fn focus_properties() {
    focus_then("properties".into(), |_| {
        if let Some(panel) = element("part-output") {
            panel.set_scroll_top(0);
        }
    });
}

fn navigate_tree(event: KeyboardEvent) {
    let key = event.key();
    if !matches!(key, Key::ArrowDown | Key::ArrowUp | Key::Home | Key::End)
        || !event.modifiers().is_empty()
    {
        return;
    }
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(active) = doc
        .active_element()
        .filter(|e| e.matches(".part-row").unwrap_or(false))
    else {
        return;
    };
    let Ok(rows) =
        doc.query_selector_all(".feature-tree .part-row:not(details:not([open]) .part-row)")
    else {
        return;
    };
    let Some(index) = (0..rows.length()).find(|&n| {
        rows.get(n)
            .is_some_and(|node| node.is_same_node(Some(&active)))
    }) else {
        return;
    };
    let next = match key {
        Key::ArrowUp => index.saturating_sub(1),
        Key::ArrowDown => (index + 1).min(rows.length() - 1),
        Key::Home => 0,
        _ => rows.length() - 1,
    };
    if let Some(row) = rows
        .get(next)
        .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
    {
        event.prevent_default();
        let _ = row.focus();
    }
}

fn staged_sketch(sketch: &Sketch) -> Element {
    let point = |id: &str| sketch.points.iter().find(|p| p.id == id);
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in &sketch.points {
        let r = sketch
            .circles
            .iter()
            .filter(|c| c.center == p.id)
            .map(|c| c.radius)
            .fold(0., f64::max);
        bounds = [
            bounds[0].min(p.u - r),
            bounds[1].min(-p.v - r),
            bounds[2].max(p.u + r),
            bounds[3].max(-p.v + r),
        ];
    }
    if sketch.points.is_empty() {
        return rsx! {};
    }
    let [x, y, right, bottom] = bounds;
    let margin = (right - x).max(bottom - y).max(1.) / 10.;
    let frame = format!(
        "{} {} {} {}",
        x - margin,
        y - margin,
        right - x + 2. * margin,
        bottom - y + 2. * margin
    );
    rsx! {
        svg{class:"stock-diagram","aria-label":"Staged sketch",view_box:frame,fill:"none",stroke:"currentColor",stroke_width:margin*0.12,
            g{transform:"scale(1 -1)",
                for line in &sketch.lines{
                    if let (Some(a),Some(b))=(point(&line.start),point(&line.end)){
                        line{x1:a.u,y1:a.v,x2:b.u,y2:b.v,opacity:if line.construction{"0.45"}else{"1"}}
                    }
                }
                for c in &sketch.circles{
                    if let Some(center)=point(&c.center){
                        circle{cx:center.u,cy:center.v,r:c.radius,opacity:if c.construction{"0.45"}else{"1"}}
                    }
                }
            }
        }
    }
}

const PRIMITIVES: [&str; 6] = [
    "Box",
    "Rounded box",
    "Cylinder",
    "Obround",
    "Stepped",
    "Tapered",
];

fn matches_command(label: &str, query: &str) -> bool {
    let words = label.to_lowercase();
    query.split_whitespace().all(|word| words.contains(word))
}

fn stock_preview(kind: &str, values: &[Result<(Unit, f64), String>]) -> Element {
    let length = |i: usize| {
        values
            .get(i)?
            .as_ref()
            .ok()
            .and_then(|&(unit, n)| (unit == Unit::Mm && n.is_finite() && n > 0.).then_some(n))
    };
    let cylinder = kind == "Cylinder";
    if kind != "Box" && !cylinder {
        return shape_icon(kind);
    }
    let (Some(w), Some(d), Some(h)) = (length(0), length(1), length(if cylinder { 1 } else { 2 }))
    else {
        return rsx! {p{role:"status","Enter positive lengths to see the stock."}};
    };
    let d = if cylinder { w } else { d };
    stock_diagram(kind, [w, d, h], None)
}

fn stock_diagram(kind: &str, [w, d, h]: [f64; 3], negative: Option<bool>) -> Element {
    let cylinder = kind == "Cylinder";
    let scale = (250. / (w + d)).min(135. / (h + (w + d) * 0.45));
    let [w, d, h] = [w, d, h].map(|n| n * scale);
    let (x, y) = (140. - (w + d) / 2., 80. - (h + (w + d) * 0.45) / 2.);
    rsx! {
        svg {class:"stock-diagram proposed-stock",view_box:"0 0 280 160",role:"img","aria-label":"Proposed {kind} proportions",
            stroke:"currentColor",stroke_width:"1.2",stroke_linejoin:"round",
            if cylinder {
                {let r=w/2.;let ry=r*0.45;let left=140.-r;let top=(160.-h)/2.;
                rsx!{
                    path{d:"M{left} {top}v{h}a{r} {ry} 0 0 0 {w} 0v-{h}Z",fill:"#6283cb"}
                    ellipse{cx:140,cy:top,rx:r,ry,fill:"#bad4ff"}
                    if let Some(neg)=negative {
                        ellipse{cx:140,cy:if neg{top}else{top+h},rx:r,ry,stroke:"var(--color-primary)",stroke_dasharray:"5 3",stroke_width:"2",fill:"none"}
                    }
                }}
            } else {
                {let a=w*0.45;let b=d*0.45;let left=y+b;let right=x+w+d;let back=x+d;
                rsx!{
                    path{d:"M{back} {y}l{w} {a} -{d} {b} -{w} -{a}Z",fill:"#bad4ff"}
                    path{d:"M{x} {left}l{w} {a}v{h}l-{w} -{a}Z",fill:"#83a8e8"}
                    path{d:"M{right} {y+a}l-{d} {b}v{h}l{d} -{b}Z",fill:"#6283cb"}
                    if let Some(neg)=negative {
                        path{d:"M{back} {y}l{w} {a} -{d} {b} -{w} -{a}Z",transform:if neg{"".to_owned()}else{format!("translate(0 {h})")},stroke:"var(--color-primary)",stroke_dasharray:"5 3",stroke_width:"2",fill:"none"}
                    }
                }}
            }
            if let Some(neg)=negative{
                path{d:"M10 105V55m-6 7 6-7 6 7",transform:if neg{"translate(0 160) scale(1 -1)"}else{""},stroke_width:"2",fill:"none"}
            }
        }
    }
}

fn shape_icon(kind: &str) -> Element {
    let path = match kind {
        "Extrude" => "M3 14l9-4 9 4-9 4z M3 14v4l9 4 9-4v-4 M12 18v4 M12 10V2 M8 6l4-4 4 4",
        "Revolve" => "M12 2v20 M15 4h3v7h3v3h-6z M9 10C-2 12 1 19 12 19c5 0 9-1 10-3 M6 7l3 3-3 3",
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

fn field_label(key: &str) -> String {
    let mut label = key.replace('_', " ");
    label[..1].make_ascii_uppercase();
    for axis in ["x", "y", "z"] {
        if label.ends_with(&format!(" {axis}")) {
            label.pop();
            label.push_str(&axis.to_uppercase());
        }
    }
    label
}

fn dimension_unit(key: &str) -> Unit {
    match key {
        "count_x" | "count_y" => Unit::Scalar,
        "angle" => Unit::Deg,
        _ => Unit::Mm,
    }
}

// Only a single literal inherits the field unit. A scalar in a formula
// (e.g. height / 2) keeps its normal dimensional meaning.
fn dimension_text(key: &str, text: &str) -> String {
    if dimension_unit(key) == Unit::Mm && text.trim().parse::<f64>().is_ok_and(f64::is_finite) {
        format!("{}mm", text.trim())
    } else {
        text.to_owned()
    }
}

fn dimension_help(form: &Form) -> String {
    let mut examples = vec![];
    for (unit, example) in [
        (Unit::Mm, "lengths in mm (20 or 20mm)"),
        (Unit::Deg, "angles as 90deg"),
        (Unit::Scalar, "counts as numbers"),
    ] {
        if form
            .fields
            .iter()
            .any(|(key, _)| dimension_unit(key) == unit)
        {
            examples.push(example);
        }
    }
    format!("Enter {} or use a formula.", examples.join(", "))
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
        if profiles::operation(&form.kind) {
            profiles::changes(&old, form, &mut result);
        }
        let feature = doc.history.iter().find(|f| f.id == id).unwrap();
        let bindings = form.bindings(&feature.op);
        if form.kind == "Surface hole"
            && (form.hole.profile != old.hole.profile
                || form
                    .fields
                    .iter()
                    .map(|f| &f.0)
                    .ne(old.fields.iter().map(|f| &f.0)))
        {
            result.push(
                "Change drill type. Existing construction parameters remain available.".into(),
            );
        }
        let mut summarized = std::collections::BTreeSet::new();
        for (i, (key, after)) in form.fields.iter().enumerate() {
            let Some((_, before)) = old.fields.iter().find(|(k, _)| k == key) else {
                result.push(format!("Add {key}: {after}"));
                continue;
            };
            if before != after || form.options.detached.contains(&i) {
                let local = form.options.detached.contains(&i);
                if local && let Some((pid, _)) = bindings.get(i).copied().flatten() {
                    let symbol = names(doc, [pid.to_owned()]);
                    result.push(format!(
                        "{} {key} will use its own formula ({after}) instead of sharing {symbol}.",
                        old.label
                    ));
                } else if form.shared.contains(&i)
                    && let Some((pid, _)) = bindings.get(i).copied().flatten()
                {
                    if summarized.insert(pid) {
                        let fields = form
                            .fields
                            .iter()
                            .enumerate()
                            .filter(|(j, _)| {
                                form.shared.contains(j)
                                    && bindings
                                        .get(*j)
                                        .copied()
                                        .flatten()
                                        .is_some_and(|b| b.0 == pid)
                            })
                            .map(|(_, (k, _))| k.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        result.push(format!(
                            "{fields}: {before} → {}",
                            dimension_text(key, after)
                        ));
                    }
                } else {
                    result.push(format!("{key}: {before} → {after}"));
                }
                if !local
                    && let Some((pid, _)) = bindings.get(i).copied().flatten()
                    && !matches!(doc.parse_expression(after), Ok(Expr::Ref { .. }))
                {
                    affected.insert(pid.to_owned());
                }
            }
        }
    }
    if !result.is_empty() {
        plan.include_consumers(&mut affected);
        let features = doc
            .history
            .iter()
            .filter(|f| affected.contains(&f.id))
            .map(|f| f.label.as_str())
            .collect::<Vec<_>>();
        match features.as_slice() {
            [] => (),
            [only] => result.push(format!("Affects: {only}")),
            _ => result.push(format!(
                "Affects {} features: {}",
                features.len(),
                features.join(", ")
            )),
        }
    }
    result
}

#[derive(Default, Clone)]
struct Form {
    grouped: bool,
    shared: std::collections::BTreeSet<usize>,
    invalid_cell: Option<String>,
    kind: String,
    label: String,
    symbol: String,
    text: String,
    fields: Vec<(String, String)>,
    options: Options,
    table: Vec<(String, String)>,
    hole: holes::Settings,
    profile: profiles::Settings,
    finish: Option<Operation>,
    input: Option<finish::Input>,
}

impl Form {
    // A blind depth inserts a row before the head. Never apply its value
    // to the old mouth parameter, which may drive other features.
    fn bindings<'a>(&self, op: &'a Operation) -> Vec<Option<(&'a str, Unit)>> {
        if let Operation::SurfaceHole(h) = op {
            let old = h.fields();
            self.fields
                .iter()
                .map(|(key, _)| {
                    old.iter()
                        .find(|(k, _, _)| *k == key)
                        .map(|&(_, id, u)| (id, u))
                })
                .collect()
        } else {
            op.properties().into_iter().map(Some).collect()
        }
    }
    fn new(kind: &str) -> Self {
        let fields: &[(&str, &str)] = match kind {
            "Fillet" => &[("radius", "3mm")],
            "Chamfer" => &[("setback", "2mm")],
            "Extrude" => &[("depth", "6mm")],
            "Revolve" => &[("angle", "360deg")],
            "Additive" | "Pocket" => &[("depth", "3mm")],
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
                output: matches!(
                    kind,
                    "Union"
                        | "Subtract"
                        | "Intersection"
                        | "Additive"
                        | "Pocket"
                        | "Rotate"
                        | "Mirror"
                        | "Translate"
                ),
                ..Default::default()
            },
            fields: fields
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            profile: profiles::Settings::new(kind),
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
        if f.op.role() == Role::Sketch {
            return Self::default();
        }
        let mut form = Self::new(kind(&f.op));
        profiles::load(&mut form, &f.op);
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
        if f.op.finish_binding().is_some() {
            form.finish = Some(f.op.clone());
        } else if f.op.role() != Role::Selection {
            form.options.ports = f.op.links().iter().map(|l| l.id.clone()).collect();
        }
        for ((_, text), (key, _)) in form.fields.iter_mut().zip(f.op.properties()) {
            let p = doc.parameters.iter().find(|p| p.id == key).unwrap();
            *text = doc.display_expression(&p.expr).unwrap();
        }
        form
    }

    fn start(kind: &str, doc: Option<&Document>, selected: &str, staged: Option<&Feature>) -> Self {
        let mut form = Self::new(kind);
        if profiles::operation(kind) {
            form.options.ports = profiles::start(kind, doc, selected, staged);
        } else if let Some(doc) = doc {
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
    // A blank part has no solid root. Publish its sketch together with
    // the first solid, through the same checked First transaction.
    staged: Option<Feature>,
    first_dimensions: FirstDimensions,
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
    fn select(&mut self, id: String) {
        self.select_mode(id, true);
    }

    fn select_mode(&mut self, mut id: String, grouped: bool) {
        self.error.clear();
        self.reset += 1;
        if let Some(s) = &self.session {
            let doc = s.document();
            if !doc.history.iter().any(|f| f.id == id) && !doc.parameters.iter().any(|p| p.id == id)
            {
                id = doc.root.id.clone();
            }
            let group = grouped
                && doc.compile().ok().is_some_and(|p| {
                    if let Some(g) = holes::groups(doc, &p)
                        .iter()
                        .find(|g| g.members.iter().any(|m| m.id == id))
                    {
                        if g.members.last().is_some_and(|cut| cut.id == id) {
                            id = g.members[0].id.clone();
                        }
                        return true;
                    }
                    false
                });
            self.form = Form::selected(doc, &id);
            self.form.grouped = group;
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
            } else if f.kind == "Selection" {
                edits.push(Edit::Rename {
                    id: self.selected.clone(),
                    label: f.label.clone(),
                });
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
                let session = self
                    .session
                    .as_ref()
                    .filter(|_| !blank)
                    .ok_or("Stage dimensions before creating a solid.")?;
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
                        history: self.staged.clone().into_iter().collect(),
                        parameters: self.first_dimensions.parameters().to_vec(),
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
                    .map(|item| f.bindings(&item.op))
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
                    let value = &dimension_text(key, value);
                    if let Some((id, _)) = bindings.get(i).copied().flatten()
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
                        if !f.shared.contains(&i)
                            && (consumers(original.as_ref().unwrap(), id).len() > 1
                                || bindings.iter().flatten().filter(|b| b.0 == id).count() > 1)
                        {
                            return Err(format!(
                                "{key} uses shared {}. Choose which features to change below the dimension.",
                                p.symbol
                            ));
                        }
                        if edits.iter().any(|e|matches!(e,Edit::Formula{id:other,text} if other==id && text!=value)){
                            return Err(format!("Conflicting values for {}. Make one dimension local.",p.symbol));
                        }
                        if edits
                            .iter()
                            .any(|e| matches!(e,Edit::Formula{id:other,..} if other==id))
                        {
                            ids.push(id.to_owned());
                            continue;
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
                    let symbol = dimension_symbol(&doc, key);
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
                let mut links = if profiles::operation(&f.kind) {
                    profiles::links(f, &doc.history)?
                } else {
                    opts.ports
                        .iter()
                        .map(|id| link(&doc, id))
                        .collect::<Result<Vec<_>, _>>()?
                };
                let axis = opts.axis.unwrap_or(Axis::Z);
                if !opts.cutter.is_empty() {
                    let (n, primitive) = if opts.cutter == "Surface hole" {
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
                let op = if let Some(op) = &f.finish {
                    finish::bind(op, &ids)?
                } else if profiles::operation(&f.kind) {
                    profiles::bind(f, &ids, &links)?
                } else if f.kind == "Surface hole" {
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
                } else if let Some(input) = &f.input {
                    let parameter = match edits.pop() {
                        None => None,
                        Some(Edit::Add { parameter }) if edits.is_empty() => Some(parameter),
                        _ => return Err("Start the finish again.".into()),
                    };
                    next = fresh(&doc, session, "f");
                    edits.push(Edit::Finish {
                        id: next.clone(),
                        label: f.label.clone(),
                        op,
                        parameter,
                        source: input.source.clone(),
                    });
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
        if !blank
            && action.is_none()
            && let Some(session) = &self.session
        {
            let doc = session.document();
            let mut features = doc.history.len();
            let mut parameters = doc.parameters.len();
            for edit in &edits {
                match edit {
                    Edit::Insert { .. } => features += 1,
                    Edit::Add { .. } => parameters += 1,
                    Edit::Finish { parameter, .. } => {
                        features += 1;
                        parameters += usize::from(parameter.is_some());
                    }
                    _ => {}
                }
            }
            if features > 32 || parameters > 64 {
                return Err(format!(
                    "Part limit: this change would use {features}/32 features and {parameters}/64 parameters. Reuse an existing tool or dimension, or delete unused items first."
                ));
            }
        }
        let cmd = Command {
            expected_revision: self.revision,
            action: action.unwrap_or(Action::Batch { edits }),
        };
        Ok((next, cmd, first))
    }

    fn publish(
        &mut self,
        desk: Desk,
        edit: check::EditRequest,
        validation: cad_runtime::Validation,
    ) -> Result<(), String> {
        let a = desk.part(&self.expected, edit.request(self)?, validation)?;
        let blank = edit.first.is_some();
        self.receipt = if blank {
            String::new()
        } else {
            serde_json::to_string(&edit.command).unwrap()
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
            self.staged = None;
            self.first_dimensions = FirstDimensions::default();
            format!("Created {}", names(doc, [doc.root.id.clone()]))
        } else if let Some(previous) = self.session.as_ref().map(Session::document)
            && previous.root != doc.root
        {
            format!(
                "Output: {} ({}) → {} ({})",
                names(previous, [previous.root.id.clone()]),
                previous.root.id,
                names(doc, [doc.root.id.clone()]),
                doc.root.id
            )
        } else if changed.is_empty() {
            "Changes applied".into()
        } else {
            format!("Updated: {changed}")
        };
        self.session = Some(a.session);
        self.expected = desk.authority();
        self.select(edit.select);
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
    search: Signal<String>,
    filter: Signal<String>,
    pick: Signal<Option<selection::Pick>>,
    fine: Signal<bool>,
    isolate: Signal<bool>,
    inspection: Signal<Option<(dioxus_viewport::Geometry, String)>>,
    appearance: Signal<dioxus_viewport::Appearance>,
    validator: cad_runtime::CadEngine,
    checking: Signal<Option<check::Proposal>>,
    state: Signal<State>,
    drawing: Signal<Option<Feature>>,
    created: Signal<Option<(usize, String)>>,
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
            let result = s
                .session
                .as_ref()
                .filter(|_| s.form.grouped)
                .and_then(|session| {
                    let d = session.document();
                    holes::groups(d, &d.compile().ok()?)
                        .into_iter()
                        .find(|g| g.members.iter().any(|m| m.id == s.selected))?
                        .members
                        .last()
                        .map(|m| m.id.clone())
                });
            let mut form = Form::start(
                kind,
                s.session
                    .as_ref()
                    .filter(|_| !*self.blank.peek())
                    .map(Session::document),
                result.as_deref().unwrap_or(&s.selected),
                s.staged.as_ref(),
            );
            if profiles::operation(kind) {
                let doc = s
                    .session
                    .as_ref()
                    .filter(|_| !*self.blank.peek())
                    .map(Session::document);
                let plan = doc.and_then(|d| d.compile().ok());
                let features = profiles::solved(
                    doc.map_or(s.staged.as_slice(), |d| &d.history),
                    plan.as_ref()
                        .map_or(s.first_dimensions.values(), |p| &p.values),
                );
                let source = form.options.ports.last_mut().unwrap();
                if source.is_empty() {
                    let mut eligible = features
                        .iter()
                        .filter(|f| profiles::enabled(kind, &features, Some(f)));
                    if let (Some(f), None) = (eligible.next(), eligible.next()) {
                        *source = f.id.clone();
                    }
                }
                form.profile.name = profiles::unique(kind, &features, source);
            }
            if *self.blank.peek() && kind == "Parameter table" {
                form.table = s.first_dimensions.rows().to_vec();
            }
            form
        };
        let target = match form.fields.first() {
            _ if profiles::operation(kind) && form.profile.name.is_empty() => form
                .options
                .ports
                .iter()
                .position(String::is_empty)
                .map_or_else(|| "profile".into(), |i| format!("port-{i}")),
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
        if kind != "Subtract" {
            focus(target);
        }
    }
    fn change(mut self, edit: impl FnOnce(&mut Form)) {
        if self.checking.peek().is_some() {
            return;
        }
        self.panel.set("Inspector");
        if !*self.draft.peek() {
            self.state.write().expected = self.desk.authority();
            self.desk.import_id += 1;
            self.desk.engine.set_draft(true);
            self.draft.set(true);
        }
        let mut s = self.state.write();
        s.error.clear();
        s.form.invalid_cell = None;
        edit(&mut s.form);
    }
    fn submit(mut self, action: Option<Action>) {
        if self.checking.peek().is_some() {
            return;
        }
        if *self.blank.peek()
            && action.is_none()
            && *self.draft.peek()
            && self.state.peek().form.kind == "Parameter table"
        {
            let mut s = self.state.write();
            if s.expected != self.desk.authority() || self.drawing.peek().is_some() {
                s.error = "The part changed. Cancel and reopen the table.".into();
                return;
            }
            let sketch = s.staged.as_ref().and_then(|f| match &f.op {
                Operation::Sketch(sketch) => Some(sketch),
                _ => None,
            });
            match s.first_dimensions.stage(&s.form.table, sketch) {
                Ok(dimensions) => {
                    s.first_dimensions = dimensions;
                    drop(s);
                    self.cancel();
                }
                Err(error) => {
                    let (field, message) = match error {
                        DimensionError::Symbol(i, msg) => {
                            (Some(format!("symbol-{i}")), format!("Row {}: {msg}", i + 1))
                        }
                        DimensionError::Expression(i, msg) => (
                            Some(format!("expression-{i}")),
                            format!("Row {}: {msg}", i + 1),
                        ),
                        DimensionError::Table(msg) => (None, msg),
                    };
                    s.error = message;
                    s.form.invalid_cell = field.clone();
                    // The initial focus on symbol-0 may still be queued
                    // when Enter submits. Claim the mounted input now so
                    // that request cannot preempt the diagnostic reveal.
                    if let Some(target) = element(field.as_deref().unwrap_or("part-apply")) {
                        let _ = target.focus();
                    }
                    reveal(field.unwrap_or_else(|| "part-error".into()));
                }
            }
            return;
        }
        if !*self.draft.peek() {
            self.state.write().expected = self.desk.authority();
        }
        if action.is_none() {
            let mut s = self.state.write();
            if let Some((key, _)) = s.form.fields.iter().find(|(k, text)| {
                matches!(
                    k.as_str(),
                    "width" | "height" | "depth" | "diameter" | "length" | "thickness" | "radius"
                ) && text
                    .trim()
                    .trim_end_matches("mm")
                    .parse::<f64>()
                    .is_ok_and(|n| n <= 0.)
            }) {
                let key = key.clone();
                s.error = format!("Enter a positive {key}, for example 6mm.");
                reveal(format!("dim-{key}"));
                return;
            }
            if s.form.kind == "Subtract"
                && let Some(i) = s.form.options.ports.iter().position(String::is_empty)
            {
                s.error = if i == 0 {
                    "Select the solid to cut."
                } else {
                    "Choose a different solid as cutter or create one under Cutter source."
                }
                .into();
                reveal(format!("port-{i}"));
                return;
            }
        }
        if let Err(error) = self.stage(action, None) {
            let mut s = self.state.write();
            s.error = error;
            if s.form.kind == "Parameter" && s.error.starts_with("param.units") {
                focus("part-text".into());
            } else if s.error.starts_with("profile.")
                || s.error.starts_with("contour.")
                || s.error.starts_with("revolve.")
                || s.error.starts_with("selection.")
                || s.error.starts_with("finish.")
            {
                // Enter can submit from an input. Move focus out of it now
                // so the deferred alert can take focus after rendering.
                if let Some(apply) = element("part-apply") {
                    let _ = apply.focus();
                }
                reveal("part-error".into());
                return;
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
    fn cancel(mut self) {
        if *self.blank.peek()
            && !*self.draft.peek()
            && (self.state.peek().staged.is_some()
                || !self.state.peek().first_dimensions.parameters().is_empty())
            && !projects::confirm(
                "Discard the staged sketch and dimensions? This cannot be undone.",
            )
        {
            return;
        }
        if self.checking.peek().is_some() {
            self.stop_check();
            return;
        }
        self.drawing.set(None);
        self.pick.set(None);
        let mut s = self.state.write();
        let id = s.selected.clone();
        s.select(id);
        if *self.blank.peek() && !*self.draft.peek() {
            s.staged = None;
            s.first_dimensions = FirstDimensions::default();
            self.blank.set(false);
            if self.desk.engine.status() == "CAD idle" {
                self.desk.engine.open((self.desk.design)());
            }
        }
        self.draft.set(false);
        self.desk.engine.set_draft(*self.blank.peek());
        if *self.blank.peek() {
            self.panel.set("History");
            focus("find-operation".into());
        } else {
            self.panel.set("Inspector");
            focus_properties();
        }
    }
}

#[component]
pub fn Workspace(desk: Desk, author: Author, debug: bool, children: Element) -> Element {
    let Author {
        blank,
        draft,
        mut created,
        mut mounted,
        ..
    } = author;
    let notice = use_hook(move || {
        created
            .write()
            .take()
            .and_then(|(mount, notice)| (mount == *desk.revision_key.peek()).then_some(notice))
    });
    let mut panel = use_signal(|| {
        if notice.is_some() {
            "Inspector"
        } else {
            "History"
        }
    });
    let mut state = use_signal(|| {
        let session = Document::open(&desk.design.peek())
            .ok()
            .and_then(|d| Session::new(d).ok());
        let mut s = State {
            session,
            staged: None,
            first_dimensions: FirstDimensions::default(),
            selected: String::new(),
            expected: desk.authority(),
            revision: 0,
            form: Form::default(),
            notice: notice.unwrap_or_default(),
            error: String::new(),
            receipt: String::new(),
            reset: 0,
        };
        s.select(String::new());
        s
    });
    let mut more = use_signal(|| false);
    let settings: cad_workspace::views::Settings = use_context();
    let mut isolate = use_signal(|| false);
    let mut fine = use_signal(|| false);
    let ui = Ui {
        search: use_signal(String::new),
        filter: use_signal(String::new),
        pick: use_signal(|| None),
        fine,
        isolate,
        inspection: settings.inspection,
        appearance: settings.appearance,
        validator: cad_runtime::use_cad_engine(),
        checking: use_signal(|| None),
        state,
        drawing: use_signal(|| None),
        created,
        desk,
        blank,
        draft,
        panel,
    };
    use_effect(move || ui.check_result());
    // The toolbar and viewport are siblings of this keyed editor. A late
    // unmount must never clear a newer editor's command target.
    use_hook(move || mounted.set(Some((*desk.revision_key.peek(), ui))));
    use_drop(move || {
        if mounted.peek().is_some_and(|(_, active)| active == ui) {
            mounted.set(None);
        }
    });
    let s = state.read();
    let doc = s
        .session
        .as_ref()
        .filter(|_| !blank())
        .map(Session::document);
    let active_row = s.selected.clone();
    use_effect(use_reactive(&active_row, move |id| {
        if let (Some(row), Some(tree)) = (element(&format!("row-{id}")), element("feature-tree")) {
            let row = row.get_bounding_client_rect();
            let bounds = tree.get_bounding_client_rect();
            if row.bottom() > bounds.bottom() || row.top() < bounds.top() + 44. {
                tree.set_scroll_top(
                    tree.scroll_top() + (row.top() - bounds.top() - bounds.height() / 2.) as i32,
                );
            }
        }
    }));
    let (undo, redo) = s
        .session
        .as_ref()
        .map(Session::history_lengths)
        .unwrap_or_default();
    let f = &s.form;
    let plan = doc.map(|d| d.compile().unwrap());
    let uses = |key: &str| consumers(plan.as_ref().unwrap(), key);
    let selected = doc.and_then(|d| d.history.iter().find(|f| f.id == s.selected));
    let can_isolate = selected.is_some_and(|f| f.op.role() == Role::Solid);
    use_effect(use_reactive(&can_isolate, move |eligible| {
        if !eligible && *isolate.peek() {
            isolate.set(false);
        }
    }));
    let bindings = selected
        .filter(|_| f.options.existing)
        .map(|feature| f.bindings(&feature.op))
        .unwrap_or_default();
    let shared = |i: usize| {
        bindings.get(i).copied().flatten().is_some_and(|(pid, _)| {
            uses(pid).len() > 1 || bindings.iter().flatten().filter(|b| b.0 == pid).count() > 1
        })
    };
    let needs_scope = |i: usize| {
        shared(i)
            && !f.options.detached.contains(&i)
            && !f.shared.contains(&i)
            && doc.is_some_and(|d| {
                let p = d
                    .parameters
                    .iter()
                    .find(|p| p.id == bindings[i].unwrap().0)
                    .unwrap();
                let text = &f.fields[i].1;
                d.display_expression(&p.expr).as_ref().ok() != Some(text)
                    && !matches!(d.parse_expression(text), Ok(Expr::Ref { .. }))
            })
    };
    let consent = f.options.cutter == "Surface hole" && !f.hole.accepted;
    let unresolved_field = (0..f.fields.len())
        .find(|&i| needs_scope(i))
        .map(|i| format!("dim-{}", f.fields[i].0));
    let unresolved = unresolved_field.is_some();
    use_effect(use_reactive(&unresolved_field, move |field| {
        if let Some(input) = field.and_then(|id| element(&id))
            && let Some(row) = input.closest(".dimension-row").ok().flatten()
        {
            row.scroll_into_view();
        }
    }));
    let drills = doc
        .zip(plan.as_ref())
        .map(|(d, p)| holes::groups(d, p))
        .unwrap_or_default();
    let dimensions_using = |pid: &str| {
        doc.map_or(0, |d| {
            d.history
                .iter()
                .flat_map(|feature| feature.op.properties())
                .filter(|(id, _)| *id == pid)
                .count()
        })
    };
    let diagnostics = desk.engine.failure() == Some(cad_runtime::FailureKind::Modeling);
    let id = s.selected.clone();
    let is_output = doc.is_some_and(|d| d.root.id == id);
    let can_rewire = selected
        .is_some_and(|item| matches!(item.op.role(), Role::Solid | Role::Pattern))
        && (is_output || !uses(&id).is_empty());
    let replacements = if can_rewire {
        replacements(doc.unwrap(), plan.as_ref().unwrap(), &id)
    } else {
        vec![]
    };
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
    let initial = blank().then(|| {
        s.first_dimensions.readings(
            &f.fields
                .iter()
                .map(|(k, v)| (k.clone(), dimension_text(k, v)))
                .collect::<Vec<_>>(),
        )
    });
    let mut dependencies = Vec::new();
    if draft()
        && bound
        && !unresolved
        && let Some(session) = s.session.as_ref()
        && let Ok((_, command, _)) = s.prepare(false, None)
        && let Ok(change) = session.clone().apply(command)
    {
        let before = &plan.as_ref().unwrap().values;
        let after = &change.plan.values;
        for feature in &session.document().history {
            if feature.id == s.selected {
                continue;
            }
            let fields = Form::selected(session.document(), &feature.id).fields;
            for (i, (key, unit)) in feature.op.properties().iter().enumerate() {
                if let (Some((_, a)), Some((_, b))) = (before.get(*key), after.get(*key))
                    && a != b
                {
                    let name = fields.get(i).map_or(*key, |field| &field.0);
                    dependencies.push(format!(
                        "{} · {name}: {a} → {b} {}",
                        feature.label,
                        suffix(*unit)
                    ));
                }
            }
        }
        for param in &session.document().parameters {
            if let (Some((unit, a)), Some((_, b))) = (before.get(&param.id), after.get(&param.id))
                && a != b
                && !matches!(param.expr, Expr::Literal { .. })
            {
                dependencies.push(format!("{}: {a} → {b} {}", param.symbol, suffix(*unit)));
            }
        }
    }
    let mut collapsed = use_signal(|| false);
    let mut preview = use_signal(|| true);
    let probe = cad_runtime::use_cad_engine();
    let mut show_dimensions = use_signal(|| true);
    let mut composing = use_signal(|| false);
    let mut search = ui.search;
    let mut filter = ui.filter;
    let matches_history = |key: &str, text: String| {
        let query = filter.read();
        if query.as_str() == "@output" {
            plan.as_ref()
                .is_some_and(|p| p.active.iter().any(|id| id == key))
        } else {
            text.to_lowercase().contains(query.as_str())
                || drills.iter().any(|g| {
                    g.members.last().is_some_and(|cut| cut.id == key)
                        && g.title.to_lowercase().contains(query.as_str())
                })
        }
    };
    let mut related = use_signal(String::new);
    let cad_workspace::views::Settings {
        mut inspection,
        mut marker,
        mut dimensions,
        mut edge,
        ..
    } = settings;
    use_drop(move || {
        inspection.set(None);
        dimensions.set(Vec::new());
        edge.set(None);
        marker.set(None);
    });
    let revision = s.revision;
    // The box kernel is centred in XY, with its bottom on Z=0.
    let box_size = selected.and_then(|feature| {
        if doc?.root.id != feature.id || feature.suppressed {
            return None;
        }
        let (width, depth, height) = match &feature.op {
            Operation::Box {
                width,
                depth,
                height,
            }
            | Operation::RoundedBox {
                width,
                depth,
                height,
                ..
            } => (width, depth, height),
            Operation::Cylinder { diameter, height } => (diameter, diameter, height),
            _ => return None,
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
            && desk.engine.can_export()
    });
    let cylinder = f.kind == "Cylinder";
    use_effect(use_reactive(
        (&active_size, &cylinder),
        move |(size, cylinder)| {
            let labels = size
                .map(|[w, d, h]| {
                    let a = [-w / 2., if cylinder { 0. } else { -d / 2. }, 0.];
                    let ends = [[w / 2., a[1], 0.], [a[0], d / 2., 0.], [a[0], a[1], h]];
                    [
                        if cylinder { "Diameter" } else { "Width" },
                        "Depth",
                        "Height",
                    ]
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| !cylinder || *i != 1)
                    .map(|(i, name)| dioxus_viewport::Dimension {
                        id: if cylinder && i == 0 { 3 } else { i as u32 },
                        anchors: [a, ends[i]],
                        label: format!("{name} {} mm", [w, d, h][i]),
                        editable: true,
                    })
                    .collect()
                })
                .unwrap_or_default();
            dimensions.set(labels);
        },
    ));
    use_effect(use_reactive(&revision, move |_| {
        marker.set(None);
        isolate.set(false);
    }));
    let drawing = ui.drawing.read().is_some();
    let solved_features = profiles::solved(
        doc.map_or(s.staged.as_slice(), |d| d.history.as_slice()),
        plan.as_ref()
            .map_or(s.first_dimensions.values(), |p| &p.values),
    );
    let features = solved_features.as_slice();
    let profile_form = profiles::operation(&f.kind) && !f.options.replace;
    let needs_profile = profile_form && profiles::links(f, features).is_err();
    let first_preview =
        (blank() && draft() && !drawing && !composing() && profile_form && !needs_profile)
            .then(|| profiles::first_preview(&s));
    let mut preview_error = None;
    let checking = ui.checking.read().is_some();
    let pending_pick = ui.pick.read();
    let line = f
        .input
        .as_ref()
        .filter(|input| input.current(ui, &s))
        .map(|input| input.line());
    let input_ready = f.input.is_none() || line.is_some();
    use_effect(use_reactive(&line, move |line| edge.set(line)));
    let pick_ready = input_ready
        && pending_pick.as_ref().is_none_or(|p| p.ready(ui, &s))
        && (!f.options.replace || replacements.iter().any(|(_, item)| item.id == f.text));
    let trial = if checking
        || composing()
        || blank()
        || drawing
        || needs_profile
        || pending_pick.is_some()
        || f.input.is_some()
    {
        None
    } else if draft()
        && (preview() || doc.is_some_and(|d| d.history.len() >= 28 || d.parameters.len() >= 48))
    {
        match s.prepare(false, None).and_then(|(_, cmd, _)| {
            if !preview() {
                return Ok(None);
            }
            let session = s.session.as_ref().ok_or("Create a part first")?;
            desk.preview_part(&s.expected, Request::Edit(session, cmd))
                .map(Some)
        }) {
            Ok(d) => d.map(|design| (design, String::from("Temporary draft"))),
            Err(error) => {
                preview_error = Some(error);
                None
            }
        }
    } else if !draft() && isolate() {
        selected
            .filter(|f| f.op.role() == Role::Solid)
            .and_then(|f| {
                let mut d = doc?.clone();
                d.root = link(&d, &f.id).ok()?;
                Some((parameters::Design::new(&d), format!("Isolated {}", f.label)))
            })
    } else if fine() && !draft() && desk.engine.can_export() {
        Some(((desk.design)(), String::from("Fine mesh")))
    } else {
        None
    };
    let over_limit = preview_error
        .as_deref()
        .filter(|e| e.starts_with("Part limit:"));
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
    let tree_hidden = collapsed() || expanded;
    let review_required = consent || !edits.is_empty() || !dependencies.is_empty();
    let profile_kinds: Vec<_> = profiles::KINDS
        .into_iter()
        .filter(|k| !blank() || !profiles::needs_target(k))
        .filter(|k| profiles::matches_search(k, search.read().as_str()))
        .collect();
    let profile_match = !profile_kinds.is_empty();
    let found = |label: &str| matches_command(label, &search.read());
    let sketch_match = found(if blank() && s.staged.is_some() {
        "New sketch Edit staged sketch"
    } else {
        "New sketch"
    });
    let stage_table = blank() && found("parameter table dimensions");
    let finish_match = expanded && !blank() && found("Fillet and chamfer edge finish");
    let can_finish = doc.zip(plan.as_ref()).is_some_and(|(doc, p)| {
        p.selectable.contains_key(&doc.root.id)
            || doc
                .history
                .iter()
                .any(|f| f.id == doc.root.id && matches!(f.op, Operation::Fillet { .. }))
    });
    let can_extrude = expanded && profile_match && profiles::enabled("Extrude", features, None);
    let can_revolve = expanded && profile_match && profiles::enabled("Revolve", features, None);
    let hole_match = !blank() && found("Drill hole surface countersink counterbore");
    let hole_profile = if search.read().contains("sink") {
        "sink"
    } else if search.read().contains("bore") {
        "bore"
    } else {
        ""
    };
    let choice = !blank()
        && !bound
        && f.finish.is_none()
        && !matches!(
            f.kind.as_str(),
            "Rectangular pattern" | "Add parameter" | "Parameter table" | "Selection"
        )
        && !f.options.replace
        && pending_pick.is_none();
    rsx! {
        if drawing {
            drawing::Editor { ui }
        }
        if checking {
            check::Progress { ui }
        }
        if blank() {
            article { class:"flex min-h-0 min-w-0 flex-col", aria_label:"Model preview",
                div {class:"new-solid grid flex-1 place-content-center justify-items-center gap-3 text-center p-6",
                    onmounted:move |_|{
                        if let Some(search)=element("find-operation") {let _=search.focus();}
                    },
                    if draft() {
                        if let Some(values)=&initial && !values.is_empty(){
                            if let Some(Ok((_,Some((kind,size,negative)))))=&first_preview {
                                {stock_diagram(kind,*size,Some(*negative))}
                                small{"Dashed outline · sketch plane"}
                            }else if let Some(Feature{op:Operation::Sketch(sketch),..})=features.first() && profile_form{
                                {staged_sketch(sketch)}
                            }else{{stock_preview(&f.kind,values)}}
                            div{class:"stock-readings",for ((key,_),v) in f.fields.iter().zip(values){
                                if let Ok((unit,n))=v{span{{field_label(key)} " " strong{"{n} "{suffix(*unit)}}}}
                            }}
                        }else{{shape_icon(&f.kind)}}
                        h1{class:"text-2xl font-bold","{f.kind}"}
                        if let Some(Ok((summary,_)))=&first_preview {
                            p{role:"status",class:"wrap-anywhere","{summary}"}
                            p{"Apply to create the solid and keep the sketch."}
                        } else if f.kind=="Parameter table" {
                            p{"Name dimensions before sketching. Use units, for example 80mm or width - 12mm."}
                            p{"These values stay in this tab until you apply the first solid."}
                        } else if f.kind=="Extrude" {
                            p{"Choose a named profile and set the depth in the Inspector."}
                        } else if f.kind=="Revolve" {
                            p{"Choose a profile and construction line, then set the sweep angle in the Inspector."}
                        } else {
                            p{"Set dimensions in the Inspector, then choose Apply."}
                        }
                    } else {
                        if let Some(Feature{op:Operation::Sketch(sketch),..})=features.first(){
                            {staged_sketch(sketch)}
                            if can_extrude{button{class:"btn btn-primary",onclick:move |_|ui.start("Extrude"),"Extrude 6 mm…"}}
                        }else{
                        svg { class:"stock-diagram", "aria-hidden":"true", view_box:"0 0 180 140", fill:"none",
                            stroke:"currentColor", stroke_width:"1.6", stroke_linejoin:"round",
                            path { d:"M24 89 90 55l66 34-66 35zM90 55V10", stroke_dasharray:"4 4", opacity:".55" }
                            path { d:"M36 42 90 14l54 28-54 28Z",fill:"#bad4ff" }
                            path { d:"M36 42v46l54 28V70z",fill:"#83a8e8" }
                            path { d:"M144 42v46l-54 28V70z",fill:"#6283cb" }
                            path { d:"M36 99v12m54 14v12m54-38v12M36 105l54 26 54-26M152 42h12m-12 46h12m-6-46v46",opacity:".8" }
                        }
                        }
                        h1{class:"text-2xl font-bold","New part"}
                        if !s.first_dimensions.parameters().is_empty(){
                            p{id:"staged-dimensions","Staged dimensions: "
                                {s.first_dimensions.parameters().iter().map(|p|format!("{} = {}{}",p.symbol,s.first_dimensions.values()[&p.id].1,suffix(s.first_dimensions.values()[&p.id].0))).collect::<Vec<_>>().join(", ")}
                                ". Cancel discards them."}
                        }
                        if let Some(feature)=&s.staged {
                            p{role:"status","{feature.label} is staged in this tab. Choose a first solid to keep both. Cancel discards the sketch."}
                        } else {
                            p{"Start with a sketch or choose a shape. Shapes grow along +Z from the XY plane."}
                        }
                    }
                }
            }
        }
        nav{class:"part-nav",aria_label:"Part panels",
            button{id:"show-history",class:"btn btn-sm",aria_pressed:active=="History",disabled:draft(),
                onclick:move |_|{
                    panel.set("History");
                    if !blank(){
                        more.set(false);search.set(String::new());collapsed.set(false);
                        focus_then("show-history".into(),|_|{
                            if let Some(tree)=element("feature-tree")
                                && let Ok(Some(row))=tree.query_selector(".part-row[aria-pressed=true]"){
                                row.scroll_into_view();
                            }
                        });
                    }
                },if blank(){"Shapes"}else{"History"}}
            button{id:"show-inspector",class:"btn btn-sm",aria_pressed:active=="Inspector",disabled:blank()&&!draft(),
                onclick:move |_|panel.set("Inspector"),"Inspector"}
            if draft(){
                button{class:"btn btn-sm",onclick:move |_|{
                    let mut height=settings.preview_height;
                    if height().is_some_and(|v|v>35){height.set(Some(32));}
                    panel.set("Inspector");
                    reveal("review-edit".into());
                },"Go to Apply"}
            }else if !blank(){
                button{id:"show-export",class:"btn btn-sm",aria_pressed:active=="Export",
                    onclick:move |_|panel.set("Export"),"Export"}
            }else if !draft(){
                button{class:"btn btn-sm",onclick:move |_|ui.cancel(),"Cancel"}
            }
        }
        aside{class:"inputs border-r border-base-300 p-4",aria_label:"History and parameters","data-active":active=="History",
            "data-command":if debug{s.receipt.as_str()}else{""},"data-revision":"{s.revision}","data-undo":"{undo}","data-redo":"{redo}",
            h2{class:"panel-title",if blank(){{cad_workspace::icon(cad_workspace::Icon::Edges)} "First solid"}else{{cad_workspace::icon(cad_workspace::Icon::History)} "Part history"}}
            if !blank(){button{class:"jump-operations btn btn-sm",onclick:move |_|{
                more.set(true);
                focus_then("find-operation".into(),|el|{if let Ok(Some(panel))=el.closest(".inputs"){panel.set_scroll_top(0);}});
            },"Add operation ↓"}}
            if blank() && desk.library.active(){
                p{"Apply adds a new document to this project."}
            }else if blank() && desk.edited_slot("solid-part"){
                p{role:"status","Apply replaces the solid part in this tab. Cancel to download it first."}
            }
            fieldset{class:"operation-palette grid gap-1 my-3",disabled:draft(),aria_label:"Add operation",
                input{id:"find-operation",class:"input input-sm w-full",placeholder:"Find operation  /",aria_label:"Find operation",r#type:"search",value:"{search}",
                    oninput:move |e|search.set(e.value().to_lowercase())}
                if sketch_match{
                    button{id:"new-sketch",class:"btn btn-sm",onclick:move |_|{
                        search.set(String::new());
                        ui.open_drawing(false);
                    },
                        if blank() && s.staged.is_some() {"Edit staged sketch"}else{"New sketch"}
                    }
                }
                if stage_table{
                    button{id:"stage-parameters",class:"btn btn-sm",onclick:move |_|{
                        search.set(String::new());
                        ui.start("Parameter table");
                    },"Parameter table"}
                }
                if hole_match && let Some(d)=doc{
                    {let stock=d.clone();rsx!{
                        button{id:"add-hole",class:"btn btn-sm",onclick:move |_|{
                            search.set(String::new());more.set(false);ui.start("Subtract");
                            ui.change(|f|{
                                f.options.cutter="Surface hole".into();f.options.ports.truncate(1);
                                f.hole.profile=hole_profile.into();f.cutter_fields();
                                holes::anchor(f,&stock);
                            });reveal("dim-diameter".into());
                        },"Drill hole" if hole_profile=="bore"{" · Counterbore"}else if hole_profile=="sink"{" · Countersink"}}
                    }}
                }
                if expanded && profile_match && (can_extrude || can_revolve || !search.read().is_empty() || s.staged.is_some()){
                    div{class:"flex flex-wrap gap-1 min-w-0",
                        if !blank(){small{class:"w-full font-semibold","Sketch operations"}}
                        for kind in profile_kinds.iter().copied().filter(|k|profiles::enabled(k,features,None)||!search.read().is_empty()){
                            button{id:"add-{kind.to_lowercase()}",class:"btn btn-sm",disabled:!profiles::enabled(kind,features,None),
                                onclick:move |_|{search.set(String::new());more.set(false);ui.start(kind);},"{kind}"}
                        }
                        if profile_kinds.contains(&"Revolve") && !can_revolve && (!search.read().is_empty() || !can_extrude) {
                            details{class:"w-full",summary{"Revolve requirements"} small{{profiles::REVOLVE_HINT}}}
                        }
                        if !can_extrude && (!can_revolve || !search.read().is_empty()) && profile_kinds.iter().any(|k|*k!="Revolve") {
                            small{class:"w-full","Finish a sketch with one axis-aligned rectangle or circle to create a named profile."}
                        } else if can_extrude && profile_kinds.iter().any(|k|profiles::needs_target(k)) && !profiles::enabled("Pocket",features,None) {
                            small{class:"w-full","For a boss or pocket, sketch a circle inside a rectangular extrusion on the same plane."}
                        }
                    }
                }
                if finish_match && (can_finish || !search.read().is_empty()){
                        button{id:"show-finishes",class:"btn btn-sm",disabled:!can_finish,
                            onclick:move |_|{
                                search.set(String::new());
                                more.set(false);
                                panel.set("Inspector");
                                reveal("edge-finishes".into());
                            },"Fillet and chamfer"}
                        if !can_finish{small{"Set a rectangular XY extrusion or its through pocket as output to select edges."}}
                }
                if !blank() && search.read().is_empty(){
                    div{class:"flex flex-wrap gap-1",
                        button{id:"all-operations",class:"btn btn-sm btn-outline",aria_expanded:more(),onclick:move |_|more.toggle(),
                            if more(){"Fewer operations"}else{"All operations"}}
                    }
                }
                for (title,items) in [("Shapes",&PRIMITIVES[..]),("Transform & pattern",&OPERATIONS[..4]),("Booleans",&OPERATIONS[4..7]),("Dimensions",&OPERATIONS[7..])]{
                    if expanded && (!blank()||title=="Shapes") && items.iter().any(|k|found(k)){
                        div{class:if title=="Shapes"{"shape-list"}else{"flex flex-wrap gap-1"},
                            if !blank(){small{class:"w-full font-semibold","{title}"}}
                            for kind in items.iter().copied().filter(|k|found(k)){
                                button{class:"btn btn-sm",class:if blank() && draft() && f.kind==kind{"chosen-shape"},onclick:move |_|{search.set(String::new());more.set(false);ui.start(kind);},{shape_icon(kind)}"{kind}"}
                            }
                        }
                    }
                }
                if !hole_match && !stage_table && !profile_match && !finish_match && !sketch_match && !PRIMITIVES.iter().chain(OPERATIONS.iter().filter(|_|!blank())).any(|k| found(k)){
                    p{role:"status","No matches. Clear the search to see available operations."}
                }
            }
            if let Some(doc)=doc{
                if doc.history.len()>=28 || doc.parameters.len()>=56{
                    p{class:"limit-warning","{doc.history.len()}/32 features · {doc.parameters.len()}/64 parameters. Reuse dimensions or remove unused items before adding tools or patterns."}
                }
                div{class:"flex gap-2 my-2",
                    button{id:"part-undo",class:"btn btn-sm",disabled:draft()||undo==0,onclick:move |_|ui.submit(Some(Action::Undo)),"Undo"}
                    button{id:"part-redo",class:"btn btn-sm",disabled:draft()||redo==0,onclick:move |_|ui.submit(Some(Action::Redo)),"Redo"}
                    button{class:"btn btn-sm",aria_expanded:"{!tree_hidden}",onclick:move |_|{
                        more.set(false);search.set(String::new());collapsed.set(!tree_hidden);
                    },if tree_hidden{"Show tree"}else{"Hide tree"}}
                }
                fieldset{id:"feature-tree",class:"feature-tree",disabled:draft(),hidden:collapsed(),onkeydown:navigate_tree,
                    input{class:"input input-xs w-full",r#type:"search",aria_label:"Filter history",placeholder:"Filter by name or ID",value:"{filter}",oninput:move |e|filter.set(e.value().to_lowercase())}
                    if !filter.read().is_empty(){
                        {let count=doc.history.iter().filter(|f|matches_history(&f.id,format!("{} {} {}",f.id,f.label,kind(&f.op)))).count()
                            +doc.parameters.iter().filter(|p|matches_history(&p.id,format!("{} {} {}",p.id,p.label,p.symbol))).count();
                        rsx!{p{role:"status",if filter.read().as_str()=="@output"{"Printable output · "}"{count} " if count==1{"match"}else{"matches"} " of {doc.history.len()+doc.parameters.len()}"} }}
                        button{class:"btn btn-sm",onclick:move |_|filter.set(String::new()),"Clear filter"}
                    }
                    details{open:true,
                    summary{class:"text-xs font-semibold cursor-pointer py-1","Operations · {doc.history.len()} " if doc.history.len()==1{"feature"}else{"features"}}
                    for feature in doc.history.iter().filter(|f|matches_history(&f.id,format!("{} {} {}",f.id,f.label,kind(&f.op)))){
                        if let Some(group)=drills.iter().find(|g|g.members.contains(&feature) && (filter.read().is_empty() || (g.members.last()==Some(&feature) && g.title.to_lowercase().contains(filter.read().as_str())))){
                            if group.members.last()==Some(&feature){
                                {let tool=group.members[0].id.clone();
                                let position=group.members[1].id.clone();
                                rsx!{div{class:"drill-group",
                                    button{class:"part-row",aria_pressed:group.members.iter().any(|m|m.id==s.selected),
                                        onclick:move |_|{state.write().select(tool.clone());panel.set("Inspector");focus_properties();},
                                        "{group.title}" if doc.root.id==feature.id{" · Output"}
                                        if feature.suppressed{" · Suppressed"}
                                        if history::inactive(doc,plan.as_ref().unwrap(),feature){" · Inactive"}
                                        small{class:"block","{group.position}"}
                                    }
                                    button{class:"btn btn-sm",onclick:move |_|{state.write().select(position.clone());panel.set("Inspector");focus_properties();},"Edit position"}
                                    details{summary{"Construction · {group.members.len()}"}
                                        for member in &group.members {
                                            {let id=member.id.clone();rsx!{
                                                button{id:"row-{id}",class:"part-row",aria_pressed:s.selected==id,
                                                    onclick:move |_|{state.write().select_mode(id.clone(),false);panel.set("Inspector");focus_properties();},
                                                    "{member.label} · {id}"}
                                            }}
                                        }
                                    }
                                }}}
                            }
                        }else{
                        {let id=feature.id.clone();let hover=id.clone();let focus_id=id.clone();rsx!{
                            button{key:"{id}",id:"row-{id}",title:"{id}",class:"part-row",class:if highlight(&id){"related"},aria_pressed:"{s.selected==id}",
                                onmouseenter:move |_|related.set(hover.clone()),onmouseleave:move |_|related.set(String::new()),onfocus:move |_|related.set(focus_id.clone()),onblur:move |_|related.set(String::new()),
                                onclick:move |_|{state.write().select(id.clone());panel.set("Inspector");focus_properties();},
                                "{feature.label}" if doc.root.id==feature.id{" · Output"}
                                if feature.suppressed{" · Suppressed"}
                                if history::inactive(doc,plan.as_ref().unwrap(),feature){" · Inactive"}
                                small{class:"block",if kind(&feature.op)!=feature.label{{kind(&feature.op)}}
                                    if !feature.op.links().is_empty(){" ← "{names(doc,feature.op.links().iter().map(|l|l.id.clone()))}}
                                }
                            }
                        }}
                        }
                    }
                    }
                    h3{id:"dimensions",tabindex:"-1",class:"mt-2 font-semibold","Parameters"}
                    for (category,title) in ["Shared or used in formulas","Derived","Used once","Unused"].into_iter().enumerate(){
                        details{class:"parameter-group",open:true,
                        summary{class:"text-xs font-semibold cursor-pointer py-1","{title}"}
                        for p in doc.parameters.iter().filter(|p|{
                            if !matches_history(&p.id,format!("{} {} {}",p.id,p.label,p.symbol)){return false;}
                            let u=uses(&p.id);
                            category==if u.is_empty(){3}else if u.len()>1||dimensions_using(&p.id)>1||doc.parameters.iter().any(|p|u.contains(&p.id)){0}else if matches!(p.expr,Expr::Literal{..}){2}else{1}
                        }){
                        {let id=p.id.clone();let display=doc.display_expression(&p.expr).unwrap();let (unit,value)=plan.as_ref().unwrap().values[&id];rsx!{
                            button{key:"{id}",id:"row-{id}",title:"{id}",class:"part-row",class:if highlight(&id){"related"},aria_pressed:"{s.selected==id}",onclick:move |_|{state.write().select(id.clone());panel.set("Inspector");focus_properties();},
                                if p.label!=p.symbol{"{p.label} · "} "{p.symbol} = {display}"
                                small{class:"block",
                                    if dimensions_using(&id)>1{
                                        {let count=doc.history.iter().filter(|feature|feature.op.properties().iter().any(|b|b.0==id)).count();
                                            rsx!{"{dimensions_using(&id)} dimensions · {count} " if count==1{"feature"}else{"features"} " · "}}
                                    }
                                    if !matches!(p.expr,Expr::Literal{..}){"{value} "{suffix(unit)}" · "}
                                    if uses(&id).is_empty(){"Unused"}else{"Used by "{names(doc,uses(&id).into_iter().take(2))} if uses(&id).len()>2{" +{uses(&id).len()-2} more"}}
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
                                let mut m=desk.measurement;
                                if m.peek().active && desk.engine.can_export(){m.write().push(frame.origin_mm,true);}
                            },
                            "{key} · {frame.origin_mm:?} mm"}
                        }}
                    }
                }
            }
        }
        aside{id:"part-output",class:"output border-l border-base-300 p-4",aria_label:"Inspector and export","data-panel":active,
            section{class:"inspector grid min-w-0 gap-2 wrap-anywhere",oncompositionstart:move |_|composing.set(true),oncompositionend:move |_|composing.set(false),onkeydown:move |e|{
                if e.key()==Key::Enter && !e.is_composing() && !composing() && draft() && !needs_profile && web_sys::window().unwrap().document().unwrap().active_element().is_some_and(|e|e.tag_name()=="INPUT" && e.get_attribute("type").as_deref()!=Some("checkbox")){
                    e.prevent_default();
                    if !e.is_auto_repeating() && pick_ready && !unresolved {
                        if review_required{
                            if let Some(review)=element("review-edit"){let _=review.focus();review.scroll_into_view();}
                        }else{ui.submit(None);}
                    }
                }
            },
                div{class:"inspector-head flex items-center justify-between",
                    h2{id:"properties",tabindex:"-1",class:"panel-title",{cad_workspace::icon(cad_workspace::Icon::Inspector)} "Inspector"}
                    if !blank() && !draft(){
                        button{class:"jump-export btn btn-sm",onclick:move |_|reveal("export-heading".into()),"Export"}
                    }
                }
                if blank() && !draft(){
                    p{class:"description","Choose a shape to set its dimensions here."}
                }
                if !blank() && !draft() && !s.notice.is_empty(){
                    p{id:"regeneration-status",role:"status",class:"text-xs","{s.notice}"}
                    if debug {
                        details{class:"text-xs",
                            summary{class:"cursor-pointer","Revision details"}
                            "Model revision {s.revision} counts edits in this session. The build number tracks geometry requests."
                        }
                    }
                }
                if diagnostics && !blank(){
                    div{role:"alert",class:"rounded-box bg-error text-error-content p-2",
                        p{"Build failed. Change the dimensions or operands. Export blocked."}
                        if undo>0 && !draft(){button{class:"btn btn-sm",onclick:move |_|ui.submit(Some(Action::Undo)),"Undo last edit"}}
                        if desk.library.local() && !draft(){button{class:"btn btn-sm",onclick:move |_|desk.recover_previous(),"Open previous save in session"}}
                        details{summary{"Build details"}
                            for error in serde_json::from_str::<serde_json::Value>(&desk.engine.diagnostics()).unwrap()["diagnostics"].as_array().cloned().unwrap_or_default(){
                                p{{diagnostic(doc,&error)}}
                            }
                        }
                    }
                }
                if let Some(pick)=pending_pick.as_ref(){
                    {pick.controls(ui,&s)}
                }else if !draft() && let Some(feature)=selected && let Operation::Sketch(sketch)=&feature.op {
                    strong{"{feature.label} · Sketch"}
                    small{{format!("{:?}", sketch.plane).to_ascii_uppercase()}" plane"}
                    p{"Points: {sketch.points.len()} · Lines: {sketch.lines.len()} · Circles: {sketch.circles.len()}"}
                    p{"Constraints: {sketch.constraints.len()} · Profiles: {sketch.profiles.len()}"}
                    if let Some(solution)=plan.as_ref().and_then(|p|p.solutions.get(&feature.id)){
                        p{"Degrees of freedom: {solution.freedom} · Redundant: {solution.redundant.len()}"}
                    }
                    button{id:"edit-sketch",class:"btn btn-sm btn-primary",onclick:move |_|ui.open_drawing(true),"Edit sketch"}
                    div{class:"flex flex-wrap gap-1",
                        for kind in profiles::KINDS {
                            button{id:"sketch-{kind.to_lowercase()}",class:"btn btn-sm",disabled:!profiles::enabled(kind,features,Some(feature)),
                                onclick:move |_|ui.start(kind),"{kind}"}
                        }
                    }
                    if sketch.profiles.is_empty() && plan.as_ref().and_then(|p|p.solutions.get(&feature.id)).is_some_and(|s|s.contour().is_ok()){
                        small{"This closed contour has no profile. Choose Edit sketch, then Create profile and finish."}
                    } else if profiles::enabled("Revolve",features,Some(feature)){
                        small{"Choose Revolve, then select the bushing profile and the +Z construction line."}
                    } else if sketch.plane==Plane::Xz && !profiles::enabled("Extrude",features,Some(feature)){
                        small{{profiles::REVOLVE_HINT}}
                    } else if !profiles::enabled("Extrude",features,Some(feature)){
                        small{"Finish a single axis-aligned rectangle or circle to create a named profile."}
                    } else if !profiles::enabled("Pocket",features,Some(feature)){
                        small{"A boss or pocket needs a circle inside a plain rectangular extrusion on the same plane."}
                    } else {
                        small{"Additive grows a circular boss. Pocket cuts into the target."}
                    }
                }else if f.kind=="Parameter table" {
                    p{class:"text-xs",if blank(){"Stage up to eight dimensions. "}else{"New dimensions · one undo step. "}"Expressions can use earlier rows."}
                    for (i,(symbol,text)) in f.table.iter().enumerate(){
                        div{class:"grid grid-cols-2 gap-1",key:"table-{i}",
                            input{id:"symbol-{i}",class:"input input-sm w-full scroll-mt-16",aria_label:"Symbol {i+1}",aria_invalid:f.invalid_cell.as_deref()==Some(&format!("symbol-{i}")),placeholder:"Symbol",value:"{symbol}",oninput:move |e|ui.change(|f|f.table[i].0=e.value())}
                            input{id:"expression-{i}",class:"input input-sm w-full scroll-mt-16",aria_label:"Expression {i+1}",aria_invalid:f.invalid_cell.as_deref()==Some(&format!("expression-{i}")),placeholder:"Expression",value:"{text}",oninput:move |e|ui.change(|f|f.table[i].1=e.value())}
                            if f.invalid_cell.as_ref().is_some_and(|id|id.ends_with(&format!("-{i}"))){
                                p{id:"part-error",role:"alert",class:"col-span-2 bg-error text-error-content rounded-field p-2","{s.error}"}
                            }
                        }
                    }
                    if !blank(){
                        button{class:"btn btn-xs",disabled:f.table.len()>=64,onclick:move |_|ui.change(|f|f.table.push(Default::default())),"Add row"}
                    }
                }else if f.options.replace{
                    if let Some(d)=doc{
                        p{"Delete {f.label} and rewire every use: "{names(d,uses(&id))} if d.root.id==id{" and printable output"}}
                        label{"Replacement"
                            select{id:"replacement",class:"select select-sm w-full",onchange:move |e|ui.change(|f|f.text=e.value()),
                                option{value:"","Choose…"}
                                for (i,feature) in replacements.iter().copied(){
                                    option{value:"{feature.id}","{i+1}. {feature.label} · {feature.op.role():?}"}
                                }
                            }
                        }
                        small{"Patterns can only feed other patterns or cutter ports. Cycles are rejected."}
                    }
                }else if !drawing && (!blank()||draft()){
                    div{key:"{s.reset}",class:"part-fields grid gap-2 min-w-0",
                        if let Some(drill)=drills.iter().find(|g|g.members.iter().any(|m|m.id==s.selected)) && f.options.existing && f.grouped {
                            strong{"{drill.title}"}
                            small{"{drill.position}"}
                            div{class:"flex gap-2",
                                for (i,label) in [(0,"Hole"),(1,"Position")] {
                                    {let member=drill.members[i].id.clone();rsx!{
                                        button{class:"btn btn-sm",aria_pressed:member==s.selected,disabled:draft(),onclick:move |_|state.write().select(member.clone()),"{label}"}
                                    }}
                                }
                            }
                        }else if f.options.cutter=="Surface hole"{strong{"Drill hole"}}else{strong{"{f.kind}"}}
                        if f.kind=="Selection" && let Some(feature)=selected && let Operation::Selection{target,reference}=&feature.op {
                            {selection::saved(reference,target,doc.is_some_and(|d| d.root==*target),
                                plan.as_ref().is_some_and(|p| p.active.contains(&feature.id)))}
                        }
                        if let Some(op)=&f.finish{
                            {finish::details(ui,op,f.input.is_some(),input_ready)}
                        }else if !f.fields.is_empty() && !profile_form{small{{dimension_help(f)}}}
                        if f.fields.is_empty() && !profile_form{
                            label{"Name" input{id:"part-label",class:"input input-sm w-full",value:"{f.label}",oninput:move |e|ui.change(|f|f.label=e.value())}}
                        }
                        if let Some(d)=doc && bound && !f.grouped{
                            if d.root.id==id{small{"Printable output"}
                                if !draft() && d.history.len()>1{
                                    button{id:"filter-output",class:"btn btn-sm",onclick:move |_|{
                                        filter.set("@output".into());collapsed.set(false);panel.set("History");
                                        reveal("feature-tree".into());
                                    },"Show output history"}
                                }
                            }else if selected.is_some_and(|feature|history::inactive(d,plan.as_ref().unwrap(),feature)){
                                p{role:"status",class:"text-sm","Inactive · editing this feature leaves the printable output unchanged."}
                            }
                            if !uses(&id).is_empty(){small{"Used by: "{names(d,uses(&id).into_iter().take(2))} if uses(&id).len()>2{" +{uses(&id).len()-2} more"}}}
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
                        if profile_form{
                            {profiles::controls(ui,f,features,plan.as_ref())}
                        } else if let Some(d)=doc{
                            for (i,key) in f.options.ports.iter().enumerate().filter(|_|!f.grouped){
                                {let (_,title,collection)=port(&f.kind,i);rsx!{
                                    {let stock=d.clone();rsx!{label{"{title}"
                                        select{id:"port-{i}",class:"select select-sm w-full",onchange:move |e|ui.change(|f|{
                                            f.options.ports[i]=e.value();
                                            if i==0 && f.options.cutter=="Surface hole"{holes::anchor(f,&stock);}
                                        }),
                                            option{value:"",selected:key.is_empty(),"Choose…"}
                                            for (j,feature) in operands(d){
                                                {let pattern=feature.op.role()==Role::Pattern&&!collection;let same=f.options.existing&&feature.id==id;
                                                let conflict=f.kind=="Subtract" && if i==0{f.options.ports[1..].contains(&feature.id)}else{feature.id==f.options.ports[0]};rsx!{
                                                    option{value:"{feature.id}",selected:*key==feature.id,disabled:pattern||same||conflict,
                                                        "{j+1}. {feature.label}" if pattern{" · requires one solid"} if same{" · self reference"} if conflict{" · already in use"}
                                                    }
                                                }}
                                            }
                                        }
                                    }}}
                                }}
                            }
                        }
                        if let Some(d)=doc{
                            if f.kind=="Subtract"&&!f.options.existing && f.options.cutter!="Surface hole"{
                                {let stock=d.clone();rsx!{label{"Cutter source"
                                    select{id:"cutter",class:"select select-sm w-full",value:"{f.options.cutter}",onchange:move |e|ui.change(|f|{
                                        f.options.cutter=e.value();
                                        f.options.ports.truncate(1);
                                        if f.options.cutter.is_empty(){f.options.ports.push(String::new());}
                                        f.cutter_fields();
                                        if f.options.cutter=="Surface hole"{holes::anchor(f,&stock);}
                                    }),
                                        option{value:"","Existing tools"}
                                        for kind in PRIMITIVES{option{value:"{kind}","New {kind} + placement"}}
                                        option{value:"Surface hole","Surface hole · plain, counterbore or countersink"}
                                    }
                                }}}
                                if f.options.cutter.is_empty(){
                                    if f.options.ports.iter().skip(1).any(String::is_empty){small{"Choose another solid as cutter or create one under Cutter source."}}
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
                                {holes::controls(ui,f,doc.zip(plan.as_ref()))}
                            }
                            if choice && (f.options.cutter!="Surface hole"||f.hole.advanced){
                                label{input{id:"publish",r#type:"checkbox",class:"checkbox checkbox-sm",checked:f.options.output,onchange:move |e|ui.change(|f|f.options.output=e.checked())}" Make printable output"}
                                if !f.options.output{
                                    small{"Preview and downloads keep the current output. Use Set output later to switch."}
                                }
                            }
                        }
                        if f.kind=="Revolve" {
                            small{"Enter 90deg, 180deg, 270deg or 360deg, or a formula that gives one of these angles."}
                        } else if profile_form && !f.fields.is_empty(){
                            small{"Depth: 0.1–1000 mm. Enter a length such as 6mm or a formula."}
                        }
                        if f.options.cutter=="Surface hole" && let Some(target)=features.iter().find(|t|t.id==f.options.ports[0]){
                            div{class:"drill-summary flex flex-wrap gap-1 text-xs",
                                button{class:"btn btn-sm",onclick:move |_|reveal("port-0".into()),"Target · {target.label}"}
                                button{class:"btn btn-sm",onclick:move |_|reveal("hole-bottom".into()),if f.hole.bottom{"Bottom ↑"}else{"Top ↓"}}
                                button{class:"btn btn-sm",onclick:move |_|reveal("hole-head".into()),{match f.hole.profile.as_str(){"bore"=>"Counterbore","sink"=>"Countersink",_=>"Plain"}}}
                            }
                        }
                        div{class:"dimensions-grid",
                        for (i,(key,text)) in f.fields.iter().enumerate().filter(|(_, (key,_))|holes::visible(f,key)){
                            {let unit=dimension_unit(key);
                            let linked:Vec<_>=bindings.iter().enumerate().filter(|(_,b)|bindings.get(i)==Some(*b)).map(|(j,_)|j).collect();
                            let siblings=linked.clone();
                            let value=if let Some(d)=doc{
                                d.parse_expression(&dimension_text(key,text)).and_then(|e|d.evaluate_expression(&e)).map_err(explain)
                            }else{initial.as_ref().unwrap()[i].clone()};
                            let value=match value {
                                Ok((Unit::Deg,angle)) if f.kind=="Revolve" && ![90.,180.,270.,360.].contains(&angle) =>
                                    Err(format!("{angle}° is unavailable. Use 90°, 180°, 270° or 360° and set the direction separately.")),
                                Ok((u,_)) if f.kind=="Revolve" && u!=Unit::Deg =>
                                    Err("Enter an angle in degrees, for example 90deg.".into()),
                                other=>other,
                            };
                            let invalid=!matches!(&value,Ok((u,_)) if *u==unit);
                            rsx!{
                                div{class:"dimension-row grid min-w-0 gap-1",
                                    label{{field_label(key)} input{id:"dim-{key}",class:"input input-sm w-full",list:"choices-{unit:?}",value:"{text}",aria_invalid:invalid,aria_describedby:"reading-{key}",oninput:move |e|ui.change(|f|{
                                        if let Some(field)=f.fields.get_mut(i){field.1=e.value();}
                                        if f.shared.contains(&i){
                                            for &j in &linked{if !f.options.detached.contains(&j){f.fields[j].1=e.value();}}
                                        }
                                    })}}
                                    div{id:"reading-{key}",{reading(unit,value,text)}}
                                    if let Some(d)=doc && (!f.grouped||f.hole.advanced||shared(i)){
                                        if let Some((pid,_))=bindings.get(i).copied().flatten(){
                                            small{"Uses "{d.parameters.iter().find(|p|p.id==pid).unwrap().symbol.clone()}" → "{names(d,uses(pid).into_iter().take(2))}
                                                if uses(pid).len()>2{" +{uses(pid).len()-2} more"}
                                            }
                                            if needs_scope(i){strong{role:"status","Choose which features to change"}}
                                            div{class:"dimension-scope",role:"group",aria_label:"Scope for {key}",
                                              if shared(i) {
                                                button{class:"btn btn-sm text-xs scope-option",aria_pressed:f.shared.contains(&i),
                                                    onclick:move |_|ui.change(|f|{
                                                        f.options.detached.remove(&i);
                                                        for &j in &siblings{
                                                            if !f.options.detached.contains(&j){
                                                                f.shared.insert(j);f.fields[j].1=f.fields[i].1.clone();
                                                            }
                                                        }
                                                    }),
                                                    "Change shared "{d.parameters.iter().find(|p|p.id==pid).unwrap().symbol.clone()}
                                                }
                                              }
                                              button{class:"btn btn-sm text-xs scope-option",id:"detach-{key}",aria_label:"Local copy of {key}",aria_pressed:f.options.detached.contains(&i),onclick:{
                                                let control=format!("detach-{key}");
                                                move |_|{
                                                    ui.change(|f|{
                                                        f.shared.remove(&i);
                                                        if !f.options.detached.remove(&i){f.options.detached.insert(i);}
                                                    });
                                                    reveal(control.clone());
                                                }
                                              },"Local copy"}
                                            }
                                            if !f.options.detached.contains(&i) && linked.len()>1 {
                                                {let count=linked.iter().filter(|j|!f.options.detached.contains(j)).count();
                                                rsx!{small{if count>1{"Shared by {count} dimensions here"}else{"Used once here"}}}}
                                            }
                                        }
                                    }
                                }
                            }}
                        }
                        }
                        if let Some(d)=doc{
                            if !draft(){
                                for pid in bindings.iter().flatten().map(|b|b.0).collect::<std::collections::BTreeSet<_>>().into_iter().filter(|pid|uses(pid).len()>2){
                                    details{class:"text-sm",
                                        summary{class:"cursor-pointer py-1","{names(d,[pid.to_string()])} · {uses(pid).len()} direct uses"}
                                        div{class:"flex flex-wrap gap-1",for key in uses(pid){
                                            {let label=names(d,[key.clone()]);rsx!{
                                                button{class:"btn btn-sm",title:"{key}",onclick:move |_|{
                                                    filter.set(String::new());collapsed.set(false);state.write().select(key.clone());focus_properties();
                                                },"{label}"}
                                            }}
                                        }}
                                    }
                                }
                            }
                            for unit in [Unit::Mm,Unit::Deg,Unit::Scalar]{
                                datalist{id:"choices-{unit:?}",
                                    for p in d.parameters.iter().filter(|p|plan.as_ref().unwrap().values[&p.id].0==unit){option{value:"{p.symbol}","{p.label}"}}
                                }
                            }
                        }
                        if f.kind=="Surface hole" || f.options.cutter=="Surface hole" {
                            {holes::section(f,doc.unwrap(),plan.as_ref().unwrap())}
                        }
                        if !f.grouped && (!f.fields.is_empty() || profile_form){
                            label{"Name" input{id:"part-label",class:"input input-sm w-full",value:"{f.label}",oninput:move |e|ui.change(|f|f.label=e.value())}}
                        }
                        if s.error.is_empty() && let Some(Err(error))=&first_preview{
                            small{role:"status","Draft preview unavailable: {error}"}
                        }
                    }
                }
                if !draft() && !blank() && f.grouped{
                    if let Some(cut)=drills.iter().find(|g|g.members.iter().any(|m|m.id==s.selected)).and_then(|g|g.members.last()){
                        {let result=cut.id.clone();let suppressed=!cut.suppressed;rsx!{
                            div{class:"flex flex-wrap gap-2",
                                if cut.id!=doc.unwrap().root.id{
                                    {let source=link(doc.unwrap(),&cut.id).unwrap();rsx!{button{class:"btn btn-sm",onclick:move |_|ui.edit(Edit::Root{source:source.clone()}),"Set output"}}}
                                }
                                button{class:"btn btn-sm",onclick:move |_|ui.edit(Edit::Suppress{id:result.clone(),suppressed}),if suppressed{"Suppress"}else{"Restore"}}
                            }
                            small{"Use Construction in History to edit individual tools."}
                        }}
                    }
                }else if !draft() && !blank(){
                    if let (Some(d),Some(p))=(doc,plan.as_ref()){
                        {history::navigation(ui,d,p,&id,filter,collapsed)}
                        {selection::actions(ui,d,p,selected)}
                        {finish::actions(ui,d,p)}
                    }
                    div{class:"flex flex-wrap gap-2",
                        if let Some(feature)=selected{
                            if doc.unwrap().history.len()>1 {
                                {let index=doc.unwrap().history.iter().position(|f|f.id==id).unwrap();rsx!{
                                    for (label,to) in [("Move up",index.saturating_sub(1)),("Move down",index+1)]{
                                        {let id=feature.id.clone();rsx!{
                                            button{class:"btn btn-sm",disabled:index==to||to>=doc.unwrap().history.len(),onclick:move |_|ui.edit(Edit::Reorder{id:id.clone(),index:to}),"{label}"}
                                        }}
                                    }
                                }}
                            }
                            if feature.op.role()==Role::Solid&&feature.id!=doc.unwrap().root.id{
                                {let source=link(doc.unwrap(),&id).unwrap();rsx!{button{class:"btn btn-sm",onclick:move |_|ui.edit(Edit::Root{source:source.clone()}),"Set output"}}}
                            }
                            if matches!(feature.op,Operation::Difference{..}){
                                {let id=id.clone();let suppressed=!feature.suppressed;rsx!{button{class:"btn btn-sm",onclick:move |_|ui.edit(Edit::Suppress{id:id.clone(),suppressed}),if suppressed{"Suppress"}else{"Restore"}}}}
                            }
                            if !replacements.is_empty(){
                                button{class:"btn btn-sm",onclick:move |_|{
                                    ui.change(|f|{f.options.replace=true;f.text.clear();});focus("replacement".into());
                                },"Rewire and delete…"}
                            }
                        }
                        button{class:"btn btn-sm btn-outline",disabled:is_output,aria_describedby:is_output.then_some("output-required"),
                            onclick:move |_|ui.edit(Edit::Delete{id:id.clone()}),"Delete"}
                        if is_output {
                            small{id:"output-required",
                                "A part needs an output solid. "
                                if replacements.is_empty() {"Create another solid and set it as output before deleting this one, or start a new part."}
                                else {"Choose another output or use Rewire and delete."}
                            }
                        }
                    }
                }
                if f.invalid_cell.is_none() && s.error.starts_with("param.units") && f.kind!="Parameter table" {
                    div{role:"alert",class:"bg-error text-error-content rounded-field p-2",
                        "Check the units on the highlighted dimension."
                        details{summary{class:"cursor-pointer","Details"}"{s.error}"}
                    }
                }else if f.invalid_cell.is_none() && !s.error.is_empty(){
                    p{id:"part-error",tabindex:"-1",role:"alert",class:"bg-error text-error-content rounded-field p-2 scroll-mt-16 scroll-mb-36","{s.error}"}
                    if f.options.cutter=="Surface hole" {
                        button{class:"btn btn-sm",onclick:move |_|reveal("dim-x".into()),"Review drill position · X and Y"}
                    }
                }
                if draft()||blank(){
                    if let Some(reason)=over_limit{
                        p{id:"capacity-error",class:"limit-warning",role:"status","{reason}"}
                    }
                    div{id:"review-edit",tabindex:"-1",class:"draft-actions flex flex-wrap items-center gap-2 bg-base-100",
                        if !dependencies.is_empty(){
                            details{class:"w-full text-xs",
                                summary{class:"cursor-pointer py-2","Dependent dimensions ({dependencies.len()})"}
                                for line in dependencies { p{"{line}"} }
                            }
                        }
                        if !edits.is_empty(){
                            div{class:"draft-impact w-full text-xs",aria_live:"polite",
                                for line in edits { p{"{line}"} }
                            }
                        }
                        if f.options.cutter=="Surface hole"{
                            label{class:"flex gap-2 items-start text-xs",
                                input{id:"hole-accept",r#type:"checkbox",checked:f.hole.accepted,onchange:move |e|ui.change(|f|f.hole.accepted=e.checked())}
                                "Apply an editable hole (requires M6.45 or newer). Preview first. Keep the original JSON for older readers."
                            }
                        }
                        if let Some(field)=unresolved_field{button{class:"btn btn-sm",onclick:move |_|reveal(field.clone()),"Choose shared or local"}}
                        if draft(){button{id:"part-apply",class:"btn btn-primary btn-sm",disabled:consent||unresolved||needs_profile||!pick_ready||over_limit.is_some(),onclick:move |_|ui.submit(None),
                            if blank() && f.kind=="Parameter table"{"Stage dimensions"}else if choice && f.options.output{"Apply to output"}else if choice{"Keep as construction"}else{"Apply"}
                        }}
                        button{id:"part-cancel",class:"btn btn-sm",onclick:move |_|ui.cancel(),"Cancel"}
                    }
                }
                if !blank(){
                    div{class:"inspection-tools grid gap-2",
                        if desk.library.active(){
                            button{class:"btn btn-sm",id:"assembly-snapshot",disabled:draft()||!desk.engine.can_export(),onclick:move |_|{
                                if let Ok(assembly)=cad_documents::assembly::v2::Document::snapshot((desk.design)()){
                                    desk.add(parameters::Design::new(&assembly));
                                }
                            },"New assembly from snapshot"}
                        }
                        cad_workspace::measure::Measure{measurement:desk.measurement,available:desk.engine.can_export()&&!draft()&&!isolate()&&!fine()}
                        if pending_pick.is_none() && f.input.is_none(){details{class:"inspection-display",
                            summary{class:"cursor-pointer font-semibold py-1","Preview options"}
                            label{class:"text-xs",input{id:"preview-draft",r#type:"checkbox",checked:preview(),onchange:move |e|preview.set(e.checked())}" Preview valid drafts · Apply to keep"}
                            if !draft() && can_isolate{
                                label{class:"text-xs",input{id:"isolate",r#type:"checkbox",checked:isolate(),onchange:move |e|isolate.set(e.checked())}" Isolate selection · downloads use output"}
                            }
                            label{class:"text-xs",input{id:"fine",r#type:"checkbox",checked:fine(),onchange:move |e|fine.set(e.checked())}" Fine display mesh · 0.025 mm / 0.12 rad"}
                            if box_size.is_some(){
                                label{input{r#type:"checkbox",checked:show_dimensions(),onchange:move |e|show_dimensions.set(e.checked())}" Show dimensions · select a label to edit"}
                            }
                        }}
                        if profile_form && over_limit.is_none() && s.error.is_empty() && let Some(error)=preview_error.as_deref() {
                            small{role:"status","Draft preview unavailable: {error}"}
                        }
                        if let Some((design,label))=trial && s.error.is_empty(){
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
    let cad_workspace::views::Settings { mut inspection, .. } = use_context();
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
    rsx! {small{role:"status","{label}: {probe.status()}"
        if probe.showing(&design,fine) && let Some(scene)=probe.preview(){
            {let [a,b]=scene.bounds();format!(" · Approx. {:.2} × {:.2} × {:.2} mm",b[0]-a[0],b[1]-a[1],b[2]-a[2])}
        }
    }}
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

#[derive(Clone, Copy, PartialEq)]
pub struct Author {
    enabled: bool,
    blank: Signal<bool>,
    draft: Signal<bool>,
    mounted: Signal<Option<(usize, Ui)>>,
    created: Signal<Option<(usize, String)>>,
}

pub fn use_author(enabled: bool, create: bool) -> Author {
    Author {
        enabled,
        blank: use_signal(|| enabled && create),
        draft: use_signal(|| false),
        mounted: use_signal(|| None),
        created: use_signal(|| None),
    }
}

impl Author {
    pub fn blank(self) -> bool {
        (self.blank)()
    }
    pub fn pending(self) -> bool {
        self.blank() || (self.draft)()
    }
    pub fn active(self, desk: Desk) -> bool {
        self.blank()
            || desk.application().editor(&desk.design.read().model)
                == cad_workspace::services::Editor::Solid
    }

    fn current(self) -> Option<Ui> {
        let (mount, ui) = (*self.mounted.peek())?;
        (self.active(ui.desk)
            && *ui.desk.revision_key.peek() == mount
            && !ui.desk.prepare.active()
            && !ui.desk.library.deleting())
        .then_some(ui)
    }

    pub fn key(self, event: KeyboardEvent) {
        if event.is_composing() {
            return;
        }
        let Some(mut ui) = self.current() else { return };
        if ui.drawing.peek().is_some() {
            return;
        }
        if event.key() == Key::Escape {
            // Tab can move focus to a result while the filter is still live.
            if !*ui.draft.peek() && !ui.search.peek().is_empty() {
                event.prevent_default();
                ui.search.set(String::new());
                focus("find-operation".into());
            } else if self.pending() && !event.is_auto_repeating() {
                ui.cancel();
            }
            return;
        }
        if (self.draft)() || cad_workspace::field_focused() {
            return;
        }
        if event.modifiers().is_empty() && event.key().to_string() == "/" {
            event.prevent_default();
            ui.panel.set("History");
            focus("find-operation".into());
        } else if !self.blank()
            && event
                .modifiers()
                .intersects(Modifiers::CONTROL | Modifiers::META)
            && event.key().to_string().eq_ignore_ascii_case("z")
        {
            event.prevent_default();
            let redo = event.modifiers().contains(Modifiers::SHIFT);
            let (undo_len, redo_len) = ui
                .state
                .peek()
                .session
                .as_ref()
                .map(Session::history_lengths)
                .unwrap_or_default();
            if (if redo { redo_len } else { undo_len }) > 0 {
                ui.submit(Some(if redo { Action::Redo } else { Action::Undo }));
            }
        }
    }

    pub fn dimension(self, id: u32) {
        if let Some(mut ui) = self.current()
            && !self.pending()
            && ui.desk.engine.can_export()
            && let Some(key) = ["width", "depth", "height", "diameter"].get(id as usize)
        {
            ui.panel.set("Inspector");
            focus(format!("dim-{key}"));
        }
    }

    pub fn status(self, desk: Desk) -> String {
        let status = desk.engine.status();
        if !self.active(desk) {
            return status;
        }
        if self.blank() {
            return "New part · nothing saved yet".into();
        }
        let status = if desk.engine.failure() == Some(cad_runtime::FailureKind::Modeling) {
            match status.rsplit_once(" · last valid ") {
                Some((_, revision)) => {
                    format!("Build failed · showing last valid {revision} · see Inspector")
                }
                None => "Build failed · no preview · see Inspector".into(),
            }
        } else {
            status
        };
        format!("Build: {status}")
    }
}

#[component]
pub fn NewPart(mut desk: Desk, mut author: Author, valid: bool) -> Element {
    use cad_workspace::{Icon, icon};
    rsx! {
        if author.enabled {
            button{id:"new-part",class:"btn btn-sm btn-primary",disabled:!valid,onclick:move |_|{
                if author.pending() || desk.pending() || desk.prepare.active(){return;}
                if !desk.library.active() && desk.edited_slot("solid-part") &&
                    !projects::confirm("Applying a new part replaces the solid part in this tab. Cancel to download its JSON first.") {return;}
                desk.import_id+=1;
                author.blank.set(true);
                desk.engine.set_draft(true);
            },{icon(Icon::Plus)}"New Part"}
        }
    }
}
