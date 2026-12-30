//! Shared browser chrome. Apps own their entry actions, editing controls,
//! keyboard commands and optional presentation of the retained geometry.
use crate::{
    Icon, assembly, files, focus, icon, measure, prepare,
    projects::{self, Desk},
    query,
    services::{self, Intent},
    views,
};
use cad_runtime::FailureKind;
use daisy::components::{
    alert::{Alert, AlertColor},
    button::{Button, ButtonSize},
    native_select::{NativeSelect, NativeSelectOption},
    status::{Status, StatusColor},
    toggle::{Toggle, ToggleSize},
};
use dioxus::{prelude::*, web::WebEventExt};
use dioxus_viewport::Geometry;
use parameters::Diagnostic;
use serde_json::Value;

pub struct Document {
    /// Both apps may export a matching accepted job and request stock.
    /// Manufacturing and format restrictions are checked independently.
    pub ready: bool,
    pub valid: bool,
    pub project: bool,
    pub external: Vec<Diagnostic>,
    pub standalone_edited: bool,
}

#[component]
fn Menu(desk: Desk) -> Element {
    let catalog = use_hook(cad_documents::catalog);
    let design = desk.design;
    let model = use_memo(move || Some(design.read().model.clone()));
    let model_value = use_hook(|| ReadSignal::from(model));
    let model_binding = dioxus_parameters::use_select_binding(None);
    let models = catalog
        .iter()
        .map(|s| {
            let name = if s.id == design.read().model {
                desk.title()
            } else {
                s.name.to_owned()
            };
            NativeSelectOption::new(s.id.to_owned(), name).form_value(s.id)
        })
        .collect::<Vec<_>>();
    rsx! {
        div {class:"design-picker min-w-0 flex-1 md:max-w-64",
            NativeSelect {
                id:"model",aria_label:"Switch design",aria_describedby:"generator-action",class:"min-w-0 w-full font-semibold",
                options:models,value:model_value,binding:model_binding,
                on_change:move |next:Option<String>| {
                    if let Some(s)=catalog.iter().find(|s|Some(s.id)==next.as_deref()){
                        desk.open(Intent::Resume(s.defaults.clone()));
                    }
                }
            }
            span{id:"generator-action",class:"sr-only",
                "Choosing a design resumes it in this tab."
            }
        }
    }
}

#[component]
pub fn Inputs(desk: Desk, before: Element, children: Element) -> Element {
    let catalog = use_hook(cad_documents::catalog);
    let design = desk.design.read();
    let spec = catalog.iter().find(|s| s.id == design.model).unwrap();
    let mut panel = use_signal(|| "parameters");
    use_effect(move || {
        (desk.revision_key)();
        panel.set("parameters");
        // A project switch keeps keyboard navigation inside the open drawer.
        if desk.design.peek().model == "assembly" && focus::element("library").is_none() {
            focus::focus_then("parameters".into(), |e| {
                if let Ok(Some(panel)) = e.closest(".inputs") {
                    panel.set_scroll_top(0);
                }
                if let Some(w) = web_sys::window() {
                    w.scroll_to_with_x_and_y(0., 0.);
                }
            });
        }
    });
    rsx! {
        nav { class:"panel-links", aria_label:"Jump to panel",
            for (id, name) in [("parameters","Design"),("assembly-heading","Inspect"),("export-heading","Export")] {
                button {class:"btn btn-ghost btn-sm",aria_pressed:panel()==id,"data-panel":id,onclick:move |_|{panel.set(id);focus::focus(id.into());},"{name}"}
            }
        }
        aside {class:"inputs border-r border-base-300 p-4",aria_labelledby:"parameters",
            {before}
            if !desk.in_template(){
                h1{id:"parameters",tabindex:"-1",class:"panel-title",{icon(Icon::Sliders)}
                    if spec.id=="assembly"{"Assembly editor"}else if desk.application().editor(spec.id)==services::Editor::Inspect{"Design details"}else{"Dimensions"}
                }
                if spec.id!="solid-part" {
                    p{class:"description mt-1 mb-4 text-xs leading-relaxed text-base-content/75","{spec.description}"}
                }
            }
            if desk.in_template(){
                for mount in [(desk.revision_key)()]{
                    crate::templates::Inputs{key:"template-{mount}",desk,mount}
                }
            } else if desk.application().editor(spec.id)==services::Editor::Inspect {
                if spec.id=="solid-part" {
                    p{class:"mt-2","Read-only preview. You can inspect, prepare and export this solid."}
                } else {
                    p{"Read-only preview. Edit this configuration in Customizer."}
                }
                EditorRoutes{desk,solid:spec.id=="solid-part"}
            } else {
                {children}
            }
        }
    }
}

