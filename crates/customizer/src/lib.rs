//! Configuration UI and family-specific presentation. Layout drafts and
//! history are independent of editable assembly and solid sessions.
mod layout;
mod library;
use cad_runtime::ExportFormat;
use cad_workspace::{Icon, assembly, files, focus, icon, projects::Desk, services::Intent, shell};
use dioxus::prelude::*;
use dioxus_parameters::ParameterForm;
use dioxus_viewport::Hit;
use generators::gridfinity::{Baseplate, Bin};
use layout::{Custom, custom};
use parameters::{Design, Diagnostic, Parameters, Spec};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
pub struct Customizer {
    first_visit: Signal<bool>,
    creating: Signal<bool>,
    missing: Signal<Option<String>>,
    session: Signal<layout::Session>,
}

pub fn use_customizer() -> Customizer {
    let missing = use_signal(|| {
        cad_workspace::query()
            .get("model")
            .filter(|id| cad_documents::family(id).is_none())
            .map(|id| id.chars().take(100).collect())
    });
    Customizer {
        first_visit: use_signal(|| !cad_workspace::query().has("model")),
        creating: use_signal(|| !cad_workspace::query().has("model") || missing.peek().is_some()),
        missing,
        session: use_signal(Default::default),
    }
}

impl Customizer {
    pub fn choosing(self) -> bool {
        (self.creating)()
    }
    pub fn reset(mut self) {
        self.close_menu();
        self.session.set(Default::default());
    }

    fn editor(self, desk: Desk) -> layout::Editor {
        layout::Editor {
            desk,
            session: self.session,
        }
    }

    pub fn close_menu(mut self) {
        self.first_visit.set(false);
        self.creating.set(false);
        self.missing.set(None);
    }

    pub fn key(self, desk: Desk, event: KeyboardEvent) {
        if event.is_composing() {
            return;
        }
        let editor = self.editor(desk);
        if event.key() == Key::Escape {
            if *self.creating.peek() {
                event.prevent_default();
                if let Some(clear) = focus::element("clear-search") {
                    clear.click();
                    return;
                }
                if *self.first_visit.peek() {
                    focus::focus("component-search".into());
                    return;
                }
                self.close_menu();
                focus::focus("create".into());
            } else {
                editor.cancel_layout();
            }
        } else if custom(&desk.design.peek().model).is_some()
            && !desk.pending()
            && event
                .modifiers()
                .intersects(Modifiers::CONTROL | Modifiers::META)
            && event.key().to_string().eq_ignore_ascii_case("z")
            && !cad_workspace::field_focused()
        {
            event.prevent_default();
            editor.history(event.modifiers().contains(Modifiers::SHIFT));
        }
    }

    pub fn pick(self, desk: Desk, hit: Option<Hit>) {
        self.editor(desk).pick(hit);
    }

    pub fn label(self, desk: Desk) -> Option<fn(&cad_prepare::Part) -> Option<String>> {
        (custom(&desk.design.read().model) == Some(Custom::Grid)).then_some(layout::grid_label)
    }

    pub fn preview(self, desk: Desk) -> Option<dioxus_viewport::Geometry> {
        let editor = self.editor(desk);
        let kind = custom(&desk.design.read().model);
        desk.preview(kind.map(|kind| {
            move |source: &Value, bodies: &mut [preview::Body]| match kind {
                Custom::Rack => editor.highlight_rack(source, bodies),
                Custom::Grid => editor.highlight_grid(source, bodies),
            }
        }))
    }
}

#[component]
pub fn Create(app: Customizer, project: bool) -> Element {
    let mut creating = app.creating;
    rsx! {
        button{id:"create",class:"btn btn-sm btn-primary",
            aria_expanded:"{creating}",onclick:move |_|{
                if creating() {
                    app.close_menu();
                    focus::reveal("parameters".into());
                } else {
                    creating.set(true);
                }
            },
            {icon(Icon::Plus)}
            if project{"Add design"}else{"Library"}
        }
    }
}

