//! Private µcad preview. The form receives a data-only descriptor and sends
//! canonical typed drafts to the native launcher or the browser worker.
use cad_workspace::{Icon, icon, views};
use dioxus::prelude::*;
use dioxus_parameters::{DescriptorForm, Draft, DraftId, Findings, FormModel, Validity};
use dioxus_viewport::Geometry;
use history::{Action, History};
use parameters::{Diagnostic, descriptor::ModelDescriptor};
use preview::{Packet, Scene};
use serde_json::Value;
use std::rc::Rc;

#[path = "model-forms-m5/comparison.rs"]
mod comparison;
#[path = "model-forms-m5/configuration.rs"]
mod configuration;
#[path = "model-forms-m5/history.rs"]
mod history;
#[path = "model-forms-m5/variations.rs"]
mod variations;

#[derive(Clone, PartialEq)]
struct Entry {
    model: FormModel,
    definition: Option<String>,
    derived: Option<Derived>,
}

// Display a projection of the part's local assignment using only accepted
// inputs. Recompute it on history navigation without any draft or job.
#[derive(Clone, PartialEq)]
struct Derived {
    label: String,
    formula: String,
    base: String,
    offset: String,
    factor: i32,
}

type Output = (String, String, String, i32);

impl Derived {
    fn new(
        (label, base, offset, factor): Output,
        descriptor: &ModelDescriptor,
    ) -> Result<Self, String> {
        let fields = &descriptor.schema["properties"];
        let title = |key: &str| {
            let field = &fields[key];
            field["title"]
                .as_str()
                .filter(|_| {
                    field["type"] == "number"
                        && field["x-unit"] == "mm"
                        && descriptor.field_order.iter().any(|k| k == key)
                })
                .ok_or("Expected a published length.")
        };
        if base == offset || !(1..=16).contains(&factor.unsigned_abs()) {
            return Err("Check the derived length.".into());
        }
        let sign = if factor < 0 { '−' } else { '+' };
        let formula = format!(
            "{} {sign} {} × {}",
            title(&base)?,
            factor.abs(),
            title(&offset)?
        );
        Ok(Self {
            label,
            formula,
            base,
            offset,
            factor,
        })
    }

    fn display(&self, preview: &Preview) -> String {
        let mm = |key: &str| preview.values[key].as_f64().expect("checked length");
        let length = mm(&self.base) + f64::from(self.factor) * mm(&self.offset);
        let text = format!("{length:.6}");
        format!("{} mm", text.trim_end_matches('0').trim_end_matches('.'))
    }
}

fn main() {
    cad_workspace::launch(app);
}