#[component]
fn EditorRoutes(desk: Desk, solid: bool) -> Element {
    let editor = if solid { "CAD Studio" } else { "Customizer" };
    let base = if solid {
        if desk.application() == services::Application::Customizer {
            "../cad-studio/?parts&"
        } else {
            "?parts&"
        }
    } else {
        "../customizer/?"
    };
    let open = move |project: Option<String>| {
        let (data, url) = if let Some(id) = project {
            (id, format!("{base}resume"))
        } else {
            (
                serde_json::to_string(&(desk.title(), &*desk.design.peek())).unwrap(),
                format!("{base}model={}&copy", desk.design.peek().model),
            )
        };
        if !services::edit_copy(&data, &url) {
            let mut message = desk.message;
            message.set("New tab blocked. Download design JSON and open it in the editor.".into());
        }
    };
    rsx! {
        div{class:"grid gap-2 mt-4",
            strong{if solid && desk.application()!=services::Application::Customizer{"Solid part preview"}else{"Edit in {editor}"}}
            if solid && desk.application()!=services::Application::Customizer {
                if !desk.library.active() && desk.design.read().parameters==cad_documents::catalog().iter().find(|s|s.id=="solid-part").unwrap().defaults.parameters{
                    p{"Sample cube · 10 mm on each side"}
                }
                a{class:"btn btn-sm btn-primary",href:"?parts&new",target:"_blank",rel:"noopener","Start a new part"}
            }
            if solid{p{"Private evaluation. Opening the editor enables solid editing."}}
            if let Some(id)=desk.library.saved_id(){
                button{class:"btn btn-primary btn-sm",onclick:move |_|open(Some(id.clone())),"Open saved project in {editor}"}
            }
            if desk.library.active(){
                button{id:"copy-document",class:"btn btn-sm",onclick:move |_|async move{
                    let mut message=desk.message;
                    match desk.library.document_copy().await{
                        Ok(data)=>if !services::edit_copy(&data,&format!("{base}model={}&copy&document",desk.design.peek().model)){
                            message.set("Allow a new tab to open the private copy.".into());
                        },
                        Err(e)=>message.set(e),
                    }
                },"Edit private document copy"}
                p{class:"text-xs","One document in a new session. Includes saved hardware, quantities and printer. Review and arrange it again."}
            }
            button{id:"open-editor",class:"btn btn-sm h-auto py-2 wrap-anywhere",onclick:move |_|open(None),"Edit a copy of "{desk.title()}" · geometry only"}
            p{class:"text-xs","Geometry only omits hardware checks and print plans. Keep this tab open until the copy loads."}
        }
    }
}