#[component]
pub fn Inputs(
    app: Customizer,
    desk: Desk,
    ready: bool,
    valid: bool,
    project: bool,
    external: Vec<Diagnostic>,
) -> Element {
    let editor = app.editor(desk);
    let creating = app.creating;
    let Desk {
        revision_key,
        design,
        original,
        ..
    } = desk;
    let form_session = revision_key();
    let current = design();
    let assembling = current.model == "assembly";
    let custom = custom(&current.model);
    let rack = custom == Some(Custom::Rack);
    let layout = cad_documents::supports_materialize(&current.model);
    let spec = use_hook(cad_documents::catalog)
        .into_iter()
        .find(|s| s.id == current.model)
        .unwrap();
    let dimensions = match current.model.as_str() {
        Bin::ID => parameters::decode::<Bin>(&current.parameters)
            .ok()
            .map(|b| b.dimensions()),
        Baseplate::ID => parameters::decode::<Baseplate>(&current.parameters)
            .ok()
            .map(|p| p.dimensions()),
        _ => None,
    }
    .filter(|_| valid);
    let fork = move |fork: Design| {
        desk.open(Intent::Fork(fork));
    };
    rsx! {
            shell::Inputs {desk,before:rsx!{
                if creating(){
                    div { class:"catalog-surface", onmounted:move |_|{
                        focus::focus("component-search".into());
                    },
                        library::Library {app,desk,project}
                    }
                }
                },
                if assembling {
                    if let Some((id,source))=desk.fork_source(){
                        p{class:"mb-2","Assembly from {source}"}
                        button{class:"btn btn-sm",onclick:move |_|desk.activate_document(&id),"Return to source"}
                    }
                    if let Some(source)=original() {
                        div {class:"mb-3 grid gap-1 text-sm",
                            strong{"Independent assembly · from {source.model}"}
                            "Returning keeps this assembly in the tab."
                            button {id:"source",class:"btn btn-sm",onclick:move |_|{
                                files::download_design(desk,&source);
                            },"Download source JSON"}
                            button {id:"return-rack",class:"btn btn-sm",onclick:move |_|{
                                if let Some(d)=original(){desk.open(Intent::Resume(d));}
                            },if source.model==generators::subrack::Subrack::ID{"Return to subrack"}else{"Return to layout"}}
                        }
                    }
                    for session in [form_session] {
                        assembly::Inspector { key:"assembly-{session}",desk }
                    }
                } else if custom==Some(Custom::Grid) {
                    layout::Grid{key:"grid-{form_session}",editor,ready,onfork:fork}
                } else if rack {
                    layout::Configurator {editor, ready, onfork:fork}
                } else if desk.application().editor(spec.id)==cad_workspace::services::Editor::Configure {
                    if valid && current.model=="washer" {
                        if let (Some(od),Some(bore))=(current.parameters["outside_diameter"].as_f64(),current.parameters["bore"].as_f64()){
                            p{class:"fit-reading","Radial wall " strong{{format!("{:.3} mm",(od-bore)/2.)}}}
                        }
                    } else if current.model=="enclosure" {
                        BoardFit{desk,valid}
                    }
                    if let Some([x,y,z])=dimensions{
                        {printer_fit(desk,[x,y,z])}
                    }
                    if layout {
                        button{class:"btn btn-sm",disabled:!ready,onclick:move |_|{
                            if let Ok(e)=cad_documents::materialize(&design()){fork(Design::new(&e.document));}
                        },"Open as editable assembly"}
                    }
                    for mount in [form_session] {
                        Configuration {key:"form-{mount}", desk, mount, spec:spec.clone(), value:current.clone(), external:external.clone()}
                    }
                }
            }
    }
}

pub(crate) fn printer_fit(desk: Desk, [x, y, z]: [f64; 3]) -> Element {
    let profile = desk
        .library
        .manufacturing()
        .saved
        .map(|p| p.profile)
        .unwrap_or_default();
    let [_, _, w, d] = profile.usable().map(cad_prepare::mm);
    let [a, b, h] = profile.bed.map(cad_prepare::mm);
    let over = (x - w).max(y - d).max(z - h);
    let axis = if over == x - w {
        "width"
    } else if over == y - d {
        "depth"
    } else {
        "height"
    };
    rsx! {
        div{class:"printer-fit",role:"status",
            strong{"Nominal · {x} × {y} × {z} mm"}
            p{"{profile.name} · {a} × {b} mm bed · {w} × {d} usable"}
            if over>0.{
                p{class:"limit-warning","{over:.2} mm over usable {axis} in this orientation."
                    if axis!="height"{" Up to "{((if axis=="width"{w}else{d})/42.).floor().to_string()}" full cells along this axis."}
                }
            }
            small{"Check orientation, exclusions and placement in Prepare."}
        }
    }
}