fn app() -> Element {
    let drag = history::use_history_input();
    let mut selected = use_signal(|| (0u64, 0usize, None::<Preview>));
    let loaded = use_resource(move || async {
        let descriptors: Vec<(ModelDescriptor, Option<String>, Option<Output>)> = document::eval(
            "return window.microcadCatalog?.map(({descriptor,definition,derived:d})=>
                [descriptor,definition,d ? [d.label,d.base,d.offset,d.factor] : null])
                ?? [[window.microcadDescriptor,null,null]];",
        )
        .join()
        .await
        .map_err(|_| {
            "Start this preview with HEADED=1 node scripts/model-forms-m5.mjs.".to_owned()
        })?;
        if !(1..=16).contains(&descriptors.len()) {
            return Err("Check the µcad catalog size.".to_string());
        }
        descriptors
            .into_iter()
            .map(|(d, definition, output)| {
                let derived = output.map(|o| Derived::new(o, &d)).transpose()?;
                let model = FormModel::new(d).map_err(|issue| issue.message)?;
                Ok(Entry {
                    model,
                    definition,
                    derived,
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Rc::new)
    });
    match &*loaded.read() {
        None => rsx! {p{role:"status","Loading dimensions…"}},
        Some(Err(message)) => rsx! {p{role:"alert",class:"p-5","{message}"}},
        Some(Ok(models)) => {
            let count = models.len();
            // Replace the whole editor, including outstanding tasks, measurements
            // and selection. No mesh can migrate to a different form installation.
            rsx! {
                for (generation,index,opening) in [selected()] {
                    Editor{key:"{generation}",models:models.clone(),index,opening,drag,
                        switch:move |(next,checked):(usize,Option<Preview>)| if next<count {
                            selected.set((generation+1,next,checked))
                        }}
                }
            }
        }
    }
}

#[derive(Clone, PartialEq)]
struct Preview {
    mesh: Geometry,
    volume: f64,
    values: Value,
}

impl Preview {
    fn size(&self) -> [f32; 3] {
        let [a, b] = self.mesh.0.bounds();
        std::array::from_fn(|i| b[i] - a[i])
    }
}

#[derive(Clone, Copy, PartialEq)]
enum PreviewState {
    Preparing,
    Updating,
    Invalid,
    Rejected,
    Current,
}

impl PreviewState {
    fn message(self) -> &'static str {
        match self {
            Self::Preparing => "Preparing preview…",
            Self::Updating => "Updating preview…",
            Self::Invalid => "Check dimensions",
            Self::Rejected => "Preview rejected",
            Self::Current => "Preview current",
        }
    }

    fn can_restore(self) -> bool {
        matches!(self, Self::Invalid | Self::Rejected)
    }
}

fn failed() -> Diagnostic {
    Diagnostic::error(
        "",
        "microcad.preview",
        "The µcad preview failed. Try another edit or reload the page.",
    )
}

async fn render(model: &str, values: Value, revision: u32) -> Result<Preview, Diagnostic> {
    // Send JSON text as data. The workspace's arbitrary-precision serde_json
    // numbers otherwise arrive through serde-wasm-bindgen as private objects.
    let task = document::eval(
        "const [id, json] = await dioxus.recv(); return await window.microcadPreview(JSON.parse(json), id);",
    );
    task.send((model, values.to_string()))
        .map_err(|_| failed())?;
    let mut result = task.await.map_err(|_| failed())?;
    if let Some(issue) = result.get_mut("issue") {
        return Err(serde_json::from_value(issue.take()).unwrap_or_else(|_| failed()));
    }
    let volume = result["volume"]
        .as_f64()
        .filter(|n| n.is_finite() && *n > 0.)
        .ok_or_else(failed)?;
    let raw = result["bytes"].take();
    if !raw.as_array().is_some_and(|v| v.len() <= 84 + 50 * 2048) {
        return Err(failed());
    }
    let bytes: Vec<u8> = serde_json::from_value(raw).map_err(|_| failed())?;
    let mut packet = Packet::binary_stl(&bytes).map_err(|_| failed())?;
    packet.revision = revision;
    // The solid renderer derives these edges on upload if absent. Retain them
    // once so the viewport's X-ray pass can reuse the same checked scene.
    packet.edges = packet.feature_edges();
    let scene = Scene::try_single(packet).map_err(|_| failed())?;
    Ok(Preview {
        mesh: Geometry(Rc::new(scene)),
        volume,
        values,
    })
}

#[component]
fn Editor(
    models: Rc<Vec<Entry>>,
    index: usize,
    opening: Option<Preview>,
    drag: Signal<Option<u32>>,
    switch: EventHandler<(usize, Option<Preview>)>,
) -> Element {
    // Stage shares display controls with the apps. Its CAD engine remains
    // dormant: there is no native Design, export job or manufacturing plan.
    let engine = cad_runtime::use_cad_engine();
    let view = views::use_view();
    let trial = use_signal(|| None);
    let mut selection = use_signal(|| None);
    let debug = use_hook(|| cad_workspace::query().has("debug"));
    let mut last = use_signal(|| None::<DraftId>);
    let mut sequence = use_signal(|| 0u32);
    // Imported pins can enter this editor's history. Give their packets
    // distinct revisions without counting a comparison as a form edit.
    let mut frames = use_signal(|| u32::from(opening.is_some()));
    let mut history = use_signal(|| History::new(opening.clone()));
    let mut ticket = use_signal(|| 0u64);
    let pins = comparison::use_pins(ticket);
    let variations = use_signal(Vec::new);
    let mut picker = use_signal(|| 0u64);
    let mut feedback = use_signal(String::new);
    let mut dirty = use_signal(|| false);
    let mut external = use_signal(|| None::<Findings>);
    let mut state = use_signal(|| PreviewState::Preparing);
    let model = &models[index].model;
    let descriptor = model.descriptor();
    let initial = opening
        .as_ref()
        .map(|p| &p.values)
        .unwrap_or(&descriptor.defaults)
        .clone();
    // Replacing the form must not change the baseline for unsaved edits.
    let mut form_seed = use_signal(|| (0usize, initial.clone()));
    let (reset_id, seed) = form_seed();
    let model_id = descriptor.identity.id.clone();
    let submit = move |draft: Draft| {
        let id = draft.id;
        let previous = last.replace(Some(id));
        if previous == Some(id) {
            return;
        }
        sequence += 1;
        ticket += 1;
        feedback.set(String::new());
        dirty.set(draft.values != initial || !draft.blocked.is_empty());
        external.set(None);
        selection.set(None);
        if draft.validity != Validity::Valid {
            state.set(PreviewState::Invalid);
            return;
        }
        // Opening, restoring and navigating can reuse a checked scene.
        // Ordinary edits, including manual retries, still go to the provider.
        if previous.is_none()
            && history
                .peek()
                .current()
                .is_some_and(|p| p.values == draft.values)
        {
            state.set(PreviewState::Current);
            return;
        }
        state.set(PreviewState::Updating);
        frames += 1;
        let revision = *frames.peek();
        let model_id = model_id.clone();
        // Capture at submission: the final result may arrive after pointerup.
        let gesture = *drag.peek();
        spawn(async move {
            let reply = render(&model_id, draft.values, revision).await;
            if *last.peek() != Some(id) {
                return;
            }
            match reply {
                Ok(preview) => {
                    history.write().accept(preview, gesture);
                    state.set(PreviewState::Current);
                }
                Err(issue) => {
                    state.set(PreviewState::Rejected);
                    external.set(Some(Findings {
                        id,
                        issues: vec![issue],
                    }));
                }
            }
        });
    };
    let mut navigate = move |action| {
        let allowed = match action {
            Action::Restore => state.peek().can_restore(),
            Action::Undo | Action::Redo | Action::Apply(_) => {
                *state.peek() == PreviewState::Current
            }
        };
        if !allowed {
            return;
        }
        let Some(values) = history.write().navigate(action) else {
            return;
        };
        // Supersede file reads and delayed replies before remounting. Wait
        // for the new form to validate its seed before enabling downloads.
        ticket += 1;
        last.set(None);
        state.set(PreviewState::Preparing);
        external.set(None);
        form_seed.set((reset_id + 1, values));
    };
    let catalog = models.clone();
    let open = move |e: FormEvent| {
        let Some(file) = e.files().into_iter().next() else {
            return;
        };
        ticket += 1;
        let request = *ticket.peek();
        feedback.set("Checking configuration…".into());
        let models = catalog.clone();
        spawn(async move {
            // Opening installs a new editor whose first frame is revision 1.
            let result = configuration::open(file, &models, ticket, request, 1).await;
            if request != *ticket.peek() {
                return;
            }
            match result {
                Err(message) => feedback.set(message),
                Ok((next, preview)) => {
                    let replace = if !variations.peek().is_empty() {
                        cad_workspace::projects::confirm(
                            "Open this configuration? Your edits and named variations will be cleared.",
                        )
                    } else {
                        !*dirty.peek()
                            || cad_workspace::projects::confirm(
                                "Replace your current edits with this configuration?",
                            )
                    };
                    if replace {
                        switch.call((next, Some(preview)));
                    } else {
                        feedback.set(String::new());
                    }
                }
            }
        });
    };
    let entry = models[index].clone();
    let download = move |_| {
        let saved = history.peek();
        if *state.peek() == PreviewState::Current
            && let Some(p) = saved.current()
            && let Err(message) = configuration::download(&entry, &p.values)
        {
            feedback.set(message);
        }
    };
    let provider = match descriptor.identity.source.as_str() {
        "mucad-wasm-0.7.1" => "µcad 0.7.1 · Browser preview",
        _ => "µcad 0.5.1 · Local preview",
    };
    let preview = history.read().current().cloned();
    let mesh = preview.as_ref().map(|p| p.mesh.clone());
    let status = state().message();
    let current = state() == PreviewState::Current;
    let pending = matches!(state(), PreviewState::Preparing | PreviewState::Updating);
    // History navigation advances the edit counter and reuses a frame revision.
    let revision = mesh.as_ref().map_or(0, |g| g.0.bodies()[0].mesh.revision);
    rsx! {
        main{class:"studio bg-base-100 text-base-content text-sm","data-theme":"light",
            "data-current":"{current}","data-revision":"{revision}","data-edit":"{sequence}",
            "data-positions":if debug {mesh.as_ref().map(|g|serde_json::json!(g.0.bodies()[0].mesh.positions).to_string())},
            header{class:"col-span-full flex flex-wrap items-center justify-between gap-2 border-b border-base-300 px-4 py-2",
                if models.len()>1{
                    h1{class:"sr-only","{descriptor.name}"}
                    label{class:"flex items-center gap-2 font-semibold","Model"
                        for key in [picker()] {
                            select{key:"{key}",class:"select select-sm w-44",aria_label:"Model",
                                onchange:move |e|if let Ok(next)=e.value().parse(){
                                    if variations.peek().is_empty() || cad_workspace::projects::confirm(
                                        "Switch models? Your edits and named variations will be cleared."
                                    ){
                                        switch.call((next,None))
                                    }else{
                                        // Recreate just the select to undo the browser's selection.
                                        picker += 1;
                                    }
                                },
                                for (i,item) in models.iter().enumerate(){
                                    option{value:"{i}",selected:i==index,"{item.model.descriptor().name}"}
                                }
                            }
                        }
                    }
                    span{class:"text-xs text-base-content/80 mr-auto","Switching models resets edits."}
                }else{
                    h1{class:"text-lg font-bold","{descriptor.name}"}
                }
                span{class:"text-xs","{provider}"}
                if models[index].definition.is_some(){
                    div{class:"flex gap-2",
                        configuration::Picker{id:"open-config",label:"Open JSON",description:"Open configuration JSON",
                            ticket:ticket(),disabled:pending,onchange:open}
                        button{class:"btn btn-sm",disabled:!current,onclick:download,
                            "Download JSON"}
                    }
                }
            }
            aside{class:"inputs border-r border-base-300 p-4",
                if !feedback.read().is_empty(){
                    p{id:"config-message",role:"status",class:"mb-3 text-sm break-words","{feedback}"}
                }
                div{class:"flex flex-wrap items-center justify-between gap-2",
                    h2{class:"panel-title",{icon(Icon::Sliders)}"Parameters"}
                    div{class:"join",role:"group",aria_label:"Preview history",
                        button{id:"preview-undo",class:"btn btn-sm join-item",
                            title:"Undo (Ctrl or ⌘ + Z)",aria_keyshortcuts:"Control+Z Meta+Z",
                            disabled:!current || !history.read().can_undo(),
                            onclick:move |_|navigate(Action::Undo),"Undo"}
                        button{id:"preview-redo",class:"btn btn-sm join-item",
                            title:"Redo (Ctrl or ⌘ + Shift + Z)",aria_keyshortcuts:"Control+Shift+Z Meta+Shift+Z Control+Y",
                            disabled:!current || !history.read().can_redo(),
                            onclick:move |_|navigate(Action::Redo),"Redo"}
                    }
                }
                p{class:"mt-1 mb-4 text-sm text-base-content/80","{descriptor.description}"}
                DescriptorForm{model:model.clone(),value:seed,reset_id,external:external(),
                    onchange:move |_|{},onstate:submit}
                if let Some(d)=&models[index].derived {
                    div { class:"mt-4 border-t border-base-300 pt-3 wrap-anywhere",
                        div { class:"flex flex-wrap items-baseline justify-between gap-x-2",
                            span { id:"derived-label", "{d.label}" }
                            output { id:"derived-length", class:"font-semibold tabular-nums",
                                aria_labelledby:"derived-label", aria_describedby:"derived-formula",
                                if let Some(p)=preview.as_ref().filter(|_|current) {
                                    {d.display(p)}
                                } else { "—" }
                            }
                        }
                        p { id:"derived-formula", class:"mt-1 text-xs text-base-content/80", "{d.formula}" }
                    }
                }
                variations::Variations{items:variations,pins,current:preview.clone().filter(|_|current),
                    onapply:move |p|navigate(Action::Apply(p))}
            }
            if mesh.is_none() && state().can_restore(){
                article{class:"grid place-content-center p-4 text-white","Check the dimensions to see a preview."}
            }else{
                views::Stage {view,reserved_views:if (view.multi)(){3}else{1},engine,
                    mesh:mesh.clone(),ghost:pins.ghost(current),overlay:Default::default(),trial,selection,whole:true,
                    busy:false,debug,valid:current,stale:false,
                    onpick:move |event:views::PickEvent|selection.set(event.hit),
                    ondimension:move |_|{},onmanipulate:move |_|{}}
            }
            aside{class:"output border-l border-base-300 p-4 min-[741px]:grid-cols-[minmax(0,1fr)_minmax(14rem,1fr)]!",
                section {
                    h2{class:"panel-title",{icon(Icon::Ruler)}
                        if current || mesh.is_none() {"Preview measurements"} else {"Last valid preview"}
                    }
                    if let Some(p)=&preview{
                        {let [x,y,z]=p.size();rsx!{
                            dl{class:"mt-4 grid gap-4",
                                div{dt{class:"text-xs","Overall size"}dd{class:"font-semibold",
                                    "{x:.2} × {y:.2} × {z:.2} mm"}}
                                div{dt{class:"text-xs","Mesh volume"}dd{id:"volume",class:"text-xl font-semibold","{p.volume:.2} mm³"}}
                                div{dt{class:"text-xs","Triangles"}dd{"{p.mesh.0.bodies()[0].mesh.triangles.len()}"}}
                            }
                        }}
                    }
                }
                div{class:"min-w-0",
                    comparison::Comparison{entry:models[index].clone(),pins,frames,open_feedback:feedback,
                        current:preview.filter(|_|current),
                        onrestore:move |p|navigate(Action::Apply(p))}
                    p{class:"mt-5 border-t border-base-300 pt-4 text-xs leading-relaxed",
                        "Measurements come from the preview mesh. Exact solid export and print preparation are unavailable."}
                }
            }
            footer{class:"col-span-full flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-base-300 bg-base-100 px-4",
                output{role:"status","{status}"}
                if !current && mesh.is_some(){
                    span{id:"stale-preview",class:"max-sm:sr-only","Showing the last valid preview."}
                    if state().can_restore(){
                        button{class:"btn btn-sm",onclick:move |_|navigate(Action::Restore),
                            title:"Restore all parameters from the displayed preview",
                            {icon(Icon::History)} "Restore last valid"}
                    }
                }
            }
        }
    }
}
