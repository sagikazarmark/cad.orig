//! A modal sketch draft belongs to this editor mount. Only Finish crosses
//! the document boundary. The canvas owns projection and captured pointers.
use super::*;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/src/drawing.js")]
extern "C" {
    type DrawingView;
    #[wasm_bindgen(constructor)]
    fn new(canvas: &web_sys::HtmlElement, emit: &JsValue) -> DrawingView;
    #[wasm_bindgen(method)]
    fn update(this: &DrawingView, json: &str);
    #[wasm_bindgen(method)]
    fn dispose(this: &DrawingView);
}

struct Attached {
    dialog: web_sys::HtmlDialogElement,
    view: DrawingView,
    _emit: Closure<dyn Fn(String)>,
    cancel: Closure<dyn Fn(web_sys::Event)>,
}

impl Drop for Attached {
    fn drop(&mut self) {
        self.view.dispose();
        let _ = self
            .dialog
            .remove_event_listener_with_callback("cancel", self.cancel.as_ref().unchecked_ref());
        self.dialog.close();
    }
}

impl Ui {
    pub(super) fn open_drawing(mut self, existing: bool) {
        if *self.draft.peek() {
            return;
        }
        let mut s = self.state.write();
        let session = s.session.as_ref().filter(|_| !*self.blank.peek());
        let seed = if existing {
            session.and_then(|session| {
                session
                    .document()
                    .history
                    .iter()
                    .find(|f| f.id == s.selected)
                    .cloned()
            })
        } else if *self.blank.peek() {
            s.staged.clone()
        } else {
            None
        };
        let feature = seed.unwrap_or_else(|| {
            let id = session.map_or_else(
                || "s1".into(),
                |session| fresh(session.document(), Some(session), "s"),
            );
            Feature {
                label: format!("Sketch {}", &id[1..]),
                id,
                suppressed: false,
                op: Operation::Sketch(Sketch {
                    plane: Plane::Xy,
                    points: vec![],
                    lines: vec![],
                    circles: vec![],
                    constraints: vec![],
                    profiles: vec![],
                }),
            }
        });
        if !matches!(feature.op, Operation::Sketch(_)) {
            return;
        }
        s.error.clear();
        s.expected = self.desk.authority();
        self.desk.import_id += 1;
        self.desk.engine.set_draft(true);
        self.draft.set(true);
        self.drawing.set(Some(feature));
    }

