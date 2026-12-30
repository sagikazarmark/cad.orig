//! Editor for the approved component registry. Only accepted document
//! snapshots enter history; selections never retain topology across revisions.
use cad_assembly::{Definition, reference::Reference, v2::Occurrence};
use cad_documents::assembly::components;
use cad_documents::assembly::v2::Document;
use cad_runtime::CadEngine;
use daisy::components::button::{Button, ButtonSize};
use dioxus::{prelude::*, web::WebEventExt};
use dioxus_parameters::{
    ParameterForm,
    placement::{Placement, PlacementForm},
};
use dioxus_viewport::{Geometry, Hit};
use parameters::{Design, Parameters};
use std::rc::Rc;
use wasm_bindgen::JsCast;

mod component;
mod interaction;
mod measure;
use crate::measure::Measurement;
use interaction::{Action, Tools};
pub use interaction::{Overlay, Trial};
pub use measure::Anchors;

// Only history uses this representation. Keep the validated digest and frame
// in the design; restore the original text before exposing it to any consumer.
#[derive(Clone)]
struct Snapshot {
    design: Design,
    selected: String,
    sources: Vec<(usize, Rc<String>)>,
}

impl Snapshot {
    fn restore(mut self) -> (Design, String) {
        for (i, text) in self.sources {
            self.design.parameters["definitions"][i]["component"]["parameters"]["step"] =
                Rc::unwrap_or_clone(text).into();
        }
        (self.design, self.selected)
    }
}

#[derive(Default)]
pub struct Session {
    selected: String,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    gesture: Option<String>,
    serial: usize,
    epoch: usize,
    placing: bool,
    invalid: bool,
    action: Action,
    insertion: Option<Document>,
    handles: bool,
    local: bool,
    snap: bool,
    manual: bool,
}

impl Session {
    // The first occurrence is inspected immediately, before any explicit pick.
    fn index(&self, doc: &Document) -> usize {
        doc.instances
            .iter()
            .position(|o| o.id == self.selected)
            .unwrap_or(0)
    }

    fn capture(&self, mut design: Design, selected: String) -> Snapshot {
        let mut sources: Vec<(usize, Rc<String>)> = Vec::new();
        for (i, def) in design
            .parameters
            .get_mut("definitions")
            .and_then(|d| d.as_array_mut())
            .into_iter()
            .flatten()
            .enumerate()
        {
            let Some(step) = def.pointer_mut("/component/parameters/step") else {
                continue;
            };
            if let serde_json::Value::String(text) = step {
                let shared = sources
                    .iter()
                    .chain(
                        self.undo
                            .iter()
                            .rev()
                            .chain(self.redo.iter().rev())
                            .flat_map(|s| &s.sources),
                    )
                    .find(|(_, s)| s.as_ref() == text)
                    .map(|(_, s)| s.clone())
                    .unwrap_or_else(|| Rc::new(std::mem::take(text)));
                *step = serde_json::Value::Null;
                sources.push((i, shared));
            }
        }
        Snapshot {
            design,
            selected,
            sources,
        }
    }

    #[cfg(feature = "profile-memory")]
    fn retained(&self) -> usize {
        let mut seen = std::collections::HashSet::new();
        self.undo
            .iter()
            .chain(&self.redo)
            .flat_map(|s| &s.sources)
            .filter(|(_, s)| seen.insert(Rc::as_ptr(s)))
            .map(|(_, s)| s.len())
            .sum()
    }

    fn snapshot(&mut self, before: Snapshot, gesture: Option<String>) {
        if gesture.is_none() || gesture != self.gesture {
            if self.undo.len() == 64 {
                self.undo.remove(0);
            }
            self.undo.push(before);
        }
        self.gesture = gesture;
        self.redo.clear();
    }

    fn fresh(&mut self, doc: &Document) -> String {
        loop {
            self.serial += 1;
            let id = format!("item-{}", self.serial);
            if !doc.instances.iter().any(|i| i.id == id)
                && !doc.definitions.iter().any(|d| d.id == id)
            {
                return id;
            }
        }
    }
}

