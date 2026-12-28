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
use dioxus::prelude::*;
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
fn Menu(desk: Desk, project: bool) -> Element {
    let catalog = use_hook(cad_documents::catalog);
    let design = desk.design;
    let model = use_memo(move || Some(design.read().model.clone()));
    let model_value = use_hook(|| ReadSignal::from(model));
    let model_binding = dioxus_parameters::use_select_binding(None);
    let models = catalog
        .iter()
        .map(|s| NativeSelectOption::new(s.id.to_owned(), s.name).form_value(s.id))
        .collect::<Vec<_>>();
    rsx! {
        div {class:"design-picker min-w-0 flex-1 md:max-w-64",
            if project {
                label {r#for:"model",class:"block text-xs font-medium","Add design to project"}
            }
            NativeSelect {
                id:"model",aria_label:if project {"Add design to project"} else {"Design"},aria_describedby:"generator-action",class:"min-w-0 w-full font-semibold",
                options:models,value:model_value,binding:model_binding,
                on_change:move |next:Option<String>| {
                    if let Some(s)=catalog.iter().find(|s|Some(s.id)==next.as_deref()){
                        desk.open(Intent::Resume(s.defaults.clone()));
                    }
                }
            }
            span{id:"generator-action",class:"sr-only",
                if project{"Choosing a design adds a new document."}else{"Choosing a design resumes it in this tab."}
            }
        }
    }
}

#[component]
pub fn Inputs(desk: Desk, before: Element, children: Element) -> Element {
    let catalog = use_hook(cad_documents::catalog);
    let design = desk.design.read();
    let spec = catalog.iter().find(|s| s.id == design.model).unwrap();
    let message = desk.message;
    rsx! {
        nav { class:"panel-links", aria_label:"Jump to panel",
            for (id, name) in [("model-preview","Preview"),("parameters","Parameters"),("assembly-heading","Assembly"),("export-heading","Export")] {
                button {class:"btn btn-ghost btn-sm",onclick:move |_|focus::reveal(id.into()),"{name}"}
            }
        }
        aside {class:"inputs border-r border-base-300 p-4",aria_labelledby:"parameters",
            {before}
            if !desk.in_template(){
                h1{id:"parameters",tabindex:"-1",class:"panel-title",{icon(Icon::Sliders)}"Parameters"}
                if spec.id!="solid-part" {
                    p{class:"description mt-1 mb-4 text-xs leading-relaxed text-base-content/75","{spec.description}"}
                }
            }
            if !message().is_empty(){
                Alert{role:"alert",color:AlertColor::Error,class:"mb-3 text-xs wrap-anywhere","{message}"}
            }
            if desk.in_template(){
                for mount in [(desk.revision_key)()]{
                    crate::templates::Inputs{key:"template-{mount}",desk,mount}
                }
            } else if desk.application().editor(spec.id)==services::Editor::Inspect {
                if spec.id=="solid-part" {
                    p{class:"mt-2","Read-only preview. You can inspect, prepare and export this solid."}
                    if matches!(desk.application(), services::Application::Studio { .. }) {
                        div{class:"grid gap-2 mt-4",
                            strong{"Edit in the browser"}
                            p{"The editor is available for private evaluation. Download design JSON first, then use Open JSON in the editor to edit a copy."}
                            a{id:"open-editor",class:"btn btn-sm btn-primary",href:"?parts&model=solid-part",target:"_blank",rel:"noopener",
                                "Open editor in a new tab"
                            }
                            a{class:"btn btn-sm",href:"?parts&new",target:"_blank",rel:"noopener","Start a new part"}
                        }
                    } else {
                        p{class:"mt-2","Download design JSON to open a copy in CAD Studio with editing enabled."}
                    }
                } else {
                    p{"Read-only preview. Edit this configuration in Customizer. Save the design or download a project backup first."}
                }
            } else {
                {children}
            }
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
    let dark_value = use_memo(move || Some(dark()));
    let exploded_value = use_memo(move || Some(exploded()));
    let enabled = use_signal(|| false);
    let removing = use_memo(move || library.deleting());

    let mount = (desk.revision_key)();
    let assembling = design.read().model == "assembly";
    let configuring = desk.in_template()
        || desk.application().editor(&design.read().model) == services::Editor::Configure;
    let clip = settings.appearance.read().clip_z;
    let spread = exploded() && mesh.read().as_ref().is_some_and(|g| g.0.bodies().len() > 1);
    let measure_preview = configuring && ready && !spread && clip.is_none();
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
    let current =
        move || mount == *desk.revision_key.peek() && !prepare.active() && !library.deleting();
    rsx! {
        main {
            inert:(removing()||preparing).then_some(""),
            class: "studio bg-base-100 text-base-content text-sm",
            class:if modeling{"modeling"},
            "data-theme": theme, "data-engine": info,
            onfocusin:move |event| library.dismiss_outside(event),
            onkeydown:move |event| {
                if !current() || library.dismiss_on_escape(&event){return;}
                if assembling && !event.is_composing() && event.key()==Key::Escape {editor.cancel();}
                onkey.call(event);
            },
            header {
                inert:(busy||pending).then_some(""),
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
                if desk.in_template() {strong{"Template"}} else { Menu{desk,project} }
                projects::Switcher{desk,valid,part_draft:pending,standalone_edited}
                div { class: "actions ml-auto flex w-full items-center gap-2 md:w-auto",
                    {primary}
                    button{id:"prepare",class:"btn btn-sm",disabled:!ready||busy,onclick:move |_|{
                        if current() && ready && !busy { onprepare.call(()); }
                    },{icon(Icon::Printer)}"Prepare"}
                    if !desk.in_template() { {create} }
                    files::Actions {desk, valid, embedded, onimport:move |d|{desk.open(Intent::Import(d));} }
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
                if embedded {
                    p { id:"source-save", role:"status", class:"w-full rounded-field bg-warning text-warning-content px-2 py-1 text-xs",
                        "Design JSON includes original STEP text and private headers, even for hidden or reference-only parts."
                    }
                }
            }
            {children}
            if !blank {
                views::Stage {view, reserved_views, engine, mesh:awaiting.or(mesh()), overlay, trial:editor.trial, selection, whole:whole(), busy,debug,valid,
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
                        if !assembling && !(configuring && measuring) { onpick.call(event); }
                        if (modeling && ready || measure_preview) && measuring && let Some(h)=h && engine.manifest()["revision"]==h.revision {
                            let mut measurement=desk.measurement;
                            measurement.write().push(h.position.map(f64::from),false);
                        }
                    },
                    onmanipulate:move |(event,base)|if current() && assembling {editor.manipulate(event,&base)},
                    ondimension:move |id|if current() && ready {ondimension.call(id)},
                }
            }
            if !modeling{
            aside { class: "output border-l border-base-300 p-4", aria_label: "Assembly and export",
                div { inert:busy.then_some(""),class: "grid min-w-0 content-start gap-2",
                    div { class: "flex flex-wrap items-center justify-between gap-2",
                        h2 { id:"assembly-heading", tabindex:"-1", class:"panel-title", {icon(Icon::Layers)} "Assembly" }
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
                        views::Parts { mesh: g, parts: parts.clone(), selection, whole, hidden, ready }
                        if configuring {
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
                views::ExportPanel {engine,ready,parts,target,embedded,
                    if cad_documents::supports_materialize(&design.read().model) {
                        p {id:"layout-privacy",class:"text-xs",
                            "Private: Design JSON, Manifest and All files ZIP contain source. ZIP includes BOM text + JSON. Assembly STEP uses world coordinates; part prints use local bed poses."
                        }
                        p {id:"layout-print-row",class:"text-xs",
                            "Full assembly STL and 3MF place parts in one row. The full row can exceed A1. Select a part for one bed-flat STL or 3MF. World STEP is for assembly review."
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
                span { class: "units ml-auto hidden text-base-content/75 sm:flex items-center gap-2", {icon(Icon::Ruler)} "Millimetres" }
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
