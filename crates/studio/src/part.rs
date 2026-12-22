//! All editor-only state lives for one keyed mount. No history in the Design.
use crate::projects::{self, Desk};
use dioxus::prelude::*;
use generators::solid_part::{Action,editing::*, *};
use wasm_bindgen::{JsCast, closure::Closure};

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
fn focus(id: String) {
    let cb = Closure::once_into_js(move || {
        if let Some(b) = element(&id) {
            let _ = b.focus();
        }
    });
    let _ = web_sys::window()
        .unwrap()
        .request_animation_frame(cb.unchecked_ref());
}

const PRIMITIVES: [&str; 3] = ["Box", "Rounded box", "Cylinder"];

#[derive(Default, Clone)]
struct Form {
    kind: String,
    label: String,
    symbol: String,
    text: String,
    fields: Vec<(String, String)>,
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
            _ => &[],
        };
        Self {
            kind: kind.into(),
            label: kind.into(),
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
        Self {
            kind: "Feature".into(),
            label: f.label.clone(),
            ..Default::default()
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

    fn apply(&mut self, desk: Desk, blank: bool, action: Option<Action>) -> Result<(), String> {
        let mut next = self.selected.clone();
        let mut edits = vec![];
        let mut first = None;
        if action.is_none() {
            let f = &self.form;
            if f.kind == "Parameter" {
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
            } else if f.kind == "Feature" {
                edits.push(Edit::Rename {
                    id: next.clone(),
                    label: f.label.clone(),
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
                for (key, value) in &f.fields {
                    let expr = doc.parse_expression(value).map_err(explain)?;
                    if let Expr::Ref { id } = expr {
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
                    let id = fresh(&doc, if blank { None } else { self.session.as_ref() }, "p");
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
                let op = match f.kind.as_str() {
                    "Box" => Operation::Box {
                        width: ids[0].clone(),
                        depth: ids[1].clone(),
                        height: ids[2].clone(),
                    },
                    "Rounded box" => Operation::RoundedBox {
                        width: ids[0].clone(),
                        depth: ids[1].clone(),
                        height: ids[2].clone(),
                        radius: ids[3].clone(),
                    },
                    "Cylinder" => Operation::Cylinder {
                        diameter: ids[0].clone(),
                        height: ids[1].clone(),
                    },
                    _ => return Err("Choose a primitive".into()),
                };
                next = fresh(&doc, if blank { None } else { self.session.as_ref() }, "f");
                let feature = Feature {
                    id: next.clone(),
                    label: f.label.clone(),
                    op,
                    suppressed: false,
                };
                if blank {
                    doc.root.id = next.clone();
                    doc.history.push(feature);
                    first = Some(doc);
                } else {
                    edits.push(Edit::Insert { feature });
                }
            }
        }
        let cmd = Command {
            expected_revision: self.revision,
            action: action.unwrap_or(Action::Batch { edits }),
        };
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
        self.notice = format!(
            "r{} · affected: {}",
            a.session.revision(),
            a.affected.into_iter().collect::<Vec<_>>().join(", ")
        );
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
}

impl Ui {
    fn change(mut self, edit: impl FnOnce(&mut Form)) {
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
        let blank=*self.blank.peek();
        match s.apply(self.desk, blank, action) {
            Ok(()) => {
                self.draft.set(false);
                self.blank.set(false);
                focus(format!("row-{}", s.selected));
            }
            Err(error) => s.error = error,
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
        focus(format!("row-{}", s.selected));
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
    let ui = Ui {
        state,
        desk,
        blank,
        draft,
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
    rsx! {
        aside{class:"inputs border-r border-base-300 p-4",aria_label:"History and parameters",
            "data-command":if debug{s.receipt.as_str()}else{""},"data-revision":"{s.revision}","data-undo":"{undo}","data-redo":"{redo}",
            h2{class:"font-semibold text-lg",if blank(){"First solid"}else{"Part history"}}
            fieldset{class:"flex flex-wrap gap-1 my-3",disabled:draft(),
                for kind in PRIMITIVES{
                    button{class:"btn btn-sm",onclick:move |_|{
                        ui.change(|f|*f=Form::new(kind));
                        focus("part-label".into());
                    },"{kind}"}
                }
            }
            if let Some(doc)=doc{
                div{class:"flex gap-2 my-2",
                    button{id:"part-undo",class:"btn btn-sm",disabled:draft()||undo==0,onclick:move |_|ui.submit(Some(Action::Undo)),"Undo"}
                    button{id:"part-redo",class:"btn btn-sm",disabled:draft()||redo==0,onclick:move |_|ui.submit(Some(Action::Redo)),"Redo"}
                }
                fieldset{disabled:draft(),
                    for feature in &doc.history{
                        {let id=feature.id.clone();rsx!{
                            button{key:"{id}",id:"row-{id}",class:"part-row",aria_pressed:"{s.selected==id}",onclick:move |_|state.write().select(id.clone()),
                                "{feature.label}" if doc.root.id==feature.id{" · Output"}
                            }
                        }}
                    }
                    h3{class:"mt-4 mb-2 font-semibold","Parameters"}
                    for p in &doc.parameters{
                        {let id=p.id.clone();let display=doc.display_expression(&p.expr).unwrap();rsx!{
                            button{key:"{id}",id:"row-{id}",class:"part-row",aria_pressed:"{s.selected==id}",onclick:move |_|state.write().select(id.clone()),
                                "{p.label} · {p.symbol} = {display}"
                            }
                        }}
                    }
                }
            }
        }
        aside{class:"output border-l border-base-300 p-4",aria_label:"Inspector and export",
            section{class:"grid min-w-0 gap-2 wrap-anywhere",onkeydown:move |e|{
                if e.key()==Key::Enter && !e.is_composing() && draft() && web_sys::window().unwrap().document().unwrap().active_element().is_some_and(|e|e.tag_name()=="INPUT"){
                    e.prevent_default();ui.submit(None);
                }
            },
                h2{class:"font-semibold text-lg","Inspector"}
                if !blank()||draft(){
                    div{key:"{s.reset}",class:"grid gap-2 min-w-0",
                        strong{"{f.kind}"}
                        label{"Name" input{id:"part-label",class:"input input-sm w-full",value:"{f.label}",oninput:move |e|ui.change(|f|f.label=e.value())}}
                        if f.kind=="Parameter"{
                            label{"Symbol" input{id:"part-symbol",class:"input input-sm w-full",value:"{f.symbol}",oninput:move |e|ui.change(|f|f.symbol=e.value())}}
                            label{"Expression" input{id:"part-text",class:"input input-sm w-full",value:"{f.text}",oninput:move |e|ui.change(|f|f.text=e.value())}}
                            if let Some(d)=doc{
                                {match d.parse_expression(&f.text).and_then(|e|d.evaluate_expression(&e)){
                                    Ok((unit,value))=>rsx!{p{"= {value} {unit:?}"}},
                                    Err(e)=>rsx!{p{role:"alert",class:"text-error",{explain(e)}}}
                                }}
                            }
                        }
                        for (i,(key,text)) in f.fields.iter().enumerate(){
                            label{"{key}" input{id:"dim-{key}",class:"input input-sm w-full",value:"{text}",oninput:move |e|ui.change(|f|f.fields[i].1=e.value())}}
                        }
                    }
                }
                if !s.error.is_empty(){p{role:"alert",class:"text-error","{s.error}"}}
                if draft()||blank(){
                    if draft(){button{id:"part-apply",class:"btn btn-primary btn-sm",onclick:move |_|ui.submit(None),"Apply"}}
                    button{id:"part-cancel",class:"btn btn-sm",onclick:move |_|ui.cancel(),"Cancel"}
                }
                p{role:"status",class:"text-xs","{s.notice}"}
                if !(desk.editor.message)().is_empty(){p{role:"alert","{desk.editor.message}"}}
            }
            {children}
        }
    }
}
