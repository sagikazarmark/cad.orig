//! Isolated display-only host. No document library, editor or export job.
use cad_documents::solid_inputs::{Proposal, SolidInputs, package::Template};
use cad_runtime::{CadEngine, FailureKind, use_cad_engine};
use cad_workspace::{Icon, icon, views};
use dioxus::prelude::*;
use dioxus_parameters::{DescriptorForm, Draft, DraftId, Findings, FormModel, Validity};
use dioxus_viewport::Geometry;
use parameters::{Diagnostic, descriptor::ModelIdentity};
use serde_json::Value;
use std::rc::Rc;

fn main() {
    cad_workspace::launch(app);
}

#[derive(Clone)]
struct Loaded {
    inputs: Rc<SolidInputs>,
    model: FormModel,
    initial: Value,
    review: Option<(String, Rc<str>)>,
}

const PLATE: &str = include_str!("../../../examples/templates/mount.json");

fn template(text: &str) -> Result<Loaded, Diagnostic> {
    let package = Template::read(text.as_bytes())?;
    Ok(Loaded {
        model: FormModel::new(package.inputs().descriptor().clone())?,
        initial: package.initial().clone(),
        review: Some((package.notice().into(), text.into())),
        inputs: Rc::new(package.into_inputs()),
    })
}

// Only the fixture or package chooses the published IDs. The editor below
// knows neither the shape nor the names of individual fields.
fn fixture() -> Result<Loaded, Diagnostic> {
    if cad_workspace::query().has("template") {
        return template(PLATE);
    }
    let source = serde_json::from_str(include_str!("../../../examples/sketch/mount.json"))
        .map_err(|e| Diagnostic::error("", "example.source", e.to_string()))?;
    let inputs = SolidInputs::new(
        &source,
        ModelIdentity {
            source: "native".into(),
            id: "mount".into(),
            revision: "1".into(),
        },
        "Mounting plate",
        "The bore center stays 12 mm from the right edge as the plate width changes.",
        &[
            ("width", "width"),
            ("height", "height"),
            ("thickness", "depth"),
            ("diameter", "dia"),
        ],
    )?;
    let model = FormModel::new(inputs.descriptor().clone())?;
    Ok(Loaded {
        initial: inputs.descriptor().defaults.clone(),
        inputs: Rc::new(inputs),
        model,
        review: None,
    })
}

fn app() -> Element {
    let engine = use_cad_engine();
    let mut opening = use_signal(|| 0usize);
    let mut installed = use_signal(fixture);
    rsx! {
        for generation in [opening()] {
            Editor {key:"{generation}",engine, generation, installed,
                replace:move |next| {
                    engine.clear_display();
                    installed.set(Ok(next));
                    opening += 1;
                }}
        }
    }
}

struct Submission {
    id: DraftId,
    values: Value,
    proposal: Result<Proposal, Diagnostic>,
}