#[component]
fn BoardFit(desk: Desk, valid: bool) -> Element {
    use generators::enclosure::{BOSS_RADIUS, Enclosure};
    let library = desk.library;
    let (input, saved) = library.hardware();
    let mut issue = use_signal(String::new);
    let Some(p) = parameters::decode::<Enclosure>(&desk.design.read().parameters)
        .ok()
        .filter(|_| valid)
    else {
        return rsx! {p{class:"fit-summary",role:"status","Fit paused · correct the enclosure dimensions. Hardware measurements retained."}};
    };
    let board = library.hardware_size();
    let collision = p.obstruction(library.hardware_axes().map(Option::unwrap_or_default));
    let (w, d, t, r, l) = (p.width, p.depth, p.wall, p.corner_radius, p.lip_inside());
    let (x, y) = (w - 2. * t, d - 2. * t);
    rsx! {
        if board.is_some() || input.iter().any(|v|!v.is_empty()) || saved.is_some(){
            button{class:"fit-summary",onclick:move |_|{
                if let Some(el)=focus::element("hardware-inputs"){let _=el.set_attribute("open","");}
                focus::reveal("hardware-width".into());
            },span{role:"status",
                if saved!=board && saved.is_some(){"This tab: "}
                if board.is_none() && collision.is_some(){"Incomplete measurements. "}
                if let Some(reason)=collision{strong{class:"text-error","Hardware touches or crosses {reason}."}}
                else if board.is_some(){"No interference detected."}else{"Incomplete measurements."}
                if let Some(size)=saved && Some(size)!=board{
                    if let Some(reason)=p.obstruction(size){strong{class:"text-error"," Saved hardware hits {reason}."}}
                    else{" Saved hardware fits."}
                    " Export checks both."
                }
            } " Check fit ↓"}
        }
        section{class:"enclosure-fit",aria_label:"Hardware fit",
            div{class:"fit-reading","Inside walls " strong{"{x:.2} × {y:.2} mm"}}
            p{"Floor to lip {p.free_height():.2} mm · Lid gap per side {p.clearance} mm"}
            svg{view_box:"-2 -2 {w+4.} {d+4.}",role:"img","aria-label":"Top section with rounded walls, dashed lid lip and screw posts",
                rect{width:w,height:d,rx:r,fill:"currentColor",opacity:0.65}
                rect{x:t,y:t,width:x,height:y,rx:r-t,fill:"var(--color-base-100)"}
                rect{x:l,y:l,width:w-2.*l,height:d-2.*l,rx:r-l,fill:"none",stroke:"var(--color-primary)",stroke_width:0.65,stroke_dasharray:"2 1"}
                for (u,v) in p.posts(){
                    circle{cx:u,cy:d-v,r:BOSS_RADIUS,fill:"currentColor"}
                    circle{cx:u,cy:d-v,r:1.25,fill:"var(--color-base-100)"}
                }
                if let Some([a,b,_])=board{
                    rect{x:(w-a)/2.,y:(d-b)/2.,width:a,height:b,fill_opacity:0.25,stroke_width:0.8,
                        style:if collision.is_some(){"fill:var(--color-error);stroke:var(--color-error)"}else{"fill:var(--color-success);stroke:var(--color-success)"}}
                }
            }
            p{"Inside R{r-t:.2} · dashed lip · {p.posts().len()} posts"}
            details{id:"hardware-inputs",
                summary{"Check centred hardware · mm"}
                div{class:"grid grid-cols-3 gap-1",for (i,label) in ["Width","Depth","Height"].into_iter().enumerate(){
                    label{"{label}" input{id:"hardware-{label.to_lowercase()}",class:"input input-sm w-full",r#type:"number",min:"0",step:"any",value:"{input[i]}",oninput:move |e|{
                        let (mut values,_)=library.hardware();
                        values[i]=e.value(); library.edit_hardware(values);issue.set(String::new());
                    }}}
                }}
                div{role:"status",
                    if let Some(reason)=collision{
                        strong{class:"text-error","Touches or crosses {reason}."}
                        if let Some([a,b,c])=board{
                            if reason=="lid"||reason=="lid lip"{
                                p{"Allow more than {c+2.*t:.2} mm outside height, plus room for the lid lip."}
                            }else{
                                p{"Allow more than {a+2.*t:.2} × {b+2.*t:.2} mm outside for straight walls. Check corners and posts separately."}
                            }
                            if reason=="screw posts"{p{"Increase the case width or depth, or disable screw posts under Boss pattern."}}
                            {let field=match reason{
                                "screw posts"=>"boss_pattern",
                                "lid"|"lid lip"=>"height",
                                "rounded corner"=>"corner_radius",
                                _ if b>=y && a<x=>"depth",
                                _=>"width",
                            };
                            rsx!{button{class:"btn btn-sm",onclick:move |_|{
                                let id=focus::element("workbench")
                                    .and_then(|el|el.query_selector(&format!(".inputs .parameter-form [name='/{field}']")).ok().flatten())
                                    .map_or_else(||"parameters".into(),|el|el.id());
                                focus::focus_then(id,|el|{
                                    if let Ok(Some(panel))=el.closest(".inputs"){
                                        let target=el.get_bounding_client_rect();
                                        let area=panel.get_bounding_client_rect();
                                        let delta=target.y()-area.y()+(target.height()-area.height())/2.;
                                        panel.set_scroll_top(panel.scroll_top()+delta.round() as i32);
                                    }
                                });
                            },"Review dimensions"}}}
                        }
                    }
                    else if let Some([a,b,_])=board{"Nominal wall gaps per side: {(x-a)/2.:.2} × {(y-b)/2.:.2} mm. No interference detected."}
                    else{"Enter three positive dimensions up to 2000 mm."}
                }
                small{"Centred on the floor. Include connectors and stand-offs. Test printed tolerances separately."}
                if board!=saved || board.is_none() && input.iter().any(|v|!v.is_empty()){
                    button{class:"btn btn-sm",onclick:move |_|{library.discard_hardware();issue.set(String::new());},if saved.is_some(){"Restore saved measurements"}else{"Clear measurements"}}
                }
                if library.active(){
                    p{if let Some([a,b,c])=saved{"Document hardware: {a} × {b} × {c} mm."}else{"Measurements are in this tab only."}}
                    button{class:"btn btn-sm",disabled:board.is_none()||board==saved,onclick:move |_|issue.set(library.save_hardware(board).err().unwrap_or_default()),"Keep in document"}
                    if saved.is_some(){
                        button{class:"btn btn-sm",onclick:move |_|issue.set(library.save_hardware(None).err().unwrap_or_default()),"Remove from document"}
                    }
                    small{"Included in project backups (v3). Design JSON contains geometry settings only."}
                }else{p{"Measurements stay in this tab. Choose Projects to include them in a project."}}
                if !issue.read().is_empty(){p{role:"alert","{issue}"}}
            }
        }
    }
}

