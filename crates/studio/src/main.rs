mod assembly;
mod files;
mod icons;
#[cfg(feature = "profile-memory")]
mod memory;
mod part;
mod prepare;
mod projects;
mod views;

use assembly::Custom;
use cad_runtime::{FailureKind, use_cad_engine};
use daisy::components::{
    alert::{Alert, AlertColor},
    button::{Button, ButtonSize},
    file_input::FileInput,
    label::{Label, LabelAppearance},
    loading::Loading,
    native_select::{NativeSelect, NativeSelectOption},
    status::{Status, StatusColor},
    toggle::{Toggle, ToggleSize},
};
use dioxus::{prelude::*, web::WebEventExt};
use dioxus_parameters::ParameterForm;
use dioxus_viewport::{Geometry, Hit, Orientation, Pose, Scene};
use generators::gridfinity::{Baseplate, Bin};
use icons::{Icon, icon};
use parameters::{Design, Diagnostic, Parameters};
use serde_json::Value;
use wasm_bindgen::JsCast;

fn main() {
    std::panic::set_hook(Box::new(|p| {
        web_sys::console::error_1(&p.to_string().into())
    }));
    // The automatic web logger records a pair of persistent User Timing
    // entries per signal span. Launch the same renderer without installing
    // that subscriber. Keep panic reporting and Studio diagnostics above it.
    dioxus::web::launch::launch_cfg(app, Default::default());
}

fn query() -> web_sys::UrlSearchParams {
    web_sys::UrlSearchParams::new_with_str(&web_sys::window().unwrap().location().search().unwrap())
        .unwrap()
}