#[derive(Copy, Clone, PartialEq)]
pub struct Editor {
    pub library: crate::projects::Library,
    pub design: Signal<Design>,
    pub session: Signal<Session>,
    pub hidden: Signal<Vec<String>>,
    pub selection: Signal<Option<Hit>>,
    pub whole: Signal<bool>,
    pub engine: CadEngine,
    pub target: Signal<Option<String>>,
    pub message: Signal<String>,
    pub import_id: Signal<u64>,
    pub trial: Signal<Option<Trial>>,
    pub submitted: Signal<Option<Geometry>>,
    pub exploded: Signal<bool>,
    pub measurement: Signal<Measurement>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Workspace {
    session: Signal<Session>,
    hidden: Signal<Vec<String>>,
    pub trial: Signal<Option<Trial>>,
    submitted: Signal<Option<Geometry>>,
}

pub(crate) fn use_workspace() -> Workspace {
    Workspace {
        session: use_signal(Session::default),
        hidden: use_signal(Vec::new),
        trial: use_signal(|| None),
        submitted: use_signal(|| None),
    }
}

impl crate::projects::Desk {
    pub fn assembly(self) -> Editor {
        let Self {
            library,
            design,
            selection,
            whole,
            engine,
            target,
            message,
            import_id,
            exploded,
            measurement,
            assembly,
            ..
        } = self;
        let Workspace {
            session,
            hidden,
            trial,
            submitted,
        } = assembly;
        Editor {
            library,
            design,
            selection,
            whole,
            engine,
            target,
            message,
            import_id,
            exploded,
            measurement,
            session,
            hidden,
            trial,
            submitted,
        }
    }
}

impl Editor {
    pub fn reset(mut self) {
        let epoch = self.session.peek().epoch + 1;
        self.session.set(Session {
            epoch,
            ..Default::default()
        });
        self.hidden.set(vec![]);
        self.trial.set(None);
        self.submitted.set(None);
        self.measurement.set(Measurement::default());
        self.engine.set_draft(false);
        self.selection.set(None);
    }

    pub fn pending(self) -> bool {
        let state = self.session.read();
        state.invalid || state.placing || state.action != Action::Idle
    }

    fn doc(self) -> Document {
        parameters::decode(&self.design.peek().parameters).expect("accepted assembly")
    }

    fn select(mut self, id: String) {
        self.cancel();
        let mut state = self.session.write();
        if state.selected == id {
            return;
        }
        state.selected = id;
        state.manual = false;
        self.import_id += 1;
        state.epoch += 1;
        state.gesture = None;
        if state.placing || state.invalid {
            self.message
                .set("Unapplied edits discarded when selection changed.".into());
        }
        state.placing = false;
        state.invalid = false;
        drop(state);
        self.engine.set_draft(false);
    }

    pub fn pick(mut self, hit: Option<Hit>) {
        self.whole.set(false);
        if self.design.peek().model != Document::ID || self.busy() {
            return;
        }
        if let Some(h) = hit {
            let manifest = self.engine.manifest();
            if self.measurement.peek().active
                && self.engine.can_export()
                && !(self.exploded)()
                && manifest["revision"] == h.revision
            {
                self.measurement
                    .write()
                    .push(h.position.map(f64::from), false);
                return;
            }
            let doc = self.doc();
            if manifest["revision"] == h.revision
                && let Some(id) = manifest["instances"][h.instance.0 as usize]["id"].as_str()
                && let Some(index) = doc.instances.iter().position(|i| i.id == id)
            {
                if index != self.session.peek().index(&doc) {
                    self.select(id.into());
                }
            } else {
                self.selection.set(None);
            }
        }
    }

    fn show_accepted(mut self, design: Design, committed: bool) {
        self.submitted.set(None);
        self.measurement.set(Measurement::default());
        self.import_id += 1;
        self.selection.set(None);
        self.message.set(String::new());
        self.target.set(Some(String::new()));
        if committed {
            self.engine.commit(design.clone());
        } else {
            self.engine.generate(Some(design.clone()));
        }
        self.design.set(design);
    }