// Scope the fallback to this opening, even when two documents use the same
// model. Until its first preview arrives, restore the opened design.
#[component]
fn Configuration(
    desk: Desk,
    mount: usize,
    spec: Spec,
    value: Design,
    external: Vec<Diagnostic>,
) -> Element {
    let initial = use_hook(|| value.clone());
    let mut reset = use_signal(|| 0usize);
    let generation = reset();
    let current = move || mount == *desk.revision_key.peek() && generation == *reset.peek();
    let accepted = desk.engine.accepted_job(&value).is_some();
    let fallback = if accepted {
        value.clone()
    } else {
        let last = desk.engine.manifest();
        serde_json::from_value::<Design>(last["configuration"].clone())
            .ok()
            .filter(|d| d.model == value.model && d.model_version == value.model_version)
            .unwrap_or(initial)
    };
    let restore = (!accepted && (fallback != value || desk.pending())).then(|| fallback.clone());
    rsx! {
        ParameterForm {
            reset_id:generation, spec:spec.clone(), value, reset_label:"Reset dimensions",
            explain:move |(code,data):(String,Value)| {
                if code!="washer.wall" {return None;}
                Some(parameters::decode::<generators::washer::Washer>(&data).ok()?.wall_guidance())
            },
            onchange: move |next: Design| {
                if !current(){return;}
                let choice = discrete_edit(&desk.design.peek(), &next, &spec.schema);
                desk.form_edit(next,choice,&fallback);
            }, external,
        }
        if let Some(previous) = restore {
            div {class:"restore-config",
                button {id:"cancel-changes",class:"btn btn-sm w-full",onclick:move |_| {
                    if !current() || desk.engine.accepted_job(&desk.design.peek()).is_some() {return;}
                    desk.form_edit(previous.clone(), true,&previous);
                    if !desk.pending() && *desk.design.peek() == previous {
                        reset += 1;
                        focus::reveal("parameters".into());
                    }
                }, "Cancel changes"}
            }
        }
    }
}