fn app() -> Element {
    let mut preparing = use_signal(|| false);
    let mut creating = use_signal(|| false);
    let catalog = use_hook(generators::catalog);
    let debug = use_hook(|| query().has("debug"));
    let engine = use_cad_engine();
    use_context_provider(|| views::Settings {
        appearance: Signal::new(views::preferences().unwrap_or_default()),
        meter: Signal::new(false),
        inspection: Signal::new(None),
        marker: Signal::new(None),
        dimensions: Signal::new(Vec::new()),
    });
    let parts_enabled = use_hook(|| query().has("parts"));
    let mut blank = use_signal(|| parts_enabled && query().has("new"));
    let draft = use_signal(|| false);
    let mut design = use_signal(|| {
        let id = query().get("model").unwrap_or_default();
        let spec = catalog.iter().find(|s| s.id == id).unwrap_or(&catalog[0]);
        let d = spec.defaults.clone();
        if !blank() {
            engine.generate(Some(d.clone()));
        }
        d
    });
    let model = use_memo(move || Some(design.read().model.clone()));
    let model_value = use_hook(|| ReadSignal::from(model));
    let model_binding = dioxus_parameters::use_select_binding(None);
    let mut message = use_signal(String::new);
    let mut feedback = use_signal(String::new);
    let mut import_id = use_signal(|| 0u64);
    let multi = use_signal(|| query().has("multi"));
    let edges = use_signal(|| true);
    let perspective = use_signal(|| false);
    let mut exploded = use_signal(|| false);
    let mut camera = use_signal(|| Pose::oriented(Orientation::Isometric));
    let mut selection = use_signal(|| None::<Hit>);
    let whole = use_signal(|| false);
    let mut hidden = use_signal(Vec::<String>::new);
    let generation = use_signal(|| 0u32);
    let mut target = use_signal(|| Some(String::new()));
    let mut dark = use_signal(|| query().get("theme").as_deref() == Some("dark"));
    let dark_value = use_memo(move || Some(dark()));
    let exploded_value = use_memo(move || Some(exploded()));
    let enabled = use_signal(|| false);
    let mut revision_key = use_signal(|| 0usize);
    let mut submitted = use_signal(|| None);
    let mut original = use_signal(|| None::<Design>);
    let library = projects::Library(use_signal(projects::State::default));
    let editor = assembly::Editor {
        library,
        design,
        session: use_signal(assembly::Session::default),
        hidden: use_signal(Vec::new),
        selection,
        whole,
        engine,
        target,
        message,
        import_id,
        trial: use_signal(|| None),
        submitted,
        measurement: use_signal(assembly::Measurement::default),
        exploded,
    };
    let mut desk = projects::Desk {
        editor,
        hidden,
        revision_key,
        original,
        tabs: use_signal(Default::default),
    };
    use_hook(move || desk.list(!query().has("model") && !blank()));
    let removing = use_memo(move || library.deleting());
    let form_session = revision_key();
    let mut edit = move |next: Design, committed: bool| {
        import_id += 1;
        feedback.set(String::new());
        message.set(String::new());
        let opening = next.model == "solid-part" || design.peek().model == "solid-part";
        if *design.peek() == next && !opening {
            return;
        }
        if design.peek().model != next.model {
            camera.set(Pose::oriented(Orientation::Isometric));
            exploded.set(false);
        }
        selection.set(None);
        hidden.set(vec![]);
        target.set(Some(String::new()));
        let valid = !generators::validate(&next).iter().any(|d| !d.warning);
        // Live forms publish invalid drafts too. Preserve the last accepted
        // value if the maker chooses to discard a draft during navigation.
        if !library.active() && design.peek().model == next.model {
            if !valid && !desk.tabs.peek().contains_key(&next.model) {
                desk.remember();
            } else if valid && desk.tabs.peek().contains_key(&next.model) {
                desk.tabs.write().remove(&next.model);
            }
        }
        if valid && let Err(e) = library.accept(&next) {
            message.set(e);
            return;
        }
        if valid && opening {
            revision_key += 1;
            engine.open(next.clone());
        } else if valid && committed {
            engine.commit(next.clone());
        } else {
            engine.generate(valid.then(|| next.clone()));
        }
        design.set(next);
    };
    let current = design();
    let project = library.active();
    let modeling = parts_enabled && (blank() || current.model == "solid-part");
    let pending = draft() || blank();
    let assembling = current.model == "assembly";
    let custom = assembly::custom(&current.model);
    let rack = custom == Some(Custom::Rack);
    let layout = generators::supports_materialize(&current.model);
    let coupon = rack && current.parameters["coupon"] == true;
    let embedded = assembling
        && current.parameters["definitions"]
            .as_array()
            .is_some_and(|defs| {
                defs.iter()
                    .any(|d| d["component"]["model"] == "step-reference")
            });
    let spec = catalog
        .iter()
        .find(|s| s.id == current.model)
        .unwrap()
        .clone();
    let accepted = !spec.validate(&current).iter().any(|d| !d.warning);
    let valid = !editor.pending() && accepted;
    let standalone_edited = !project && current != spec.defaults;
    // Returning to a generator reopens its last design. Explicit creation and
    // file import start a new one and must protect the destination slot too.
    let mut open_design = move |next: Design, resume: bool| {
        if library.active() {
            desk.add(next);
            return false;
        }
        let mut tabs = desk.tabs;
        let switching = design.peek().model != next.model;
        let replacing = if switching {
            tabs.peek().get(&next.model).is_some_and(|d| d != &next)
        } else {
            standalone_edited && *design.peek() != next
        };
        if (!valid
            && !projects::confirm("Discard the unfinished input? Cancel to correct it first."))
            || (!resume
                && replacing
                && !projects::confirm(
                    "Replace this generator’s design in this tab? Cancel to download its JSON first from the toolbar or Projects.",
                ))
        {
            return false;
        }
        if switching && accepted {
            desk.remember();
        }
        let previous = tabs.write().remove(&next.model);
        let restored = resume && previous.is_some();
        let next = if resume {
            previous.unwrap_or(next)
        } else {
            next
        };
        editor.reset();
        original.set(None);
        if next.model != "solid-part" && design.peek().model != "solid-part" {
            revision_key += 1;
        }
        edit(next, true);
        creating.set(false);
        if restored {
            feedback.set("Reopened from this tab".into());
        } else if switching && standalone_edited && valid {
            feedback.set("Previous design kept in this tab".into());
        }
        true
    };
    let manifest = engine.manifest();
    let mesh = use_memo(move || {
        let scene = engine.preview()?;
        let hidden = hidden.read();
        let suppressed = editor.hidden.read();
        let spread = exploded() && scene.bodies().len() > 1;
        let kind = assembly::custom(&design.read().model);
        if hidden.is_empty() && suppressed.is_empty() && !spread && kind.is_none() {
            return Some(Geometry(scene));
        }
        let source = engine.manifest();
        let mut bodies = scene.bodies().to_vec();
        match kind {
            Some(Custom::Rack) => editor.highlight_rack(&source, &mut bodies),
            Some(Custom::Grid) => editor.highlight_grid(&source, &mut bodies),
            None => {}
        }
        let [lo, hi] = scene.bounds();
        let offset = (hi[2] - lo[2]).max(10.) * 0.75;
        for b in &mut bodies {
            let id = &source["instances"][b.instance.0 as usize]["id"];
            let part = &source["parts"][b.part.0 as usize]["id"];
            b.visible = !hidden.iter().any(|v| part == v) && !suppressed.iter().any(|v| id == v);
            if spread {
                b.translation[2] += offset * b.part.0 as f32;
            }
        }
        Scene::new(bodies).ok().map(Geometry::from)
    });
    let parts = manifest["parts"].as_array().cloned().unwrap_or_default();
    let mut status = engine.status();
    let ready = !pending
        && engine.can_export()
        && valid
        && manifest["configuration"] == serde_json::json!(&current);
    let failure = engine.failure();
    if modeling && failure == Some(FailureKind::Modeling) {
        status = match status.rsplit_once(" · last valid ") {
            Some((_, revision)) => {
                format!("Build failed · showing last valid {revision} · see Inspector")
            }
            None => "Build failed · no preview · see Inspector".into(),
        };
    }
    use_effect(move || {
        if submitted.read().is_some() && (engine.failure().is_some() || engine.can_export()) {
            submitted.set(None);
        }
    });
    let awaiting = submitted().filter(|_| failure.is_none() && !ready);
    let busy = editor.busy() || awaiting.is_some();
    // Design remains mounted behind Prepare. Reserve its optional
    // perspective surface before Prepare can allocate rendering targets.
    let reserved_views = if multi() { 3 } else { 1 } + u32::from(preparing());
    let mut overlay = if assembling {
        editor.overlay(ready)
    } else {
        Default::default()
    };
    overlay.locked |= awaiting.is_some();
    if modeling && ready {
        overlay.markers = editor.measurement.read().markers();
    }
    let rejected = failure == Some(FailureKind::Modeling);
    let trace = if debug || rejected {
        engine.diagnostics()
    } else {
        String::new()
    };
    // Scheduler::receive checks the ticket revision and generate clears a
    // rejection on every new edit. The retained manifest may be older.
    let external: Vec<Diagnostic> = if rejected {
        serde_json::from_str::<Value>(&trace)
            .and_then(|mut data| serde_json::from_value(data["diagnostics"].take()))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let info = if debug { trace.as_str() } else { "" };
    let theme = if dark() { "dark" } else { "light" };
    if modeling && !blank() {
        status = format!("Build: {status}");
    }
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
    let mut fork = move |fork: Design| {
        if library.active() {
            desk.fork();
            return;
        }
        let source = design();
        if open_design(fork, false) {
            original.set(Some(source));
        }
    };
    let models = catalog
        .iter()
        .map(|s| NativeSelectOption::new(s.id.to_owned(), s.name).form_value(s.id))
        .collect::<Vec<_>>();
    rsx! {
        main {
            inert:(removing()||preparing()).then_some(""),
            class: "studio bg-base-100 text-base-content text-sm",
            class:if modeling{"modeling"},
            "data-theme": theme, "data-engine": info,
            onkeydown:move |event| {
                if modeling && !draft() && !event.is_composing() && event.modifiers().is_empty() && event.key().to_string()=="/"
                    && web_sys::window().unwrap().document().unwrap().active_element().is_some_and(|e|!matches!(e.tag_name().as_str(),"INPUT"|"SELECT"|"TEXTAREA")){
                    event.prevent_default();
                    part::click("show-history");
                    part::focus("find-operation".into());
                }
                if modeling && !pending && !event.is_composing() && event.modifiers().intersects(Modifiers::CONTROL|Modifiers::META)
                    && event.key().to_string().eq_ignore_ascii_case("z")
                    && web_sys::window().unwrap().document().unwrap().active_element().is_some_and(|e|!matches!(e.tag_name().as_str(),"INPUT"|"TEXTAREA")){
                    event.prevent_default();
                    part::click(if event.modifiers().contains(Modifiers::SHIFT){"part-redo"}else{"part-undo"});
                }
                if event.key()==Key::Escape && !event.is_composing() {
                    if modeling {part::click("part-cancel");} else {editor.cancel(); editor.cancel_layout();}
                    creating.set(false);
                }
            },
            header {
                inert:(busy||pending).then_some(""),
                class:if blank(){"blank"},
                class: "col-span-full flex flex-wrap items-center gap-2 border-b border-base-300 px-4 py-2.5 md:gap-5 md:px-5",
                div { class: "brand flex items-center gap-2 text-base font-bold tracking-tight md:text-xl",
                    svg {
                        class: "size-7 text-primary md:size-8", "aria-hidden": "true",
                        view_box: "0 0 36 36", fill: "none", stroke: "currentColor", stroke_width: 2.5,
                        path { d: "M18 2 33 10.5V26L18 34 3 26V10.5ZM3 10.5 18 19 33 10.5M18 19V34M10.5 15 25.5 6.25M10.5 15V23L18 27" }
                    }
                    span { class: "max-[375px]:sr-only", "Part Studio" }
                }
                if blank(){strong{"New solid part"}}
                NativeSelect {
                    id: "model", aria_label: "Generator", aria_describedby:"generator-action", class: "min-w-0 flex-1 font-semibold md:max-w-64",
                    options: models, value: model_value, binding:model_binding,
                    on_change: move |next: Option<String>| {
                        if let Some(s) = catalog.iter().find(|s| Some(s.id) == next.as_deref()) {
                            open_design(s.defaults.clone(), true);
                        }
                    },
                }
                span{id:"generator-action",class:"sr-only",if project{"Choosing a generator adds a new document."}else{"Choosing a generator resumes its design in this tab."}}
                projects::Switcher{desk,valid,part_draft:pending,standalone_edited}
                div { class: "actions ml-auto flex w-full items-center gap-2 md:w-auto",
                    if parts_enabled {
                        button{id:"new-part",class:"btn btn-sm btn-primary",disabled:!valid,onclick:move |_|{
                            if !project && (modeling && standalone_edited || desk.tabs.peek().contains_key("solid-part")) &&
                                !projects::confirm("Applying a new part replaces the solid part in this tab. Cancel to download its JSON first.") {return;}
                            import_id+=1;
                            creating.set(false);
                            blank.set(true);
                            engine.set_draft(true);
                        },{icon(Icon::Plus)}"New Part"}
                    }
                    button{id:"prepare",class:"btn btn-sm",disabled:!ready||busy,onclick:move |_|{
                        if engine.stock().is_none(){engine.export(cad_runtime::ExportFormat::Stock,None);}
                        preparing.set(true);
                    },{icon(Icon::Printer)}"Prepare"}
                    if !modeling{
                        button{id:"create",class:"btn btn-sm",class:if !parts_enabled{"btn-primary"},
                            aria_expanded:"{creating}",onclick:move |_|{
                                creating.toggle();
                                part::focus(if creating(){"back-to-design"}else{"parameters"}.into());
                            },
                            {icon(Icon::Plus)}
                            if project{"Add design"}else{"Create"}
                        }
                    }
                    Label {
                        html_for: "import", title:"Open JSON", appearance: LabelAppearance::None,
                        class: "file btn btn-sm relative overflow-hidden focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-primary",
                        svg { "aria-hidden": "true", class: "file-icon size-4", view_box: "0 0 24 24", fill: "none",
                            stroke: "currentColor", stroke_width: 2, stroke_linejoin: "round",
                            path { d: "M3 19V5h7l2 3h8v3M3 19l3-8h16l-3 8Z" }
                        }
                        span{class:"file-label","Open JSON"}
                        FileInput {
                            id: "import", accept: ".json", aria_label: "Open JSON",
                            class: "absolute inset-0 h-full w-full cursor-pointer opacity-0",
                            onchange: move |e: FormEvent| {
                                let input = e.data().as_web_event().target().unwrap()
                                    .unchecked_into::<web_sys::HtmlInputElement>();
                                let Some(file) = input.files().and_then(|list| list.get(0)) else { return };
                                input.set_value("");
                                import_id += 1;
                                let id = import_id();
                                spawn(async move {
                                    let result = files::load(file).await;
                                    if import_id() != id { return; }
                                    match result {
                                        Ok(d) if library.active() => {
                                            if !library.local() || !d.parameters["definitions"].as_array().is_some_and(|defs|defs.iter().any(|f|f["component"]["model"]=="step-reference")) || projects::consent(){
                                                desk.add(d);
                                            }
                                        }
                                        Ok(d) => { open_design(d, false); }
                                        Err(m) => message.set(m),
                                    }
                                });
                            },
                        }
                    }
                    Button {
                        id: "save", title:"Download design JSON", size: ButtonSize::Sm, disabled: !valid,
                        aria_describedby: embedded.then_some("source-save"),
                        onclick: move |_| {
                            library.save();
                            if files::save(&design()).is_err() {
                                message.set("Could not save this configuration".into());
                            } else {
                                feedback.set("Design JSON download started".into());
                            }
                        },
                        svg {class:"file-icon", width:"18", height:"18", view_box:"0 0 24 24", fill:"none",
                            "aria-hidden":"true", stroke:"currentColor",stroke_width:2,stroke_linecap:"round",stroke_linejoin:"round",
                            path{d:"M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5"}
                        }
                        span{class:"file-label","Download design JSON"}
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
                if embedded {
                    p { id:"source-save", role:"status", class:"w-full rounded-field bg-warning text-warning-content px-2 py-1 text-xs",
                        "Design JSON includes original STEP text and private headers, even for hidden or reference-only parts."
                    }
                }
            }
            if modeling{
                for session in [form_session] {
                part::Workspace{key:"part-{session}",desk,blank,draft,debug,
                    if !blank(){views::ExportPanel { engine, ready, parts:parts.clone(), target, embedded:false, layout:false, coupon:false, field:false }}
                }
                }
            } else {
            nav { class:"panel-links", aria_label:"Jump to panel",
                for (id, name) in [("parameters","Parameters"),("assembly-heading","Assembly"),("export-heading","Export")] {
                    button {class:"btn btn-ghost btn-sm",onclick:move |_|part::focus(id.into()),"{name}"}
                }
            }
            aside { class: "inputs border-r border-base-300 p-4", aria_labelledby: "parameters",
                if creating(){
                    section{class:"grid gap-2 mb-4 rounded-box border border-base-300 p-2",
                        button{id:"back-to-design",class:"btn btn-sm",onclick:move |_|{creating.set(false);part::focus("parameters".into());},"Back to design"}
                        p{class:"text-xs",if project{"Choose a template to add a new document."}else{"Start from a template. Use the generator menu to resume a design in this tab."}}
                        for family in generators::families(){
                            details{open:family=="Gridfinity",
                                summary{class:"cursor-pointer font-semibold py-1","{family}"}
                                for s in generators::catalog().into_iter().filter(|s|generators::family(s.id)==Some(family)){
                                    button{id:"create-{s.id}",class:"btn btn-sm w-full h-auto my-1 py-2 grid text-left justify-start",
                                        onclick:move |_|{
                                            creating.set(false);
                                            open_design(s.defaults.clone(),false);
                                        },
                                        span{class:"flex items-center gap-2",
                                            {icon(match s.id{Bin::ID=>Icon::Edges, Baseplate::ID=>Icon::Projects, _=>Icon::Layers})}
                                            "{s.name}"
                                        }
                                        small{class:"font-normal","{s.description}"}
                                    }
                                }
                            }
                        }
                    }
                }
                h1 { id: "parameters", tabindex:"-1", class: "panel-title", {icon(Icon::Sliders)} "Parameters" }
                p { class: "description mt-1 mb-4 text-xs leading-relaxed text-base-content/75", "{spec.description}" }
                if !message().is_empty() {
                    Alert { role: "alert", color: AlertColor::Error, class: "mb-3 text-xs wrap-anywhere",
                        "{message}"
                    }
                }
                if assembling {
                    if let Some(source)=original() {
                        div {class:"mb-3 grid gap-1 text-xs",
                            "Independent assembly. Return to the source design and keep this assembly in the tab."
                            button {id:"source",class:"btn btn-sm",onclick:move |_|{
                                if files::save(&source).is_err(){message.set("Could not save source".into());}
                            },"Download source JSON"}
                            button {id:"return-rack",class:"btn btn-sm",onclick:move |_|{
                                if let Some(d)=original(){open_design(d,true);}
                            },if source.model==generators::subrack::Subrack::ID{"Return to subrack"}else{"Return to layout"}}
                        }
                    }
                    for session in [form_session] {
                        assembly::Inspector { key:"assembly-{session}",editor,desk }
                    }
                } else if custom==Some(Custom::Grid) {
                    assembly::Grid{key:"grid-{form_session}",editor,ready,onfork:fork}
                } else if rack {
                    assembly::Configurator {editor, ready, onfork:fork}
                } else if spec.id=="solid-part" {
                    p { "Read-only preview. Use cad solid to edit and reopen the saved Design." }
                } else {
                    if let Some([x,y,z])=dimensions{
                        p{class:"mb-3 text-xs font-semibold","{x} × {y} × {z} mm · fits A1 envelope"}
                    }
                    if layout {
                        button{class:"btn btn-sm",disabled:!ready,onclick:move |_|{
                            if let Ok(e)=generators::materialize(&design()){fork(Design::new(&e.document));}
                        },"Open as editable assembly"}
                    }
                    ParameterForm {
                        reset_id: revision_key(), spec: spec.clone(), value: current,
                        onchange: move |next: Design| {
                            if form_session!=*revision_key.peek(){return;}
                            let choice = discrete_edit(&design.peek(), &next, &spec.schema);
                            edit(next, choice);
                        }, external,
                    }
                }
            }
            }
            if !blank() {
            article { class: "flex min-h-0 min-w-0 flex-col", aria_label: "Model preview",
                div {inert:busy.then_some(""),views::Controls { camera, generation, edges, perspective, multi }}
                if let Some(g) = awaiting.or(mesh()) {
                    // Dioxus diffs keys in fragments. Reset must replace every
                    // mounted surface, including one with a lost GPU context.
                    for epoch in [generation()] {
                        div {
                            key: "{epoch}", "data-theme": "dark",
                            class: "stage bg-base-300 text-base-content", class: if multi() { "three" },
                            views::Panel {
                                views: reserved_views,
                                editor, overlay:overlay.clone(),
                                mesh: g.clone(), camera, selection, whole: whole(), edges: edges(),
                                perspective: perspective(), debug, onpick: move |h| editor.pick(h),
                            }
                            if multi() {
                                for orientation in [Orientation::Top, Orientation::Front] {
                                    views::Panel {
                                        views: reserved_views,
                                        editor, overlay:overlay.clone(),
                                        key: "{orientation:?}", mesh: g.clone(), orientation, selection,
                                        whole: whole(), edges: edges(), debug, onpick: move |h| editor.pick(h),
                                    }
                                }
                            }
                        }
                    }
                } else {
                    div { class: "waiting grid flex-1 place-content-center gap-3 text-center",
                        if failure.is_some() {
                            if valid { "CAD could not prepare the preview" } else { "Check the highlighted parameters" }
                        } else {
                            Loading { aria_hidden: "true", class: "mx-auto text-primary" }
                            "Preparing geometry…"
                        }
                    }
                }
                div { class: "hint px-2 py-[13px] text-center text-xs",
                    {icon(Icon::Mouse)}
                    span { class: "pointer-coarse:hidden", "Drag to orbit · Shift + drag to pan · Scroll to zoom" }
                    span { class: "hidden pointer-coarse:inline", "Drag to orbit · Tap a face to select" }
                }
            }
            }
            if !modeling{
            aside { class: "output border-l border-base-300 p-4", aria_label: "Assembly and export",
                div { inert:busy.then_some(""),class: "grid min-w-0 content-start gap-2",
                    div { class: "flex flex-wrap items-center justify-between gap-2",
                        h2 { id:"assembly-heading", tabindex:"-1", class:"panel-title", {icon(Icon::Layers)} "Assembly" }
                        if parts.len() > 1 {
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
                        assembly::Measure {editor, ready}
                    } else if let Some(g) = mesh() {
                        if rack && !coupon {
                            button {class:"btn btn-sm",disabled:!ready,onclick:move |_|{
                                selection.set(None);
                                if hidden.peek().is_empty(){
                                    hidden.set(vec!["front-rail".into(),"bearing".into(),"upper-band".into()]);
                                }else{hidden.set(vec![]);}
                            },if hidden.read().is_empty() {"Isolate bays"} else {"Show all parts"}}
                        }
                        views::Parts { mesh: g, parts: parts.clone(), selection, whole, hidden }
                    }
                    if let Some(h) = selection() {
                        if !whole() {
                            p { class: "measure text-xs tabular-nums", "Face {h.face.0} · instance {h.instance.0}" }
                        }
                        Button { size: ButtonSize::Sm, onclick: move |_| selection.set(None), "Clear selection" }
                    }
                }
                views::ExportPanel { engine, ready, parts, target, embedded, layout, coupon, field:rack&&!coupon }
            }
            }
            footer {
                class: "col-span-full flex max-h-28 min-h-[42px] items-center gap-2 overflow-auto border-y border-base-300 bg-base-100 px-4 py-2 text-xs",
                Status {
                    class: "shrink-0", aria_hidden: "true",
                    color: if ready { StatusColor::Success } else if failure.is_some() { StatusColor::Error } else { StatusColor::Warning },
                }
                output { role: "status", class: "wrap-anywhere", if blank(){"New part · nothing saved yet"}else{"{status}"} }
                if !feedback.read().is_empty() && !pending && !project && valid {
                    span{role:"status","{feedback}"}
                }
                if !blank() && (matches!(failure, Some(FailureKind::Worker | FailureKind::Trap | FailureKind::Timeout | FailureKind::Serialization)) || debug) {
                    Button { id: "restart", disabled:busy, size: ButtonSize::Xs, class: "shrink-0", onclick: move |_| engine.restart(), "Restart CAD" }
                }
                span { class: "units ml-auto hidden text-base-content/75 sm:flex items-center gap-2", {icon(Icon::Ruler)} "Millimetres" }
                if debug {
                    details { class: "debug ml-auto shrink-0 sm:ml-3",
                        summary { class: "cursor-pointer", "Diagnostics" }
                        pre { class: "fixed right-2 bottom-12 z-10 max-h-[60dvh] max-w-[90vw] overflow-auto rounded-box border border-base-300 bg-base-100 p-3 shadow-lg",
                            {serde_json::to_string_pretty(&serde_json::from_str::<Value>(info).unwrap()).unwrap()}
                        }
                    }
                }
            }
        }
        if preparing(){
            div {class:"prepare fixed inset-0 z-50 overflow-auto bg-base-200 text-sm text-base-content","data-theme":theme,
                if let Some(data)=engine.stock(){
                    prepare::Workspace{data,editor,preparing,reserved_views}
                }else{
                    div {class:"p-8",
                        button{class:"btn",onclick:move |_|preparing.set(false),"Back to Design"}
                        p {"Measuring manufacturing geometry · {status}"}
                    }
                }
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