    fn finish(mut self, draft_signal: Signal<Draft>, create_profile: bool) -> Result<(), String> {
        let draft = draft_signal.peek();
        if !draft.current(self) {
            return Err("The part changed. Cancel and reopen the sketch.".into());
        }
        let mut feature = self.drawing.peek().clone().ok_or("Sketch closed")?;
        draft.data.solution().map_err(explain)?;
        // A parameter edit can close an unnamed contour. On a committed
        // sketch, naming it without other edits requires explicit consent.
        if draft.blank || create_profile || !draft.unchanged(&feature) {
            let finished = draft.data.finished();
            if create_profile && finished.profiles.is_empty() {
                return Err("Check the contour before creating a profile.".into());
            }
            feature.op = Operation::Sketch(finished);
        }
        if draft.blank {
            let mut s = self.state.write();
            s.first_dimensions = draft.table.clone();
            s.staged = Some(feature);
            drop(s);
            self.cancel();
            return Ok(());
        }
        let s = self.state.peek();
        let id = feature.id.clone();
        let doc = s.session.as_ref().ok_or("Part closed")?.document();
        let edit = if let Some(old) = doc.history.iter().find(|f| f.id == id) {
            if old == &feature && draft.added.is_empty() {
                drop(s);
                self.cancel();
                return Ok(());
            }
            (old != &feature).then_some(Edit::Properties {
                id: id.clone(),
                op: feature.op,
            })
        } else {
            Some(Edit::Insert { feature })
        };
        let mut edits: Vec<_> = draft
            .added
            .iter()
            .cloned()
            .map(|parameter| Edit::Add { parameter })
            .collect();
        edits.extend(edit);
        drop(s);
        let stamp = draft.stamp;
        drop(draft);
        self.stage(
            Some(Action::Batch { edits }),
            Some((
                id,
                Pending {
                    draft: draft_signal,
                    stamp,
                },
            )),
        )
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pending {
    draft: Signal<Draft>,
    stamp: u64,
}

impl Pending {
    pub fn current(self, ui: Ui) -> bool {
        self.draft
            .try_peek()
            .is_ok_and(|d| d.stamp == self.stamp && d.current(ui))
    }

    pub fn reject(mut self, message: String) {
        if let Ok(mut d) = self.draft.try_write()
            && d.stamp == self.stamp
        {
            d.error = message;
            focus("draw-error".into());
        }
    }
}

struct Draft {
    expected: Authority,
    revision: u64,
    blank: bool,
    data: Drawing,
    drivers: Vec<(String, String)>,
    table: FirstDimensions,
    added: Vec<Parameter>,
    driver_history: Vec<DriverSnapshot>,
    initial_count: usize,
    dimension: String,
    impact: String,
    rule: RuleInput,
    highlight: String,
    tool: &'static str,
    construction: bool,
    selected: String,
    fields: [String; 5],
    error: String,
    stamp: u64,
    fit: u64,
}

#[derive(Clone)]
struct DriverSnapshot {
    table: FirstDimensions,
    added: Vec<Parameter>,
    drivers: Vec<(String, String)>,
}

impl Draft {
    fn start(ui: Ui) -> Self {
        let seed = ui.drawing.peek();
        let feature = seed.as_ref().unwrap();
        let Operation::Sketch(sketch) = &feature.op else {
            unreachable!()
        };
        let s = ui.state.peek();
        let blank = *ui.blank.peek();
        let mut data = Drawing::new(sketch.clone(), |id| {
            id == feature.id || (!blank && s.session.as_ref().is_some_and(|s| s.reserved(id)))
        });
        let mut drivers = vec![];
        let (parameters, values) = if let Some(session) = s.session.as_ref().filter(|_| !blank) {
            let doc = session.document();
            (doc.parameters.as_slice(), doc.compile().unwrap().values)
        } else {
            (
                s.first_dimensions.parameters(),
                s.first_dimensions.values().clone(),
            )
        };
        for p in parameters {
            if let (Unit::Mm, n) = values[&p.id] {
                drivers.push((p.id.clone(), format!("{} · {n} mm", p.symbol)));
            }
        }
        data = data.with_values(values);
        let impact = s
            .session
            .as_ref()
            .filter(|_| !blank)
            .map(|session| history::sketch_impact(session.document(), &feature.id))
            .unwrap_or_default();
        Self {
            expected: s.expected.clone(),
            revision: s.revision,
            blank,
            initial_count: data.driver_count(),
            driver_history: vec![DriverSnapshot {
                table: s.first_dimensions.clone(),
                added: vec![],
                drivers: drivers.clone(),
            }],
            data,
            drivers,
            table: s.first_dimensions.clone(),
            added: vec![],
            dimension: String::new(),
            impact,
            rule: RuleInput::default(),
            highlight: String::new(),
            tool: if sketch.points.is_empty() {
                "line"
            } else {
                "select"
            },
            construction: false,
            selected: String::new(),
            fields: ["0", "0", "20", "10", "5"].map(String::from),
            error: String::new(),
            stamp: 1,
            fit: u64::from(!sketch.points.is_empty()),
        }
    }

    fn unchanged(&self, feature: &Feature) -> bool {
        matches!(&feature.op, Operation::Sketch(s) if s == self.data.sketch())
    }

    fn current(&self, ui: Ui) -> bool {
        *ui.draft.peek()
            && *ui.blank.peek() == self.blank
            && ui.drawing.peek().is_some()
            && ui.state.peek().revision == self.revision
            && ui.desk.authority() == self.expected
            && !ui.desk.prepare.active()
            && !ui.desk.library.deleting()
    }

    fn scene(&self) -> String {
        let solved = self.data.solution().ok();
        let sketch = solved
            .as_ref()
            .map_or_else(|| self.data.sketch(), |s| &s.sketch);
        let rules = sketch
            .constraints
            .iter()
            .map(|c| {
                let (a, b) = entities(&c.rule);
                (a, b, description(&c.rule, &self.drivers))
            })
            .collect::<Vec<_>>();
        json!({"stamp":self.stamp,"fit":self.fit,"tool":self.tool,"selected":self.selected,"rules":rules,
            "groups":solved.as_ref().map(Solution::groups),"highlight":self.highlight,
            "ends":solved.as_ref().map(|s|s.open_ends().into_iter().map(|p|&p.id).collect::<Vec<_>>()).unwrap_or_default(),
            "sketch":sketch,"construction":self.construction,"closed":solved.is_some_and(|s|s.contour().is_ok())})
        .to_string()
    }

    fn select(&mut self, id: String) {
        self.selected = id;
        if self.tool == "select" {
            let solved = self.data.solution().ok();
            let sketch = solved
                .as_ref()
                .map_or_else(|| self.data.sketch(), |s| &s.sketch);
            if let Some(p) = sketch.points.iter().find(|p| p.id == self.selected) {
                self.fields[0] = p.u.to_string();
                self.fields[1] = p.v.to_string();
            } else if let Some(c) = sketch.circles.iter().find(|c| c.id == self.selected) {
                self.fields[4] = c.radius.to_string();
            }
        }
    }

    fn add(&mut self, a: [f64; 2], b: [f64; 2]) -> Result<String, String> {
        let tool = match self.tool {
            "line" => DrawTool::Line,
            "rectangle" => DrawTool::Rectangle,
            "circle" => DrawTool::Circle,
            _ => return Err("Choose a drawing tool".into()),
        };
        self.data.add(tool, a, b, self.construction)
    }

    fn numeric(&mut self) -> Result<String, String> {
        let number = |i: usize| {
            let text = self.fields[i].trim();
            text.strip_suffix("mm")
                .unwrap_or(text)
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or("Enter a number in millimeters")
        };
        if self.tool == "select" {
            if self
                .data
                .sketch()
                .circles
                .iter()
                .any(|c| c.id == self.selected)
            {
                self.data.radius(&self.selected, number(4)?)?;
            } else {
                self.data
                    .move_point(&self.selected, [number(0)?, number(1)?])?;
            }
            return Ok(self.selected.clone());
        }
        let a = [number(0)?, number(1)?];
        let first = self.data.sketch().points.is_empty();
        let id = if self.tool == "circle" {
            self.data.circle(a, number(4)?, self.construction)
        } else {
            self.add(a, [number(2)?, number(3)?])
        }?;
        if first {
            self.fit += 1;
        }
        Ok(id)
    }

    fn pointer(&mut self, event: &Value) -> Result<String, String> {
        let point = |key: &str| {
            serde_json::from_value::<[f64; 2]>(event[key].clone())
                .map_err(|_| "Invalid pointer position")
        };
        let id = event["id"].as_str().unwrap_or_default();
        match event["kind"].as_str() {
            Some("draw") => self.add(point("a")?, point("b")?),
            Some("select") => Ok(id.into()),
            Some("move") if self.tool == "select" => {
                self.data.move_point(id, point("b")?)?;
                Ok(id.into())
            }
            _ => Err(event["message"]
                .as_str()
                .unwrap_or("Interrupted gesture")
                .into()),
        }
    }

    fn change(&mut self, edit: impl FnOnce(&mut Self) -> Result<String, String>) {
        self.stamp += 1;
        self.error.clear();
        self.highlight.clear();
        match edit(self) {
            Ok(id) => self.select(id),
            Err(error) => self.error = error,
        }
    }
    fn step(&mut self, redo: bool) {
        self.change(|d| {
            d.rule = RuleInput::default();
            let before = d.data.driver_count();
            if redo {
                d.data.redo();
            } else {
                d.data.undo();
            }
            if before != d.data.driver_count() {
                let snapshot = &d.driver_history[d.data.driver_count() - d.initial_count];
                d.table.clone_from(&snapshot.table);
                d.added.clone_from(&snapshot.added);
                d.drivers.clone_from(&snapshot.drivers);
            }
            Ok(String::new())
        });
    }
    fn delete(&mut self) {
        self.change(|d| {
            d.data.delete(&d.selected)?;
            d.rule = RuleInput::default();
            Ok(String::new())
        });
    }

    fn new_dimension(&mut self, ui: Ui) -> Result<(), String> {
        self.data.solution().map_err(explain)?;
        let raw = self.dimension.trim();
        let (symbol, text) = raw
            .split_once('=')
            .map_or(("", raw), |(a, b)| (a.trim(), b.trim()));
        let text = if text.parse::<f64>().is_ok() {
            format!("{text}mm")
        } else {
            text.to_string()
        };
        let state = ui.state.peek();
        let (name, id, values) = if self.blank {
            let mut rows = self.table.rows().to_vec();
            let i = rows
                .iter()
                .position(|(a, b)| a.is_empty() && b.is_empty())
                .ok_or("All eight staged dimensions are in use.")?;
            let name = if symbol.is_empty() {
                (1..)
                    .map(|k| format!("length{k}"))
                    .find(|n| !rows.iter().any(|r| &r.0 == n))
                    .unwrap()
            } else {
                symbol.to_string()
            };
            rows[i] = (name.clone(), text);
            let table = self
                .table
                .stage(&rows, Some(self.data.sketch()))
                .map_err(|e| match e {
                    DimensionError::Symbol(_, s)
                    | DimensionError::Expression(_, s)
                    | DimensionError::Table(s) => s,
                })?;
            let id = format!("p{}", i + 1);
            if table.values()[&id].0 != Unit::Mm {
                return Err("Enter a length in mm.".into());
            }
            self.data.add_driver(id.clone(), table.values()[&id].1)?;
            self.table = table;
            (name, id, self.table.values().clone())
        } else {
            let session = state.session.as_ref().ok_or("Part closed")?;
            let mut doc = session.document().clone();
            doc.parameters.extend(self.added.clone());
            let name = if symbol.is_empty() {
                dimension_symbol(&doc, "length")
            } else {
                symbol.to_string()
            };
            let id = fresh(&doc, Some(session), "p");
            let parameter = Parameter {
                id: id.clone(),
                symbol: name.clone(),
                label: name.clone(),
                expr: doc.parse_expression(&text).map_err(explain)?,
            };
            doc.parameters.push(parameter.clone());
            let values = doc.compile().map_err(explain)?.values;
            if values[&id].0 != Unit::Mm {
                return Err("Enter a length in mm.".into());
            }
            self.data.add_driver(id.clone(), values[&id].1)?;
            self.added.push(parameter);
            (name, id, values)
        };
        self.drivers
            .push((id.clone(), format!("{name} · {} mm", values[&id].1)));
        self.driver_history
            .truncate(self.data.driver_count() - self.initial_count);
        self.driver_history.push(DriverSnapshot {
            table: self.table.clone(),
            added: self.added.clone(),
            drivers: self.drivers.clone(),
        });
        self.rule.value = id;
        self.dimension.clear();
        Ok(())
    }

    fn add_rule(&mut self) {
        self.change(|d| {
            let rule = d.rule.read()?;
            let (primary, other) = entities(&rule);
            let id = primary.to_string();
            let other = other.to_string();
            d.data.constrain(rule)?;
            d.highlight = other;
            d.tool = "select";
            Ok(id)
        });
    }
}

#[derive(Default)]
struct RuleInput {
    kind: String,
    a: String,
    b: String,
    value: String,
}

const RULES: [(&str, &str); 8] = [
    ("fixed", "Fix point"),
    ("coincident", "Coincident"),
    ("horizontal", "Horizontal"),
    ("vertical", "Vertical"),
    ("distance_u", "Distance U"),
    ("distance_v", "Distance V"),
    ("radius", "Radius"),
    ("diameter", "Diameter"),
];

impl RuleInput {
    fn kind(&self) -> &str {
        if self.kind.is_empty() {
            "fixed"
        } else {
            &self.kind
        }
    }

    fn read(&self) -> Result<Rule, String> {
        let start = self.a.clone();
        let end = self.b.clone();
        let value = self.value.clone();
        if start.is_empty() {
            return Err("Choose an entity".into());
        }
        if matches!(self.kind(), "coincident" | "distance_u" | "distance_v")
            && (end.is_empty() || start == end)
        {
            return Err("Choose two distinct points".into());
        }
        if matches!(
            self.kind(),
            "distance_u" | "distance_v" | "radius" | "diameter"
        ) && value.is_empty()
        {
            return Err("Choose a millimeter parameter".into());
        }
        Ok(match self.kind() {
            "fixed" => Rule::Fixed { point: start },
            "horizontal" => Rule::Horizontal { line: start },
            "vertical" => Rule::Vertical { line: start },
            "coincident" => Rule::Coincident { start, end },
            "distance_u" | "distance_v" => Rule::Distance {
                start,
                end,
                value,
                axis: if self.kind() == "distance_u" {
                    Direction::U
                } else {
                    Direction::V
                },
            },
            "radius" => Rule::Radius {
                circle: start,
                value,
            },
            "diameter" => Rule::Diameter {
                circle: start,
                value,
            },
            _ => return Err("Choose a constraint".into()),
        })
    }
}

fn entities(rule: &Rule) -> (&str, &str) {
    match rule {
        Rule::Fixed { point } => (point, ""),
        Rule::Coincident { start, end } | Rule::Distance { start, end, .. } => (start, end),
        Rule::Horizontal { line } | Rule::Vertical { line } => (line, ""),
        Rule::Radius { circle, .. } | Rule::Diameter { circle, .. } => (circle, ""),
    }
}

fn description(rule: &Rule, drivers: &[(String, String)]) -> String {
    let driver = |v: &String| {
        drivers
            .iter()
            .find(|(id, _)| id == v)
            .map_or(v.as_str(), |(_, s)| s.as_str())
            .to_string()
    };
    match rule {
        Rule::Fixed { point } => format!("Fixed {point}"),
        Rule::Coincident { start, end } => format!("Coincident {start}, {end}"),
        Rule::Horizontal { line } => format!("Horizontal {line}"),
        Rule::Vertical { line } => format!("Vertical {line}"),
        Rule::Distance {
            start,
            end,
            axis,
            value,
        } => format!("{axis:?} {start} → {end} = {}", driver(value)),
        Rule::Radius { circle, value } => format!("R {circle} = {}", driver(value)),
        Rule::Diameter { circle, value } => format!("Ø {circle} = {}", driver(value)),
    }
}

fn constraints(
    ui: Ui,
    mut draft: Signal<Draft>,
    solved: Option<&Solution>,
    axes: [&str; 3],
) -> Element {
    let d = draft.read();
    let sketch = solved.map_or_else(|| d.data.sketch(), |s| &s.sketch);
    let kind = d.rule.kind();
    let pair = matches!(kind, "coincident" | "distance_u" | "distance_v");
    let dimension = matches!(kind, "distance_u" | "distance_v" | "radius" | "diameter");
    let choices: Vec<_> = match kind {
        "horizontal" | "vertical" => sketch
            .lines
            .iter()
            .map(|l| (&l.id, format!("{} · {} → {}", l.id, l.start, l.end)))
            .collect(),
        "radius" | "diameter" => sketch
            .circles
            .iter()
            .map(|c| (&c.id, format!("{} · R {}", c.id, c.radius)))
            .collect(),
        _ => sketch
            .points
            .iter()
            .map(|p| (&p.id, format!("{} · {}, {}", p.id, p.u, p.v)))
            .collect(),
    };
    rsx! {
        section{class:"drawing-rules",aria_label:"Constraints",
            h3{class:"font-semibold","Constraints"}
            if solved.is_some() {
                select{id:"rule-kind",class:"select select-sm",aria_label:"Constraint type",value:kind,
                    onchange:move |e|draft.write().rule=RuleInput{kind:e.value(),..Default::default()},
                    for (key,name) in RULES {
                        option{value:key,selected:key==kind,"{name}"}
                    }
                }
                if dimension && pair {
                    p{"End minus start · U = {axes[0]}, V = {axes[1]}"}
                }
                select{id:"rule-a",class:"select select-sm",aria_label:"First entity",value:"{d.rule.a}",
                    onchange:move |e|draft.write().rule.a=e.value(),
                    option{value:"",selected:d.rule.a.is_empty(),
                        {match kind {"horizontal"|"vertical"=>"Choose line","radius"|"diameter"=>"Choose circle",_ if pair=>"Start point",_=>"Choose point"}}
                    }
                    for (id,label) in choices {
                        option{value:"{id}",selected:id==&d.rule.a,"{label}"}
                    }
                }
                if pair {
                    select{id:"rule-b",class:"select select-sm",aria_label:"End point",value:"{d.rule.b}",
                        onchange:move |e|draft.write().rule.b=e.value(),
                        option{value:"",selected:d.rule.b.is_empty(),"End point"}
                        for p in &sketch.points {
                            option{value:"{p.id}",selected:p.id==d.rule.b,"{p.id} · {p.u}, {p.v}"}
                        }
                    }
                }
                if dimension {
                    select{id:"rule-value",class:"select select-sm",aria_label:"Driving parameter",value:"{d.rule.value}",
                        onchange:move |e|draft.write().rule.value=e.value(),
                        option{value:"",selected:d.rule.value.is_empty(),"Choose parameter"}
                        for (id,label) in &d.drivers {
                            option{value:"{id}",selected:id==&d.rule.value,"{label}"}
                        }
                    }
                    label{"New dimension · mm"
                        input{id:"inline-dimension",class:"input input-sm w-full",placeholder:"30 or width = 30mm",value:"{d.dimension}",oninput:move |e|draft.write().dimension=e.value()}
                    }
                    button{id:"create-dimension",class:"btn btn-sm",disabled:d.dimension.trim().is_empty(),onclick:move |_|{
                        let mut d=draft.write();
                        d.stamp+=1;
                        d.error=d.new_dimension(ui).err().unwrap_or_default();
                    },"Create and select dimension"}
                    small{"Finish keeps new dimensions. Cancel discards them."}
                }
                button{id:"rule-add",class:"btn btn-sm btn-outline",disabled:d.rule.read().is_err(),onclick:move |_|draft.write().add_rule(),"Add constraint"}
            }
            for c in &sketch.constraints {
                {
                    let id = c.id.clone();
                    let (first,second)=entities(&c.rule);
                    let (a,b)=(first.to_string(),second.to_string());
                    let redundant=solved.is_some_and(|s|s.redundant.contains(&id));
                    rsx!{
                        div{key:"{id}",class:"rule-item",
                            button{id:"rule-pick-{id}",class:"rule-pick",onclick:move |_|draft.write().change(|d|{
                                d.tool="select";d.highlight=b.clone();Ok(a.clone())
                            }),
                                strong{"{id} "} {description(&c.rule,&d.drivers)}
                                if redundant {span{" · Redundant"}}
                            }
                            button{id:"rule-remove-{id}",class:"btn btn-sm",aria_label:"Remove {id}",onclick:move |_|draft.write().change(|d|{
                                d.data.remove_constraint(&id)?;Ok(String::new())
                            }),"Remove"}
                        }
                    }
                }
            }
        }
    }
}

fn leave_sketch(ui: Ui, mut draft: Signal<Draft>, escape: bool) {
    if ui.checking.peek().is_some() {
        return;
    }
    if escape && draft.peek().tool != "select" {
        draft.write().change(|d| {
            d.tool = "select";
            Ok(String::new())
        });
        return;
    }
    if draft.peek().data.history_lengths().0 == 0
        || web_sys::window().is_some_and(|w| w.confirm_with_message(
            "Discard these sketch changes? You won’t be able to undo this. Choose Cancel to keep drawing."
        ).unwrap_or(false))
    {
        ui.cancel();
    }
}

fn use_canvas(ui: Ui, mut draft: Signal<Draft>) {
    let mut attached = use_signal(|| None::<Attached>);
    let send = use_callback(move |text: String| {
        if let Ok(event) = serde_json::from_str::<Value>(&text)
            && ui.checking.peek().is_none()
            && event["stamp"].as_u64() == Some(draft.peek().stamp)
            && draft.peek().current(ui)
        {
            draft.write().change(|d| d.pointer(&event));
        }
    });
    let dismiss = use_callback(move |()| leave_sketch(ui, draft, true));
    use_effect(move || {
        if attached.peek().is_none() {
            let Some(dialog) =
                element("drawing").and_then(|d| d.dyn_into::<web_sys::HtmlDialogElement>().ok())
            else {
                return;
            };
            let Some(canvas) = element("drawing-plane") else {
                return;
            };
            if dialog.show_modal().is_err() {
                ui.cancel();
                return;
            }
            let cancel = Closure::<dyn Fn(web_sys::Event)>::new(move |e: web_sys::Event| {
                e.prevent_default();
                dismiss.call(());
            });
            dialog
                .add_event_listener_with_callback("cancel", cancel.as_ref().unchecked_ref())
                .unwrap();
            let emit = Closure::<dyn Fn(String)>::new(move |s| send.call(s));
            let view = DrawingView::new(&canvas, emit.as_ref());
            attached.set(Some(Attached {
                dialog,
                view,
                _emit: emit,
                cancel,
            }));
            let _ = canvas.focus();
        }
        attached
            .peek()
            .as_ref()
            .unwrap()
            .view
            .update(&draft.read().scene());
    });
}

const TOOLS: [(&str, &str, &str); 5] = [
    ("select", "Select", "M5 3l14 10-7 1-3 7z"),
    ("line", "Line", "M4 20L20 4M3 19h2v2H3zM19 3h2v2h-2z"),
    ("rectangle", "Rectangle", "M3 5h18v14H3z"),
    (
        "circle",
        "Circle",
        "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M11 12h2",
    ),
    (
        "pan",
        "Pan",
        "M12 2v20M2 12h20M9 5l3-3 3 3M5 9l-3 3 3 3M19 9l3 3-3 3M9 19l3 3 3-3",
    ),
];

#[component]
pub(super) fn Editor(ui: Ui) -> Element {
    let mut draft = use_signal(move || Draft::start(ui));
    use_canvas(ui, draft);
    let d = draft.read();
    let solved = d.data.solution();
    let sketch = solved
        .as_ref()
        .map_or_else(|_| d.data.sketch(), |s| &s.sketch);
    let empty = sketch.points.is_empty();
    let (status, summary) = match &solved {
        Ok(_) if empty => ("empty", "Empty sketch · draw a shape to begin".to_owned()),
        Ok(s) => {
            let n = s.redundant.len();
            let free = match s.freedom {
                0 => "Fully constrained".to_string(),
                1 => "1 degree of freedom".to_string(),
                count => format!("{count} degrees of freedom"),
            };
            if n == 0 {
                ("solved", free)
            } else {
                ("redundant", format!("{free} · {n} redundant"))
            }
        }
        Err(e) => (
            e.code.as_str(),
            format!("{} Remove a rule or undo.", e.message),
        ),
    };
    let plane = match sketch.plane {
        Plane::Xy => "xy",
        Plane::Xz => "xz",
        Plane::Yz => "yz",
    };
    let axes = match sketch.plane {
        Plane::Xy => ["X", "Y", "+Z"],
        Plane::Xz => ["X", "Z", "−Y"],
        Plane::Yz => ["Y", "Z", "+X"],
    };
    let (undo, redo) = d.data.history_lengths();
    let (code, message) = match solved
        .as_ref()
        .map_err(Clone::clone)
        .and_then(Solution::contour)
    {
        _ if solved.is_err() => (
            "pending".into(),
            "Resolve the constraints to check closure.".into(),
        ),
        Ok(edges) => {
            let mut solution = solved.as_ref().unwrap().clone();
            solution.sketch.profiles = vec![Profile {
                id: "boundary".into(),
                edges: edges.clone(),
            }];
            let info = match solution.extrusion_size("boundary") {
                Ok([w, h]) => format!("Closed contour · Extrude {w:.2} × {h:.2} mm. {}",if edges.len()==1{"Boss or pocket needs a rectangular extrusion on this plane."}else{"Boss and pocket require a circle."}),
                Err(_) if edges.len() == 6 && sketch.plane == Plane::Xz => {
                    match solution.revolve_profile("boundary"){
                        Ok(())=>"Closed · Ready to revolve. Extrude unavailable.".into(),
                        Err(e)=>format!("Closed · Revolve: {} Extrude unavailable.",e.message),
                    }
                }
                Err(_) if edges.len()==6=>"Closed · Revolve needs an XZ sketch and a +Z construction axis at X = 0. Extrude unavailable.".into(),
                Err(_) if edges.len() == 4 => {
                    "Closed · For Extrude, align each edge with Horizontal or Vertical.".into()
                }
                Err(_) => "Closed · Extrude requires a circle or axis-aligned rectangle.".into(),
            };
            ("closed".into(), info)
        }
        Err(e) if e.code == "contour.open" => (
            e.code,
            "Open contour · connect the circled endpoints to make a profile.".into(),
        ),
        Err(e) => (e.code, e.message),
    };
    let ends = solved
        .as_ref()
        .ok()
        .map(|s| s.open_ends())
        .unwrap_or_default();
    let can_name = !d.blank
        && code == "closed"
        && sketch.profiles.is_empty()
        && ui.drawing.peek().as_ref().is_some_and(|f| d.unchanged(f));
    let mut finish = move |create_profile| {
        if let Err(e) = ui.finish(draft, create_profile) {
            draft.write().error = e;
            focus("draw-error".into());
        }
    };
    let picking = d.tool == "select";
    let adding = !picking && d.tool != "pan";
    let point = picking && sketch.points.iter().any(|p| p.id == d.selected);
    let radius = picking && sketch.circles.iter().any(|p| p.id == d.selected);
    let free = solved
        .as_ref()
        .ok()
        .and_then(|s| s.free.get(&d.selected))
        .copied()
        .unwrap_or_default();
    let fields: &[usize] = match d.tool {
        "line" | "rectangle" => &[0, 1, 2, 3],
        "circle" => &[0, 1, 4],
        _ if point => &[0, 1],
        _ if radius => &[4],
        _ => &[],
    };
    let tip = match d.tool {
        "line" => "Drag between endpoints. Snap to a point to join lines.",
        "rectangle" => "Drag between opposite corners.",
        "circle" => "Drag from the center to the rim.",
        "pan" => "Drag to pan. Scroll to zoom around the pointer.",
        _ => "Pick an edge or drag a point. Use the list for overlapping items.",
    };
    rsx! {
        dialog {id:"drawing",aria_label:"Edit sketch",
            onkeydown:move |e| {
                e.stop_propagation();
                if e.is_composing(){return;}
                let command=e.modifiers().intersects(Modifiers::CONTROL|Modifiers::META);
                let key=e.key().to_string().to_ascii_lowercase();
                if command && key=="s" {
                    e.prevent_default();
                }else if e.key()==Key::Escape {
                    e.prevent_default();
                    if !e.is_auto_repeating(){leave_sketch(ui,draft,true);}
                }else if !cad_workspace::field_focused() || element("draw-selection").is_some_and(|el|el.matches(":focus").unwrap_or(false)){
                    if command && (key=="z"||key=="y"){
                        e.prevent_default();
                        draft.write().step(key=="y"||e.modifiers().contains(Modifiers::SHIFT));
                    }else if e.key()==Key::Delete && !draft.peek().selected.is_empty(){
                        e.prevent_default();
                        draft.write().delete();
                    }
                }
            },
            div{class:"drawing-bar",
                h2{class:"panel-title","Sketch"}
                select{id:"sketch-plane",class:"select select-sm",aria_label:"Datum plane",value:plane,
                    onchange:move |e|draft.write().change(|d|{
                        d.data.set_plane(match e.value().as_str(){
                            "xz"=>Plane::Xz,"yz"=>Plane::Yz,_=>Plane::Xy
                        })?;
                        Ok(String::new())
                    }),
                    for p in ["xy","xz","yz"]{option{value:p,selected:p==plane,{p.to_ascii_uppercase()}}}
                }
                span{class:"drawing-normal","Normal {axes[2]}"}
                button{id:"draw-cancel",class:"btn btn-sm ml-auto",onclick:move |_|leave_sketch(ui,draft,false),"Cancel"}
                button{id:"draw-finish",disabled:empty||solved.is_err(),class:"btn btn-sm btn-primary",onclick:move |_|finish(false),"Finish sketch"}
            }
            div{class:"drawing-tools",role:"group",aria_label:"Sketch tools",
                for (id,label,path) in TOOLS {
                    button{id:"draw-{id}",class:"btn btn-sm",aria_pressed:d.tool==id,
                        onclick:move |_|draft.write().change(|d|{
                            d.tool=id;
                            Ok(d.selected.clone())
                        }),
                        svg{class:"tool-icon",view_box:"0 0 24 24",stroke:"currentColor",stroke_width:"1.8",fill:"none","aria-hidden":"true",path{d:path}}
                        "{label}"
                    }
                }
                button{id:"draw-fit",class:"btn btn-sm",onclick:move |_|{
                    let mut d=draft.write();d.stamp+=1;d.fit+=1;
                },"Fit"}
                button{id:"draw-undo",class:"btn btn-sm",disabled:undo==0,onclick:move |_|draft.write().step(false),"Undo"}
                button{id:"draw-redo",class:"btn btn-sm",disabled:redo==0,onclick:move |_|draft.write().step(true),"Redo"}
            }
            div{class:"drawing-view",
                canvas{id:"drawing-plane",tabindex:"0",aria_label:"Sketch plane in millimeters. Use arrow keys to pan and plus or minus to zoom."}
                span{id:"draw-readout"}
            }
            div{class:"drawing-properties",
                if can_name {
                    p{"This closed contour has no profile. Create one to use it in a solid operation."}
                    button{id:"draw-create-profile",class:"btn btn-sm btn-outline h-auto py-1",onclick:move |_|finish(true),"Create profile and finish"}
                }
                h3{class:"font-semibold","{axes[0]} / {axes[1]} · millimeters"}
                p{"{tip}"}
                if (point && !free.iter().all(|v|*v)) || (radius && !free[0]) {
                    p{"Locked values follow constraints. Change the driving parameter or remove the constraint."}
                    for rule in &sketch.constraints {
                        {let (a,b)=entities(&rule.rule);let id=format!("rule-pick-{}",rule.id);
                        rsx!{if a==d.selected || b==d.selected {
                            button{class:"btn btn-sm h-auto py-2",onclick:move |_|cad_workspace::focus::reveal(id.clone()),
                                "Show " {description(&rule.rule,&d.drivers)}
                            }
                        }}}
                    }
                }
                if adding {
                    label{class:"flex items-center gap-2",
                        input{id:"draw-construction",r#type:"checkbox",checked:d.construction,onchange:move |e|{
                            let mut d=draft.write();d.stamp+=1;d.construction=e.checked();
                        }}
                        "Construction geometry"
                    }
                }
                if !fields.is_empty(){
                    div{class:"drawing-values",
                        for &i in fields {
                            label{key:"{i}",
                                {match i{
                                    4=>"Radius".into(),
                                    2|3=>format!("End {}",axes[i-2]),
                                    _ if point=>axes[i].into(),
                                    _ if d.tool=="circle"=>format!("Center {}",axes[i]),
                                    _=>format!("Start {}",axes[i]),
                                }}
                                input{id:["draw-u","draw-v","draw-u2","draw-v2","draw-radius"][i],class:"input input-sm w-full",value:"{d.fields[i]}",
                                    readonly:(point && !free[i.min(1)]) || (radius && !free[0]),
                                    oninput:move |e|{draft.write().fields[i]=e.value();},
                                    onkeydown:move |e|{
                                        if !e.is_composing() && e.key()==Key::Enter{
                                            e.prevent_default();draft.write().change(Draft::numeric);
                                        }
                                    }
                                }
                            }
                        }
                        button{id:"draw-add",disabled:solved.is_err() || (picking && !free.contains(&true)),class:"btn btn-sm btn-outline",onclick:move |_|draft.write().change(Draft::numeric),
                            if adding {"Add {d.tool}"}else if point{"Move point"}else{"Set radius"}
                        }
                    }
                }
                div{class:"drawing-selection",
                    select{id:"draw-selection",class:"select select-sm",aria_label:"Selected entity",value:"{d.selected}",
                        onchange:move |e|draft.write().change(|d|{d.tool="select";Ok(e.value())}),
                        option{value:"","Select entity"}
                        for l in &sketch.lines{option{value:"{l.id}",selected:l.id==d.selected,"Line {l.id} · {l.start} → {l.end}"}}
                        for c in &sketch.circles{option{value:"{c.id}",selected:c.id==d.selected,"Circle {c.id} · R {c.radius}"}}
                        for p in &sketch.points{option{value:"{p.id}",selected:p.id==d.selected,"Point {p.id} · {p.u}, {p.v}"}}
                    }
                    button{id:"draw-delete",class:"btn btn-sm",disabled:d.selected.is_empty(),onclick:move |_|draft.write().delete(),"Delete"}
                }
                if d.blank {p{"This sketch stays in the tab until you add the first solid."}}
                if !d.impact.is_empty(){p{id:"draw-impact","Affects: {d.impact}"}}
                if !d.error.is_empty(){p{id:"draw-error",tabindex:"-1",role:"alert","{d.error}"}}
                if code=="contour.open"{
                    div{class:"grid gap-1",
                        for point in &ends{
                            {let id=point.id.clone();rsx!{
                                button{class:"btn btn-sm",onclick:move |_|draft.write().change(|d|{d.tool="select";Ok(id.clone())}),
                                    "Endpoint · {axes[0]} {point.u:.2}, {axes[1]} {point.v:.2}"}
                            }}
                        }
                        if let [a,b]=ends.as_slice() && sketch.lines.iter().filter(|l|!l.construction).count()>=2{
                            {let a=[a.u,a.v];let b=[b.u,b.v];rsx!{
                                button{id:"join-ends",class:"btn btn-sm",onclick:move |_|draft.write().change(|d|{
                                    d.tool="select";d.data.add(DrawTool::Line,a,b,false)
                                }),"Join endpoints with line"}
                            }}
                        }
                    }
                }
                if code=="closed" && message.contains("align each"){
                    for l in sketch.lines.iter().filter(|l|!l.construction){
                        {let a=sketch.points.iter().find(|p|p.id==l.start).unwrap();
                        let b=sketch.points.iter().find(|p|p.id==l.end).unwrap();
                        let line=l.id.clone();
                        let kind=if (a.u-b.u).abs()>(a.v-b.v).abs(){"horizontal"}else{"vertical"};
                        rsx!{if a.u!=b.u && a.v!=b.v{
                            button{class:"btn btn-sm",onclick:move |_|draft.write().change(|d|{
                                d.tool="select";d.rule=RuleInput{kind:kind.into(),a:line.clone(),..Default::default()};Ok(line.clone())
                            }),"Select slanted {l.id} · {kind}"}
                        }}}
                    }
                }
                {constraints(ui,draft,solved.as_ref().ok(),axes)}
            }
            div{class:"drawing-status",role:"status",
                div{id:"draw-solve","data-code":"{status}","data-freedom":solved.as_ref().ok().map(|s|s.freedom.to_string()),"{summary}"}
                div{id:"draw-contour","data-code":"{code}",
                    "{message}"
                    if solved.is_ok() && code!="closed" && code!="contour.empty" {" You can finish and edit this sketch later."}
                }
            }
        }
    }
}