#[component]
fn Editor(
    engine: CadEngine,
    generation: usize,
    installed: Signal<Result<Loaded, Diagnostic>>,
    replace: EventHandler<Loaded>,
) -> Element {
    let Loaded {
        inputs,
        model,
        initial,
        review,
    } = match use_hook(|| installed.peek().clone()) {
        Ok(pair) => pair,
        Err(issue) => return rsx! {p {role:"alert","{issue.message}"}},
    };
    let mut problem = use_signal(|| None::<Diagnostic>);
    let mut raw = use_signal(|| {
        review
            .as_ref()
            .map(|(_, text)| text.to_string())
            .unwrap_or_default()
    });
    let debug = use_hook(|| cad_workspace::query().has("debug"));
    let view = views::use_view();
    let measurement = use_signal(Default::default);
    let mut selection = use_signal(|| None);
    let trial = use_signal(|| None);
    let mut submitted = use_signal(|| None::<Submission>);
    let mut accepted = use_signal(|| None::<(Value, Vec<(String, f64)>)>);
    let mut last = use_signal(|| None::<DraftId>);
    let evaluator = inputs.clone();
    let submit = move |draft: Draft| {
        // Applying CAD findings changes validity without changing the edit.
        if *last.peek() == Some(draft.id) {
            return;
        }
        last.set(Some(draft.id));
        selection.set(None);
        if draft.validity != Validity::Valid {
            engine.generate(None);
            submitted.set(None);
            return;
        }
        let previous = accepted.peek();
        let proposal =
            evaluator.evaluate(&draft.values, previous.as_ref().map(|(values, _)| values));
        match &proposal {
            Ok(next) => engine.display(next.design.clone(), false),
            Err(_) => engine.generate(None),
        }
        submitted.set(Some(Submission {
            id: draft.id,
            values: draft.values,
            proposal,
        }));
    };
    use_effect(move || {
        if let Some(Submission {
            values,
            proposal: Ok(next),
            ..
        }) = &*submitted.read()
            && engine.showing(&next.design, false)
        {
            accepted.set(Some((values.clone(), next.derived_mm.clone())));
        }
    });
    let current = submitted.read();
    let proposal = current.as_ref().and_then(|s| s.proposal.as_ref().ok());
    let ready = proposal.is_some_and(|p| engine.showing(&p.design, false));
    let external = current.as_ref().and_then(|s| {
        let issues = match &s.proposal {
            Err(issue) => vec![issue.clone()],
            Ok(_) => engine
                .modeling_diagnostics()
                .into_iter()
                .map(|issue| {
                    inputs.project(issue, &s.values, accepted.read().as_ref().map(|(v, _)| v))
                })
                .collect(),
        };
        (!issues.is_empty()).then_some(Findings { id: s.id, issues })
    });
    let descriptor = model.descriptor();
    let mesh = engine.preview().map(Geometry);
    let invalid = external.is_some() || engine.failure() == Some(FailureKind::InvalidParameters);
    let status = if ready {
        "Preview current"
    } else if invalid {
        "Check dimensions"
    } else if engine.failure().is_some() {
        "Preview failed"
    } else {
        "Updating preview…"
    };
    let manifest = engine.manifest();
    let volume = manifest["parts"][0]["volume_mm3"].as_f64();
    // On the acceptance render the effect above has not necessarily run yet.
    // Keep the measurements and mesh on the same revision even for that frame.
    let previous = accepted.read();
    let readings = if ready {
        proposal.map(|p| &p.derived_mm)
    } else {
        previous.as_ref().map(|(_, readings)| readings)
    };
    rsx! {
        main {class:"studio bg-base-100 text-base-content text-sm","data-theme":"light",
            "data-opening":"{generation}", "data-current":"{ready}",
            "data-engine":debug.then(|| engine.diagnostics()),
            "data-positions":if debug {mesh.as_ref().and_then(|g|g.0.bodies().first()).map(|b|serde_json::json!(b.mesh.positions).to_string())},
            header {class:"col-span-full flex flex-wrap items-center border-b border-base-300 px-4 py-2",
                h1 {class:"font-bold text-lg","{descriptor.name}"}
                button {class:"btn btn-sm ml-auto",onclick:move |_|match fixture() {
                    Ok(next) => replace.call(next),
                    Err(issue) => problem.set(Some(issue)),
                },"Reopen original"}
            }
            aside {class:"inputs border-r border-base-300 p-4",
                h2 {class:"panel-title",{icon(Icon::Sliders)}"Parameters"}
                p {class:"mt-1 mb-3 text-sm text-base-content/80","{descriptor.description}"}
                DescriptorForm {model:model.clone(),value:initial,
                    external, onchange:move |_|{},onstate:submit}
            }
            views::Stage {view,measurement,reserved_views:if (view.multi)(){3}else{1},engine,
                mesh:mesh.clone(),overlay:Default::default(),trial,selection,whole:false,
                busy:false,debug,valid:!invalid,stale:false,
                onpick:move |event:views::PickEvent|selection.set(event.hit),
                ondimension:move |_|{},onmanipulate:move |_|{}}
            aside {class:"output border-l border-base-300 p-4",
                section {
                    h2 {class:"panel-title", {icon(Icon::Ruler)}
                        if ready {"Preview measurements"} else {"Last valid preview"}
                    }
                    if let Some(volume) = volume {
                        dl {class:"grid gap-3 mt-4 tabular-nums",
                            if let Some(derived) = readings {
                                for (label,value) in derived {
                                    div {dt {class:"text-xs text-base-content/75","{label}"}
                                        dd {class:"text-xl font-semibold","{value:.2} mm"}}
                                }
                            }
                            div {dt {class:"text-xs text-base-content/75","Volume"}
                                dd {class:"text-xl font-semibold","{volume:.2} mm³"}}
                        }
                    } else {p {class:"mt-2","No measurements yet."}}
                }
                section {class:"manufacture mt-5 border-t border-base-300 pt-4",
                    h2 {class:"panel-title","Input overrides"}
                    if let Some(p) = proposal {
                        if p.overrides == serde_json::json!({}) {
                            p {class:"mt-2 text-base-content/75","Using original values."}
                        }
                        pre {id:"overrides", class:"text-xs mt-2 whitespace-pre-wrap break-all",
                            {serde_json::to_string_pretty(&p.overrides).unwrap_or_default()}}
                    } else {p {class:"mt-2","Waiting for valid dimensions."}}
                }
                if let Some((notice,text)) = review {
                    details {class:"mt-5 border-t border-base-300 pt-4",
                        summary {class:"cursor-pointer font-semibold","Review template"}
                        p {class:"my-2 text-xs wrap-anywhere","{notice}"}
                        textarea {aria_label:"Template JSON",class:"textarea w-full font-mono text-xs",rows:"8",
                            "value":text.to_string(),oninput:move |event|raw.set(event.value())}
                        button {class:"btn btn-sm mt-2",onclick:move |_| {
                            match template(&raw.peek()) {
                                Ok(next) => replace.call(next),
                                Err(issue) => problem.set(Some(issue)),
                            }
                        },"Load template"}
                    }
                }
                if let Some(issue) = problem() {
                    p {role:"alert","data-code":issue.code,class:"mt-2 wrap-anywhere text-error","{issue.path} {issue.message}"}
                }
            }
            footer {class:"col-span-full flex flex-wrap items-center gap-2 border-t border-base-300 bg-base-100 px-4 text-sm",
                output {role:"status",class:"font-semibold","{status}"}
                if !ready && mesh.is_some() {span {id:"stale-preview","Showing the last valid preview."}}
                if !invalid && engine.failure().is_some() {
                    p {role:"alert","{engine.status()}"}
                    button {class:"btn btn-sm",onclick:move |_|engine.restart(),"Retry"}
                }
            }
        }
    }
}
