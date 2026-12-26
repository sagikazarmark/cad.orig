//! Private µcad preview. The form receives a data-only descriptor and sends
//! canonical numeric drafts to the native launcher or the browser worker.
use cad_workspace::{Icon, icon, views};
use dioxus::prelude::*;
use dioxus_parameters::{DescriptorForm, Draft, DraftId, Findings, FormModel, Validity};
use dioxus_viewport::Geometry;
use parameters::{Diagnostic, descriptor::ModelDescriptor};
use preview::{Packet, Scene};
use serde_json::Value;
use std::rc::Rc;

fn main() {
    cad_workspace::launch(app);
}

fn app() -> Element {
    let mut selected = use_signal(|| 0usize);
    let loaded = use_resource(move || async {
        let descriptors: Vec<ModelDescriptor> =
            document::eval("return window.microcadModels ?? [window.microcadDescriptor];")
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
            .map(FormModel::new)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|issue| issue.message)
    });
    match &*loaded.read() {
        None => rsx! {p{role:"status","Loading dimensions…"}},
        Some(Err(message)) => rsx! {p{role:"alert",class:"p-5","{message}"}},
        Some(Ok(models)) => {
            let names: Vec<_> = models.iter().map(|m| m.descriptor().name.clone()).collect();
            let count = names.len();
            // Replace the whole editor, including outstanding tasks, measurements
            // and selection. No mesh can migrate to a different form installation.
            rsx! {
                for index in [selected()] {
                    Editor{key:"{index}",model:models[index].clone(),index,names:names.clone(),
                        switch:move |next:usize| if next<count {selected.set(next)}}
                }
            }
        }
    }
}

#[derive(Clone)]
struct Preview {
    mesh: Geometry,
    volume: f64,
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
    let scene = Scene::try_single(packet).map_err(|_| failed())?;
    Ok(Preview {
        mesh: Geometry(Rc::new(scene)),
        volume,
    })
}

#[component]
fn Editor(
    model: FormModel,
    index: usize,
    names: Vec<String>,
    switch: EventHandler<usize>,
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
    let mut accepted = use_signal(|| None::<Preview>);
    let mut external = use_signal(|| None::<Findings>);
    let mut status = use_signal(|| "Preparing preview…");
    let model_id = model.descriptor().identity.id.clone();
    let submit = move |draft: Draft| {
        let id = draft.id;
        if last.replace(Some(id)) == Some(id) {
            return;
        }
        sequence += 1;
        let revision = *sequence.peek();
        external.set(None);
        selection.set(None);
        if draft.validity != Validity::Valid {
            status.set("Check dimensions");
            return;
        }
        status.set("Updating preview…");
        let model_id = model_id.clone();
        spawn(async move {
            let reply = render(&model_id, draft.values, revision).await;
            if *last.peek() != Some(id) {
                return;
            }
            match reply {
                Ok(preview) => {
                    accepted.set(Some(preview));
                    status.set("Preview current");
                }
                Err(issue) => {
                    status.set("Preview rejected");
                    external.set(Some(Findings {
                        id,
                        issues: vec![issue],
                    }));
                }
            }
        });
    };
    let descriptor = model.descriptor();
    let provider = match descriptor.identity.source.as_str() {
        "mucad-wasm-0.7.1" => "µcad 0.7.1 · Browser preview",
        _ => "µcad 0.5.1 · Local preview",
    };
    let preview = accepted();
    let mesh = preview.as_ref().map(|p| p.mesh.clone());
    let current = mesh
        .as_ref()
        .is_some_and(|g| g.0.bodies()[0].mesh.revision == sequence());
    rsx! {
        main{class:"studio bg-base-100 text-base-content text-sm","data-theme":"light",
            "data-current":"{current}","data-revision":"{sequence}",
            "data-positions":if debug {mesh.as_ref().map(|g|serde_json::json!(g.0.bodies()[0].mesh.positions).to_string())},
            header{class:"col-span-full flex flex-wrap items-center justify-between gap-2 border-b border-base-300 px-4 py-2",
                if names.len()>1{
                    h1{class:"sr-only","{descriptor.name}"}
                    label{class:"flex items-center gap-2 font-semibold","Model"
                        select{class:"select select-sm w-44",aria_label:"Model",
                            onchange:move |e|if let Ok(next)=e.value().parse(){switch.call(next)},
                            for (i,name) in names.iter().enumerate(){
                                option{value:"{i}",selected:i==index,"{name}"}
                            }
                        }
                    }
                    span{class:"text-xs text-base-content/80 mr-auto","Switching models resets edits."}
                }else{
                    h1{class:"text-lg font-bold","{descriptor.name}"}
                }
                span{class:"text-xs","{provider}"}
            }
            aside{class:"inputs border-r border-base-300 p-4",
                h2{class:"panel-title",{icon(Icon::Sliders)}"Parameters"}
                p{class:"mt-1 mb-4 text-sm text-base-content/80","{descriptor.description}"}
                DescriptorForm{model:model.clone(),value:descriptor.defaults.clone(),external:external(),
                    onchange:move |_|{},onstate:submit}
            }
            if mesh.is_none() && (external.read().is_some() || status()=="Check dimensions"){
                article{class:"grid place-content-center p-4 text-white","Check the dimensions to see a preview."}
            }else{
                views::Stage {view,reserved_views:if (view.multi)(){3}else{1},engine,
                    mesh:mesh.clone(),overlay:Default::default(),trial,selection,whole:true,
                    busy:false,debug,valid:current,stale:false,
                    onpick:move |event:views::PickEvent|selection.set(event.hit),
                    ondimension:move |_|{},onmanipulate:move |_|{}}
            }
            aside{class:"output border-l border-base-300 p-4",
                section {
                    h2{class:"panel-title",{icon(Icon::Ruler)}
                        if current || mesh.is_none() {"Preview measurements"} else {"Last valid preview"}
                    }
                    if let Some(p)=preview{
                        {let [a,b]=p.mesh.0.bounds();rsx!{
                            dl{class:"mt-4 grid gap-4",
                                div{dt{class:"text-xs","Overall size"}dd{class:"font-semibold",
                                    {format!("{:.2} × {:.2} × {:.2} mm",b[0]-a[0],b[1]-a[1],b[2]-a[2])}}}
                                div{dt{class:"text-xs","Mesh volume"}dd{id:"volume",class:"text-xl font-semibold","{p.volume:.2} mm³"}}
                                div{dt{class:"text-xs","Triangles"}dd{"{p.mesh.0.bodies()[0].mesh.triangles.len()}"}}
                            }
                        }}
                    }
                }
                p{class:"mt-5 border-t border-base-300 pt-4 text-xs leading-relaxed",
                    "Measurements come from the preview mesh. Exact solid export and print preparation are unavailable."}
            }
            footer{class:"col-span-full flex items-center gap-3 border-t border-base-300 bg-base-100 px-4",
                output{role:"status","{status}"}
                if !current && mesh.is_some(){span{id:"stale-preview","Showing the last valid preview."}}
            }
        }
    }
}