    fn history(mut self, redo: bool) {
        let (next, id) = {
            let mut s = self.session.write();
            let old = s.capture(self.design.peek().clone(), s.selected.clone());
            let Some(snapshot) = (if redo { s.redo.pop() } else { s.undo.pop() }) else {
                return;
            };
            let restored = snapshot.clone().restore();
            if let Err(e) = self.library.accept(&restored.0) {
                if redo {
                    s.redo.push(snapshot)
                } else {
                    s.undo.push(snapshot)
                }
                self.message.set(e);
                return;
            }
            if redo {
                s.undo.push(old);
            } else {
                s.redo.push(old);
            }
            s.gesture = None;
            s.epoch += 1;
            restored
        };
        self.select(id);
        self.show_accepted(next, true);
    }

    fn change(self, cmd: Change) {
        self.try_change(cmd);
    }

    fn try_change(mut self, cmd: Change) -> bool {
        if self.busy() {
            return false;
        }
        let mut doc = self.doc();
        let index = self.session.peek().index(&doc);
        let selected = doc.instances[index].clone();
        let def = doc
            .definitions
            .iter()
            .position(|d| d.id == selected.definition)
            .unwrap();
        let mut id = selected.id.clone();
        let mut gesture = None;
        let inserting = matches!(cmd, Change::Add(..) | Change::Duplicate);
        let param = matches!(cmd, Change::Parameters(_));
        let placement = matches!(cmd, Change::Apply(_));
        match cmd {
            Change::Parameters(mut draft) => {
                let invalid = components()
                    .iter()
                    .find(|c| c.id == draft.model)
                    .is_none_or(|c| c.validate(&draft).iter().any(|d| !d.warning));
                self.session.write().invalid = invalid;
                self.import_id += 1;
                self.engine.set_draft(self.pending());
                if invalid {
                    return false;
                }
                let previous = &doc.definitions[def].component;
                // Retyping 48.0 as 48 after an invalid edit is a repair, not
                // a new gesture or a new geometry key. Keep integer fields exact.
                if let Some(fields) = draft.parameters.as_object_mut() {
                    for (key, n) in fields {
                        if previous.parameters[key].is_f64()
                            && let Some(v) = n.as_f64()
                        {
                            *n = v.into();
                        }
                    }
                }
                if previous == &draft {
                    self.message.set(String::new());
                    return true;
                }
                if let Some(fields) = draft.parameters.as_object() {
                    let mut keys = fields
                        .keys()
                        .filter(|k| draft.parameters[*k] != previous.parameters[*k]);
                    if let Some(key) = keys.next()
                        && keys.next().is_none()
                    {
                        gesture = Some(key.clone());
                    }
                }
                doc.definitions[def].component = draft;
            }
            Change::Apply(p) => {
                if self.session.peek().manual
                    && doc.definitions[def].component.model == Reference::ID
                {
                    let params = &mut doc.definitions[def].component.parameters;
                    params["translation"] = serde_json::json!([p.x, p.y, p.z]);
                    params["rotation"] =
                        serde_json::json!([p.rotation_x, p.rotation_y, p.rotation]);
                } else {
                    let item = &mut doc.instances[index];
                    item.name = p.name;
                    item.translation = [p.x, p.y, p.z];
                    item.rotation = [p.rotation_x, p.rotation_y, p.rotation];
                }
            }
            Change::Replace(next) => {
                if next.instances.len() > doc.instances.len() {
                    id = next.instances.last().unwrap().id.clone();
                }
                doc = next;
            }
            Change::Add(component, name) => {
                let definition = self.session.write().fresh(&doc);
                id = self.session.write().fresh(&doc);
                doc.definitions.push(Definition {
                    id: definition.clone(),
                    reference: component.model == Reference::ID,
                    component,
                });
                doc.instances.push(Occurrence {
                    id: id.clone(),
                    definition,
                    name,
                    translation: [0., 0., 0.],
                    rotation: [0.; 3],
                    attachment: None,
                });
            }
            Change::Duplicate => {
                id = self.session.write().fresh(&doc);
                let mut copy = selected.clone();
                if copy.attachment.take().is_some() {
                    let pose = doc.resolve().unwrap()[index];
                    copy.translation = pose.translation();
                    copy.rotation = pose.degrees();
                }
                copy.id = id.clone();
                copy.name = format!("{} copy", copy.name.chars().take(59).collect::<String>());
                doc.instances.push(copy);
            }
            Change::Independent => {
                let mut copy = doc.definitions[def].clone();
                copy.id = self.session.write().fresh(&doc);
                doc.instances[index].definition = copy.id.clone();
                doc.definitions.push(copy);
            }
            Change::Reference { single } => {
                if single {
                    let mut copy = doc.definitions[def].clone();
                    copy.id = self.session.write().fresh(&doc);
                    copy.reference = !copy.reference;
                    doc.instances[index].definition = copy.id.clone();
                    doc.definitions.push(copy);
                } else {
                    doc.definitions[def].reference = !doc.definitions[def].reference;
                }
            }
            Change::Remove => {
                if doc.instances.iter().any(|o| {
                    o.attachment
                        .as_ref()
                        .is_some_and(|a| a.parent == selected.id)
                }) {
                    self.message
                        .set("Detach direct children before removing their parent.".into());
                    return false;
                }
                doc.instances.remove(index);
                doc.definitions
                    .retain(|d| doc.instances.iter().any(|i| i.definition == d.id));
                if let Some(first) = doc.instances.first() {
                    id = first.id.clone();
                }
            }
        }
        if inserting {
            if let Some(scene) = self.engine.preview() {
                let [lo, hi] = scene.bounds();
                let item = doc.instances.last_mut().unwrap();
                let step = f64::from(hi[0] - lo[0]) + 5.;
                item.translation[0] = (item.translation[0] + step).clamp(-1000., 1000.);
            }
            let mut session = self.session.write();
            session.action = Action::Insert;
            session.insertion = Some(doc);
            drop(session);
            self.engine.set_draft(true);
            crate::focus::reveal("insert-x".into());
            return true;
        }
        let next = Design::new(&doc);
        let accepted = if serde_json::to_vec_pretty(&next).unwrap().len() > cad_input::DESIGN_BYTES
        {
            Err("Edit exceeds standalone import limit".into())
        } else if let Some(error) = cad_documents::validate(&next)
            .into_iter()
            .find(|d| !d.warning)
        {
            Err(format!("{}: {}", error.path, error.message))
        } else {
            self.library.accept(&next)
        };
        if let Err(error) = accepted {
            self.message.set(error);
            if param {
                self.session.write().invalid = true;
                self.engine.set_draft(true);
            }
            return false;
        }
        if placement {
            self.session.write().placing = false;
            self.engine.set_draft(self.pending());
        }
        if next == *self.design.peek() {
            return true;
        }
        let before = self
            .session
            .peek()
            .capture(self.design.peek().clone(), selected.id);
        self.session.write().snapshot(before, gesture);
        if !param {
            self.session.write().epoch += 1;
            self.select(id);
        }
        self.show_accepted(next, !param);
        true
    }
}

enum Change {
    Parameters(Design),
    Replace(Document),
    Apply(Placement),
    Add(Design, String),
    Duplicate,
    Independent,
    Reference { single: bool },
    Remove,
}

fn history_bytes(_session: &Session) -> Option<String> {
    #[cfg(feature = "profile-memory")]
    return Some(_session.retained().to_string());
    #[cfg(not(feature = "profile-memory"))]
    None
}

#[component]
fn Insert(mut editor: Editor, probe: cad_runtime::CadEngine) -> Element {
    let mut inspection = use_context::<crate::views::Settings>().inspection;
    let mut doc = editor.session.read().insertion.clone().unwrap();
    let item = doc.instances.last_mut().unwrap();
    let name = item.name.clone();
    let mut label = use_signal(|| name.clone());
    item.name = label.read().trim().to_owned();
    let name_valid = !item.name.is_empty()
        && item.name.chars().count() <= 64
        && !item.name.chars().any(char::is_control);
    let mut coords = use_signal(|| item.translation.map(|v| format!("{v:.4}")));
    let values = coords().map(|v| v.parse::<f64>().ok().filter(|v| v.abs() <= 1000.));
    let valid = name_valid && values.iter().all(Option::is_some);
    if let [Some(x), Some(y), Some(z)] = values {
        item.translation = [x, y, z];
    }
    let design = Design::new(&doc);
    use_drop(move || {
        probe.clear_display();
        inspection.set(None);
    });
    use_effect(use_reactive((&design, &valid), move |(d, valid)| {
        inspection.set(None);
        if valid {
            probe.display(d, false);
        }
    }));
    use_effect(use_reactive(
        (&design, &valid, &name),
        move |(d, valid, name)| {
            if valid
                && probe.showing(&d, false)
                && let Some(scene) = crate::views::visible_geometry(
                    probe,
                    &[],
                    &[],
                    false,
                    Some(
                        |manifest: &serde_json::Value, bodies: &mut [preview::Body]| {
                            let added = d.parameters["instances"]
                                .as_array()
                                .unwrap()
                                .last()
                                .unwrap();
                            for body in bodies {
                                if manifest["instances"][body.instance.0 as usize]["id"]
                                    == added["id"]
                                {
                                    body.color = [0.99, 0.63, 0.14];
                                }
                            }
                        },
                    ),
                )
            {
                inspection.set(Some((scene, format!("Placement · {name}"))));
            }
        },
    ));
    let ready = valid && probe.showing(&design, false);
    let manifest = probe.manifest();
    let conflict = editor.library.conflict(&design, &manifest);
    rsx! {
        section{class:"grid gap-3",
            h2{class:"font-semibold","Place {name}"}
            p{"World position · mm. Check the amber component before adding it."}
            label{"Instance name" input{id:"insert-name",class:"input w-full",value:"{label}",aria_invalid:!name_valid,oninput:move |e|label.set(e.value())}}
            for (i,key) in ["x","y","z"].into_iter().enumerate(){
                label{{key.to_uppercase()} input{id:"insert-{key}",class:"input w-full",r#type:"number",step:"any",value:"{coords.read()[i]}",aria_invalid:values[i].is_none(),oninput:move |e|coords.write()[i]=e.value()}}
            }
            if !name_valid {p{role:"alert","Use 1–64 characters for the instance name."}}
            else if !valid {p{role:"alert","Use coordinates from −1000 to 1000 mm."}}
            else if !ready {p{role:"status","{probe.status()}"}}
            else if let Some(reason)=conflict {p{class:"limit-warning",role:"status","{reason}"}}
            else{p{role:"status","No solid overlap detected."}}
            button{id:"confirm-insert",class:"btn btn-primary",disabled:!ready,onclick:move |_|{
                if ready && probe.showing(&design,false) && editor.session.peek().action==Action::Insert {
                    editor.cancel();
                    editor.change(Change::Replace(doc.clone()));
                }
            },"Confirm placement"}
            button{class:"btn",onclick:move |_|editor.cancel(),"Cancel"}
        }
    }
}

#[component]
pub fn Inspector(desk: crate::projects::Desk) -> Element {
    let mut editor = desk.assembly();
    let probe = cad_runtime::use_cad_engine();
    let doc = editor.doc();
    let state = editor.session.read();
    let item = &doc.instances[state.index(&doc)];
    let def = doc
        .definitions
        .iter()
        .find(|d| d.id == item.definition)
        .unwrap();
    let count = doc
        .instances
        .iter()
        .filter(|i| i.definition == def.id)
        .count();
    let choices = use_hook(components);
    let spec = choices.iter().find(|s| s.id == def.component.model);
    let imported = def.component.model == Reference::ID;
    let manual = state.manual && imported;
    let epoch = state.epoch;
    let [x, y, z] = item.translation;
    let mut placement = Placement {
        name: item.name.clone(),
        x,
        y,
        z,
        rotation_x: item.rotation[0],
        rotation_y: item.rotation[1],
        rotation: item.rotation[2],
    };
    if manual {
        let frame = parameters::decode::<Reference>(&def.component.parameters).unwrap();
        [placement.x, placement.y, placement.z] = frame.translation;
        [
            placement.rotation_x,
            placement.rotation_y,
            placement.rotation,
        ] = frame.rotation;
    }
    let blocked = state.placing || state.invalid || state.action != Action::Idle;
    if state.action == Action::Insert {
        return rsx! {Insert{editor,probe}};
    }
    if state.action == Action::Component {
        return rsx! {component::EditComponent{probe,desk,occurrence:item.id.clone(),part:def.component.clone()}};
    }
    let referenced = doc
        .instances
        .iter()
        .any(|o| o.attachment.as_ref().is_some_and(|a| a.parent == item.id));
    rsx! {
        div {class:"grid gap-3",
            div {class:"flex gap-2",
                "data-undo":cfg!(feature="profile-memory").then(||state.undo.len().to_string()),
                "data-redo":cfg!(feature="profile-memory").then(||state.redo.len().to_string()),
                "data-source":history_bytes(&state),
                Button {size:ButtonSize::Sm, disabled:blocked || state.undo.is_empty(), onclick:move |_|editor.history(false), "Undo"}
                Button {size:ButtonSize::Sm, disabled:blocked || state.redo.is_empty(), onclick:move |_|editor.history(true), "Redo"}
            }
            Tools {editor}
            fieldset {disabled:blocked,class:"flex flex-wrap gap-2",
                legend {class:"mb-2 font-semibold","Add component"}
                if editor.library.active(){strong{class:"w-full","From this project · independent snapshots"}}
                for (i,(name,part)) in editor.library.snapshots(&choices.iter().map(|s|s.id).chain(["solid-part"]).collect::<Vec<_>>()).into_iter().enumerate(){
                    button{class:"btn btn-sm",id:"insert-{i}",onclick:move |_|editor.change(Change::Add(part.clone(),name.clone())),
                        "+ Snapshot {i+1} · {name}" if let Some(b)=part.parameters["bore"].as_f64(){" · bore Ø{b} mm"}}
                }
                strong{class:"w-full","New standard component"}
                for s in &choices {
                    {let d=s.defaults.clone();let name=s.name.to_string();
                    rsx!{ Button {key:"{s.id}",size:ButtonSize::Sm,"data-add":s.id,
                        onclick:move |_|editor.change(Change::Add(d.clone(),name.clone())), "+ {s.name}" }}}
                }
                label {class:"file btn btn-sm relative overflow-hidden focus-within:outline-2",
                    "+ STEP reference"
                    daisy::components::file_input::FileInput {
                        id:"reference",aria_label:"Import STEP reference",accept:".stp,.step",
                        class:"absolute inset-0 w-full h-full cursor-pointer opacity-0",
                        onchange:move |event:FormEvent|{
                            let input=event.data().as_web_event().target().unwrap().unchecked_into::<web_sys::HtmlInputElement>();
                            let Some(file)=input.files().and_then(|list|list.get(0)) else{return};
                            input.set_value("");
                            editor.import_id+=1;
                            if editor.library.local()&&!crate::projects::consent(){return;}
                            let id=(editor.import_id)();
                            spawn(async move {
                                let result=crate::files::reference(file).await;
                                if id!=(editor.import_id)() || editor.pending() {return;}
                                match result {
                                    Ok(design)=>editor.change(Change::Add(design,"STEP reference".into())),
                                    Err(message)=>editor.message.set(message),
                                }
                            });
                        }
                    }
                }
            }
            div {class:"border-t border-base-300 pt-3",
                if imported {
                    p {class:"text-xs mb-2","Embedded STEP · reference only. The manual anchor is local to this definition ({count} copies)."}
                    Button {id:"manual",size:ButtonSize::Sm,disabled:blocked,onclick:move |_|{
                        let mut s=editor.session.write();s.manual = !s.manual;s.epoch+=1;
                    }, if manual {"Edit placement"}else{"Edit manual anchor"}}
                }
                h2 {class:"font-semibold", if manual {"Manual anchor"} else if item.attachment.is_some() {"Anchor offset"} else {"World placement"} " · {item.name}"}
                fieldset {disabled:state.invalid || state.action!=Action::Idle,class:"mt-2 min-w-0",
                    for version in [epoch] {
                        PlacementForm {key:"{item.id}:{version}", value:placement.clone(),frame_only:manual,
                            ondirty:move |dirty| {
                                if editor.session.peek().epoch!=version{return;}
                                editor.import_id+=1;
                                editor.session.write().placing=dirty;
                                editor.engine.set_draft(editor.pending());
                            },
                            onapply:move |p| {
                                if editor.session.peek().epoch!=version {return false;}
                                editor.try_change(Change::Apply(p))
                            }
                        }
                    }
                }
            }
            fieldset {disabled:blocked,class:"flex flex-wrap gap-2",
                Button {size:ButtonSize::Sm, onclick:move |_|editor.change(Change::Duplicate),"Duplicate"}
                Button {size:ButtonSize::Sm, disabled:doc.instances.len()==1 || referenced, onclick:move |_|editor.change(Change::Remove),"Remove"}
                if count>1 {
                    Button {size:ButtonSize::Sm, onclick:move |_|editor.change(Change::Independent),"Make independent"}
                }
                if count>1 && !imported {
                    div{class:"scope-choice grid w-full gap-2",
                        strong{if def.reference{"Include in manufacturing"}else{"Make reference only"}}
                        p{"Reference parts are excluded from print exports."}
                        button{class:"btn btn-sm",onclick:move |_|editor.change(Change::Reference{single:true}),"This copy only · unlink"}
                        button{class:"btn btn-sm",onclick:move |_|editor.change(Change::Reference{single:false}),"All {count} linked copies"}
                    }
                } else {
                    Button {size:ButtonSize::Sm,disabled:cad_documents::assembly::reference_only(&def.component), aria_pressed:"{def.reference}",onclick:move |_|editor.change(Change::Reference{single:false}),"Reference only"}
                }
            }
            if referenced {p {class:"text-xs", "Detach children before removing this parent."}}
            if def.component.model=="solid-part"{
                fieldset{class:"grid gap-2",disabled:blocked,
                    legend{"Part snapshot · {def.id} · {count} copies"}
                    if desk.application().solid_editing() {
                        button{class:"btn btn-sm",id:"edit-component",disabled:!editor.engine.can_export()||(editor.exploded)(),onclick:move |_|{
                            if editor.pending()||editor.session.peek().epoch!=epoch{return;}
                            editor.import_id+=1;
                            editor.session.write().action=Action::Component;
                            editor.selection.set(None);
                            editor.engine.set_draft(true);
                        },"Edit component"}
                    }
                    p{class:"text-xs","Extract to edit separately. Replacement changes every copy. Detach incompatible frames first."}
                    {let part=def.component.clone();rsx!{
                        button{class:"btn btn-sm",id:"extract-part",disabled:!editor.library.active(),onclick:move |_|desk.add(part.clone()),"Extract editable copy"}
                    }}
                    {let part=def.component.clone();rsx!{
                        button{class:"btn btn-sm",onclick:move |_|{
                            let mut feedback=desk.feedback;
                            if crate::files::save_text("part.json",&serde_json::to_string_pretty(&part).unwrap()).is_err(){
                                feedback.set(String::new());
                                editor.message.set("Download failed".into());
                            } else {
                                feedback.set("Download started: part.json".into());
                            }
                        },"Download snapshot"}
                    }}
                    for (i,(name,part)) in editor.library.snapshots(&["solid-part"]).into_iter().enumerate(){
                        {let id=def.id.clone();rsx!{
                            button{class:"btn btn-sm",id:"replace-{i}",disabled:part==def.component,onclick:move |_|{
                                if editor.session.peek().epoch!=epoch || editor.pending(){return}
                                match editor.doc().replaced(&id,part.clone()){
                                    Ok(next)=>editor.change(Change::Replace(next)),
                                    Err(e)=>editor.message.set(format!("{}: {}",e[0].path,e[0].message))
                                }
                            },"Replace {count} from {i+1} · {name}"}
                        }}
                    }
                }
            }
            if let Some(spec)=spec {fieldset {class:"grid min-w-0 gap-2 border-t border-base-300 pt-3",disabled:state.placing || state.action!=Action::Idle,
                onfocusout:move |_|editor.session.write().gesture=None,
                onpointerup:move |_|editor.session.write().gesture=None,
                h2 {class:"font-semibold","{spec.name} · {def.id}"}
                if count>1 {p {class:"text-xs text-warning-content bg-warning p-2 rounded-field","Parameter changes affect all {count} copies."}}
                ParameterForm {spec:spec.clone(),value:def.component.clone(),reset_id:epoch,
                    onchange:move |draft| if editor.session.peek().epoch==epoch {editor.change(Change::Parameters(draft))}
                }
            }}
        }
    }
}

#[component]
pub fn Instances(mut editor: Editor, mesh: Option<Geometry>) -> Element {
    let doc = editor.doc();
    let manifest = editor.engine.manifest();
    let ids = &manifest["instances"];
    let selected = editor.session.read().index(&doc);
    rsx! {
        for (index, depth) in tree(&doc) {
            {
                let item=&doc.instances[index];
                let id=item.id.clone();
                let check=id.clone();
                let active=index==selected;
                let visible=!editor.hidden.read().contains(&id);
                let reference=doc.definitions.iter().any(|d|d.id==item.definition && d.reference);
                let body=mesh.as_ref().and_then(|g|g.0.bodies().iter().find(|b|ids[b.instance.0 as usize]["id"]==id));
                let hit=body.map(|b| Hit {revision:b.mesh.revision,part:b.part,instance:b.instance,
                        face:preview::FaceId(b.mesh.faces[0]),triangle:0,distance:0.,position:[0.;3]});
                rsx!{
                    div {key:"{id}",class:"part flex min-w-0 items-center",style:"margin-left:{depth.min(4)*10}px",
                        {crate::views::visibility(&item.name,visible,move |show| {
                            if show {
                                editor.hidden.write().retain(|v|v!=&check);
                            } else {
                                editor.hidden.write().push(check.clone());
                                if active {editor.selection.set(None);}
                            }
                        })}
                        Button {class:"h-auto min-w-0 flex-1 items-start flex-col gap-1 px-2 py-2 text-left whitespace-normal wrap-anywhere aria-pressed:bg-primary aria-pressed:text-primary-content",
                            "data-instance":id.clone(),aria_pressed:"{active}",
                            onclick:move |_| {
                                if !active { editor.select(id.clone()); }
                                editor.whole.set(true);
                                editor.selection.set(hit.filter(|_|visible));
                            },
                            span {
                                if let Some(b)=body { {crate::views::part_icon(b.color)} }
                                "{item.name}"
                            }
                            small {class:"font-normal text-xs","{item.definition} · {item.id}" if reference {" · reference"}}
                            if let Some(link)=&item.attachment {
                                small {class:"text-xs", "↳ {link.parent}." {dioxus_parameters::placement::anchor_label(&link.parent_anchor)}}
                            }
                        }
                    }
                }
            }
        }
    }
}

fn tree(doc: &Document) -> Vec<(usize, usize)> {
    fn walk(doc: &Document, parent: Option<&str>, depth: usize, out: &mut Vec<(usize, usize)>) {
        for (i, item) in doc.instances.iter().enumerate() {
            if item.attachment.as_ref().map(|a| a.parent.as_str()) == parent {
                out.push((i, depth));
                walk(doc, Some(&item.id), depth + 1, out);
            }
        }
    }
    let mut order = Vec::new();
    walk(doc, None, 0, &mut order);
    order
}