#[component]
pub fn Isolation(desk: Desk, ready: bool) -> Element {
    let current = desk.design.read();
    let rack = custom(&current.model) == Some(Custom::Rack);
    let coupon = current.parameters["coupon"] == true;
    let Desk {
        mut selection,
        mut hidden,
        ..
    } = desk;
    rsx! {
                        if ready && current.model == "washer" {
                            if let (Some(od),Some(bore),Some(t))=(current.parameters["outside_diameter"].as_f64(),current.parameters["bore"].as_f64(),current.parameters["thickness"].as_f64()) {
                                p {id:"nominal-fit",class:"text-xs tabular-nums",
                                    "Design: {od} mm outside · {bore} mm bore · {t} mm thick · radial wall "{format!("{:.3} mm",(od-bore)/2.)}
                                }
                            }
                        } else if ready && current.model == "enclosure" {
                            if let Ok(p)=parameters::decode::<generators::enclosure::Enclosure>(&current.parameters) {
                                p {id:"nominal-fit",class:"text-xs tabular-nums",
                                    "Design {p.width} × {p.depth} × {p.height} mm · lid gap {p.clearance} mm per side"
                                }
                            }
                        }
                        if rack && !coupon && hidden.read().is_empty() {
                            button {class:"btn btn-sm",disabled:!ready,onclick:move |_|{
                                selection.set(None);
                                hidden.set(vec!["front-rail".into(),"bearing".into(),"upper-band".into()]);
                            },"Isolate bays"}
                        }
    }
}

#[component]
pub fn ExportOptions(desk: Desk, ready: bool) -> Element {
    let current = desk.design.read();
    let rack = custom(&current.model) == Some(Custom::Rack);
    let coupon = current.parameters["coupon"] == true;
    rsx! {
            if rack && cad_documents::supports_materialize(&current.model) {
                if coupon {
                    button {id:"prototype",class:"btn btn-primary btn-sm h-auto py-2",disabled:!ready,
                        onclick:move |_| desk.download(ExportFormat::Prototype,None),
                        "Coupon ZIP · 3MF + STLs"
                    }
                } else {
                    p {class:"text-xs text-warning-content bg-warning p-2 rounded-field","Field exceeds A1. Plate export is restricted on every printer. Choose Fit coupon for the bench plate."}
                }
            }
    }
}
// Keep the full debounce for typing, slider motion and multi-field changes.
fn discrete_edit(before: &Design, after: &Design, schema: &Value) -> bool {
    let Some(fields) = after.parameters.as_object() else {
        return false;
    };
    let mut changes = fields
        .keys()
        .filter(|k| before.parameters[*k] != after.parameters[*k]);
    let Some(key) = changes.next() else {
        return false;
    };
    let field = &schema["properties"][key];
    changes.next().is_none() && (field["enum"].is_array() || field["type"] == "boolean")
}