pub fn use_document(desk: Desk, pending: bool) -> Document {
    let catalog = use_hook(cad_documents::catalog);
    let Desk {
        library,
        engine,
        design,
        ..
    } = desk;
    let current = design.read();
    let project = library.active();
    let spec = catalog.iter().find(|s| s.id == current.model).unwrap();
    let accepted = !spec.validate(&current).iter().any(|d| !d.warning);
    let valid = !desk.pending() && accepted;
    let standalone_edited = !project && *current != spec.defaults;

    let ready = !pending
        && valid
        && engine.can_export()
        && engine.accepted_job(&current).is_some()
        && engine.manifest()["configuration"] == serde_json::json!(&*current);
    let external = if engine.failure() == Some(FailureKind::Modeling) {
        serde_json::from_str::<Value>(&engine.diagnostics())
            .and_then(|mut data| serde_json::from_value(data["diagnostics"].take()))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    Document {
        ready,
        valid,
        project,
        external,
        standalone_edited,
    }
}

#[component]
pub fn Frame(
    desk: Desk,
    title: &'static str,
    status: String,
    debug: bool,
    ready: bool,
    valid: bool,
    project: bool,
    standalone_edited: bool,
    modeling: bool,
    pending: bool,
    picking_current: bool,
    blank: bool,
    #[props(default)] choosing: bool,
    mesh: Memo<Option<Geometry>>,
    primary: Element,
    create: Element,
    isolation: Element,
    options: Element,
    onkey: EventHandler<KeyboardEvent>,
    onpick: EventHandler<views::PickEvent>,
    ondimension: EventHandler<u32>,
    onprepare: EventHandler<()>,
    children: Element,
) -> Element {
    let editor = desk.assembly();
    let projects::Desk {
        view,
        prepare,
        feedback,
        hidden,
        library,
        engine,
        design,
        target,
        mut selection,
        whole,
        mut exploded,
        ..
    } = desk;
    let mut submitted = editor.submitted;
    let multi = view.multi;
    let settings: views::Settings = use_context();
    let preparing = prepare.active();
    let mut dark = use_signal(|| query().get("theme").as_deref() == Some("dark"));
    let mut preferred_height = settings.preview_height;
    let size = preferred_height().unwrap_or(if modeling { 35 } else { 28 });
    let mut resize = use_signal(|| None::<(i32, i32, i32)>);
    use_effect(use_reactive(
        &(choosing, blank),
        move |(choosing, blank)| {
            let mode = if desk.application().editor(&desk.design.read().model)
                == services::Editor::Inspect
            {
                "Preview"
            } else if desk.library.active() {
                "Project"
            } else {
                "Editable copy"
            };
            if let Some(d) = web_sys::window().and_then(|w| w.document()) {
                let name = if choosing {
                    "Component library".into()
                } else if blank {
                    "New solid part".into()
                } else {
                    format!("{} · {mode}", desk.title())
                };
                d.set_title(&format!("{name} · {title}"));
            }
        },
    ));
    let mut left = use_signal(|| true);
    let mut right = use_signal(|| true);
    let dark_value = use_memo(move || Some(dark()));
    let exploded_value = use_memo(move || Some(exploded()));
    let enabled = use_signal(|| false);
    let removing = use_memo(move || library.deleting());

    let mount = (desk.revision_key)();
    use_effect(use_reactive(&(mount, blank), move |_| {
        left.set(true);
        right.set(true);
    }));
    use_effect(use_reactive(&pending, move |active| {
        if active {
            right.set(true)
        }
    }));
    let assembling = design.read().model == "assembly";
    let configuring = desk.in_template()
        || desk.application().editor(&design.read().model) == services::Editor::Configure;
    let clip = settings.appearance.read().clip_z;
    let spread = exploded() && mesh.read().as_ref().is_some_and(|g| g.0.bodies().len() > 1);
    let measure_preview = !modeling && !assembling && ready && !spread && clip.is_none();
    use_effect(move || {
        if (desk.in_template()
            || desk.application().editor(&design.read().model) == services::Editor::Configure)
            && let Some(hit) = selection()
            && let Some(scene) = mesh.read().as_ref()
            && !scene.0.bodies().iter().any(|b| {
                b.mesh.revision == hit.revision && b.instance == hit.instance && b.part == hit.part
            })
        {
            selection.set(None);
        }
    });
    use_effect(move || {
        (desk.revision_key)();
        let mut appearance = settings.appearance;
        if appearance.peek().clip_z.is_some() {
            appearance.write().clip_z = None;
        }
    });
    let embedded = services::embedded(&design.read());
    let parts = engine.manifest()["parts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let failure = engine.failure();
    // A rejected build retains its inputs for an explicit retry. An invalid
    // draft has no job to retry and needs to be corrected in its editor.
    let retryable = failure.is_some_and(|kind| kind != FailureKind::InvalidParameters);
    // Both save entry points must agree while a configuration rebuild is
    // pending. Keep the editable input available for recovery after failure.
    let save_valid =
        valid && (!configuring || retryable || engine.accepted_job(&design.read()).is_some());
    use_effect(move || {
        if submitted.read().is_some() && (engine.failure().is_some() || engine.can_export()) {
            submitted.set(None);
        }
    });
    let awaiting = submitted().filter(|_| failure.is_none() && !ready);
    let busy = editor.busy() || awaiting.is_some();
    // Trial and inspection surfaces have their own labels. Otherwise the
    // visible geometry belongs to the last accepted build, even during edits.
    let stale = awaiting.is_none()
        && !picking_current
        && editor.trial.read().is_none()
        && settings.inspection.read().is_none()
        && engine.accepted_job(&design.read()).is_none();
    // Design remains mounted behind Prepare. Reserve its optional
    // perspective surface before Prepare can allocate rendering targets.
    let reserved_views = if multi() { 3 } else { 1 } + u32::from(preparing);
    let mut overlay = if assembling {
        editor.overlay(ready)
    } else {
        Default::default()
    };
    overlay.locked |= awaiting.is_some();
    if modeling && ready || measure_preview {
        overlay.markers = editor.measurement.read().markers();
    }

    let info = if debug {
        engine.diagnostics()
    } else {
        String::new()
    };
    let theme = if dark() { "dark" } else { "light" };
    let measuring = if assembling {
        editor.measurement.read().active
    } else {
        desk.measurement.read().active
    };
    let status = if let Some((_, label)) = &*settings.inspection.read() {
        format!(
            "Preview: {label} · applied build {}",
            engine.manifest()["revision"]
        )
    } else {
        status
    };
    let current =
        move || mount == *desk.revision_key.peek() && !prepare.active() && !library.deleting();
    rsx! {
        main {
            id:"workbench",tabindex:"-1","data-measuring":measuring,
            onmounted:move |_|{
                if !choosing && web_sys::window().and_then(|w|w.document()).and_then(|d|d.active_element()).is_some_and(|e|e.tag_name()=="BODY"){
                    focus::focus("workbench".into());
                }
            },
            "data-left":left(),"data-right":right(),style:"--preview-height:{size}dvh",
            inert:(removing()||preparing).then_some(""),
            class: "studio bg-base-100 text-base-content text-sm",
            class:if modeling{"modeling"},
            "data-theme": theme, "data-engine": info, "data-model":design.read().model.clone(),
            onfocusin:move |event| library.dismiss_outside(event),
            onkeydown:move |event| {
                if !current() || library.dismiss_on_escape(&event){return;}
                if event.key()==Key::F6 && !event.is_composing(){
                    event.prevent_default();
                    focus::focus("model-preview".into());
                    return;
                }
                if event.key().to_string()=="/" && !crate::field_focused(){left.set(true);}
                if assembling && !event.is_composing() && event.key()==Key::Escape {editor.cancel();}
                onkey.call(event);
            },
            header {
                "data-locked":busy||pending,
                class:if blank{"blank"},
                class: "col-span-full flex flex-wrap items-center gap-2 border-b border-base-300 px-4 py-2.5 md:gap-5 md:px-5",
                div { class: "brand flex items-center gap-2 text-base font-bold tracking-tight md:text-xl",
                    svg {
                        class: "size-7 text-primary md:size-8", "aria-hidden": "true",
                        view_box: "0 0 36 36", fill: "none", stroke: "currentColor", stroke_width: 2.5,
                        path { d: "M18 2 33 10.5V26L18 34 3 26V10.5ZM3 10.5 18 19 33 10.5M18 19V34M10.5 15 25.5 6.25M10.5 15V23L18 27" }
                    }
                    span { "{title}" }
                }
                if blank {strong{"New solid part"}}
                if !blank{
                    div{class:"document-strip",inert:(busy||pending).then_some(""),
                        if desk.in_template() {strong{"Template"}}
                        else if project{projects::Documents{desk}}
                        else {
                            Menu{desk}
                        }
                    }
                }
                div{class:"project-access",inert:(busy||pending).then_some(""),
                    projects::Switcher{desk,choosing,draft:!valid,valid:save_valid,part_draft:pending,standalone_edited}
                }
                div { class: "actions ml-auto flex w-full items-center gap-2 md:w-auto",
                    div{class:"file-actions",inert:(busy||pending).then_some(""),
                    {primary}
                    button{id:"prepare",class:if !modeling && !configuring && !assembling{"btn btn-sm"}else{"btn btn-sm btn-primary"},disabled:!ready||busy,onclick:move |_|{
                        if current() && ready && !busy { onprepare.call(()); }
                    },{icon(Icon::Printer)}"Prepare"
                        if let Some(plan)=library.plan_summary(){
                            small{class:"plan-state",if plan.starts_with("Placement")||plan.starts_with("Quantities"){"Review"}else{{plan.split('·').next().unwrap_or_default().trim_start_matches("Saved plan ")}}}
                        }
                    }
                    if !desk.in_template() { {create} }
                    files::Actions {desk, valid:save_valid, embedded, onimport:move |d|{desk.open(Intent::Import(d));} }
                    }
                    Toggle {
                        id: "theme", class: "btn-square ml-auto", size: ToggleSize::Sm,
                        title: "Switch theme", aria_label: "Switch theme",
                        pressed: dark_value, disabled:enabled, on_pressed_change: move |on| dark.set(on),
                        svg { "aria-hidden": "true", class: "size-4", view_box: "0 0 24 24",
                            fill: "none", stroke: "currentColor", stroke_width: 2, stroke_linecap: "round",
                            if dark() {
                                circle { cx: 12, cy: 12, r: 4 }
                                path { d: "M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1 1m12 12 1 1M5 19l1-1M18 6l1-1" }
                            } else {
                                path { d: "M20.5 14A9 9 0 0 1 10 3.5 9 9 0 1 0 20.5 14Z" }
                            }
                        }
                    }
                }
                if pending && !blank{small{class:"draft-note","Apply or cancel to switch documents."}}
                if embedded {
                    p { id:"source-save", role:"status", class:"w-full rounded-field bg-warning text-warning-content px-2 py-1 text-xs",
                        "Design JSON includes original STEP text and private headers, even for hidden or reference-only parts."
                    }
                }
            }
            if !(desk.message)().is_empty(){
                div{class:"workspace-error",
                    Alert{role:"alert",color:AlertColor::Error,class:"text-sm wrap-anywhere",
                        {(desk.message)()}
                        button{class:"btn btn-sm",onclick:move |_|{let mut msg=desk.message;msg.set(String::new())},"Dismiss"}
                    }
                }
            }
            {children}
            if !blank {
                views::Stage {view, reserved_views, engine, mesh:awaiting.or(mesh()), overlay, trial:editor.trial, selection, whole:whole(), busy,debug,valid,
                    measurement:if assembling{editor.measurement}else{desk.measurement},
                    stale,
                    onpick:move |event:views::PickEvent|{
                        let h=event.hit;
                        if !current(){return;}
                        if configuring && (!ready || engine.accepted_job(&design.peek()).is_none()) {
                            selection.set(None);
                            return;
                        }
                        editor.pick(h);
                        let measuring = desk.measurement.peek().active;
                        if !assembling && !(measure_preview && measuring) { onpick.call(event); }
                        if (modeling && ready || measure_preview) && measuring && let Some(h)=h && engine.manifest()["revision"]==h.revision {
                            let mut measurement=desk.measurement;
                            measurement.write().push(h.position.map(f64::from),false);
                        }
                    },
                    onmanipulate:move |(event,base)|if current() && assembling {editor.manipulate(event,&base)},
                    ondimension:move |id|if current() && ready {right.set(true);ondimension.call(id)},
                }
                input{id:"preview-size",class:"panel-splitter",r#type:"range",aria_label:"Preview height",aria_orientation:"vertical",aria_valuetext:"{size} percent",min:22,max:55,value:"{size}",
                    // Pointer capture owns the drag. The native range gesture
                    // can otherwise consume the next tap after a vertical swipe.
                    ontouchstart:move |e|e.prevent_default(),
                    onpointerdown:move |e|{
                        let event=e.data().as_web_event();
                        if !event.is_primary() || event.button()!=0{return;}
                        e.prevent_default();
                        if let Some(el)=focus::element("preview-size") && el.set_pointer_capture(event.pointer_id()).is_ok(){
                            resize.set(Some((event.pointer_id(),event.client_y(),size)));
                        }
                    },
                    onpointermove:move |e|{
                        let event=e.data().as_web_event();
                        if let Some((id,start,height))=resize() && id==event.pointer_id(){
                            let pixels=web_sys::window().unwrap().inner_height().ok().and_then(|v|v.as_f64()).unwrap_or(640.);
                            let delta=(100.*f64::from(event.client_y()-start)/pixels).round() as i32;
                            preferred_height.set(Some((height+delta).clamp(22,55)));
                        }
                    },
                    onpointerup:move |e|{
                        let event=e.data().as_web_event();
                        if let Some((id,start,height))=resize() && id==event.pointer_id(){
                            if (event.client_y()-start).abs()<4{
                                preferred_height.set(Some(if height<45{50}else{30}));
                            }
                            resize.set(None);
                        }
                    },
                    onpointercancel:move |_|resize.set(None),
                    onlostpointercapture:move |_|resize.set(None),
                    oninput:move |e|if let Ok(v)=e.value().parse(){preferred_height.set(Some(v))}}
            }
            if !modeling{
            aside { class: "output border-l border-base-300 p-4", aria_label: "Assembly and export",
                div { inert:busy.then_some(""),class: "grid min-w-0 content-start gap-2",
                    div { class: "flex flex-wrap items-center justify-between gap-2",
                        h2 { id:"assembly-heading", tabindex:"-1", class:"panel-title", {icon(Icon::Layers)} if assembling{"Assembly"}else{"Inspect"} }
                        if parts.len() > 1 || exploded() {
                            Toggle {
                                id: "explode", size: ToggleSize::Sm, pressed: exploded_value, disabled:enabled,
                                class: "aria-pressed:bg-primary aria-pressed:text-primary-content",
                                on_pressed_change: move |on| exploded.set(on),
                                {icon(Icon::Explode)} "Exploded view"
                            }
                        }
                    }
                    if assembling {
                        assembly::Instances { editor, mesh:mesh() }
                        measure::Measure {measurement:editor.measurement, anchors:true, available:ready && !exploded(),assembly::Anchors{editor}}
                    } else if let Some(g) = mesh() {
                        {isolation}
                        if ready && !configuring && design.read().model=="washer" {
                            {let p=&design.read().parameters;rsx!{
                                strong{"Nominal · Ø{p[\"outside_diameter\"]} × {p[\"thickness\"]} mm · bore Ø{p[\"bore\"]} mm"}
                            }}
                        }
                        if ready && !configuring && design.read().model=="enclosure" {
                            {let p=&design.read().parameters;rsx!{
                                strong{"Nominal · {p[\"width\"]} × {p[\"depth\"]} × {p[\"height\"]} mm · wall {p[\"wall\"]} mm"}
                            }}
                        }
                        views::Parts { mesh: g, parts: parts.clone(), selection, whole, hidden, ready }
                        if !modeling {
                            measure::Measure {measurement:desk.measurement, available:measure_preview}
                            if spread {
                                small {"Turn off Exploded view to measure."}
                            }
                            if clip.is_some() {
                                small {"Clear clipping to pick surface points."}
                            }
                        }
                        if let Some(z) = clip {
                            button {id:"clear-clip", class:"btn btn-sm h-auto py-2 wrap-anywhere",onclick:move |_|{
                                let mut appearance=settings.appearance;
                                appearance.write().clip_z=None;
                            },"Clear clip at {z} mm"}
                        } else {
                            small {class:"measure text-xs","Use Display to clip the preview by height."}
                        }
                    }
                    if let Some(h) = selection() {
                        if !whole() {
                            p { class: "measure text-xs tabular-nums", "Face {h.face.0} · instance {h.instance.0}" }
                        }
                        Button { size: ButtonSize::Sm, onclick: move |_| selection.set(None), "Clear selection" }
                    }
                }
                views::ExportPanel {desk,engine,ready,parts,target,embedded,
                    onarrange:move |_|if current() && ready && !busy{onprepare.call(())},
                    if cad_documents::supports_materialize(&design.read().model) {
                        p {id:"layout-privacy",class:"text-xs",
                            "Private: Design JSON, Manifest and All files ZIP contain source. ZIP includes BOM text + JSON. Assembly STEP uses world coordinates; part prints use local bed poses."
                        }
                    }
                    {options}
                }
            }
            }
            footer {
                class: "col-span-full flex max-h-28 min-h-[42px] items-center gap-2 overflow-auto border-y border-base-300 bg-base-100 px-4 py-2 text-xs",
                Status {
                    class: "shrink-0", aria_hidden: "true",
                    color: if ready { StatusColor::Success } else if failure.is_some() { StatusColor::Error } else { StatusColor::Warning },
                }
                if project && !modeling {
                    span { class:"shrink-0", "Build:" }
                }
                output { role: "status", class: "wrap-anywhere", "{status}" }
                if !feedback.read().is_empty() && !pending && valid {
                    span{id:"workspace-feedback",role:"status",class:"min-w-0 wrap-anywhere","{feedback}"}
                }
                if !blank && (retryable || debug) {
                    Button { id: "restart", disabled:busy, size: ButtonSize::Xs, class: "shrink-0", onclick: move |_| engine.restart(), "Restart CAD" }
                }
                if !blank {
                    div{class:"pane-controls ml-auto",
                        button{class:"btn btn-ghost btn-xs",aria_pressed:left(),onclick:move |_|left.toggle(),if modeling{"History"}else{"Design"}}
                        button{class:"btn btn-ghost btn-xs",aria_pressed:right(),onclick:move |_|right.toggle(),"Inspector"}
                        button{class:"btn btn-ghost btn-xs",onclick:move |_|focus::focus("model-preview".into()),"View · F6"}
                    }
                }
                span { class: "units hidden text-base-content/75 sm:flex items-center gap-2", {icon(Icon::Ruler)} "mm" }
                if debug {
                    details { class: "debug ml-auto shrink-0 sm:ml-3",
                        summary { class: "cursor-pointer", "Diagnostics" }
                        pre { class: "fixed right-2 bottom-12 z-10 max-h-[60dvh] max-w-[90vw] overflow-auto rounded-box border border-base-300 bg-base-100 p-3 shadow-lg",
                            {serde_json::to_string_pretty(&serde_json::from_str::<Value>(&info).unwrap()).unwrap()}
                        }
                    }
                }
            }
        }
        if preparing{
            div {class:"prepare fixed inset-0 z-50 overflow-auto bg-base-200 text-sm text-base-content","data-theme":theme,
                prepare::Panel{host:prepare,reserved_views,budget_mib:(settings.appearance)().budget_mib}
            }
        }
    }
}
