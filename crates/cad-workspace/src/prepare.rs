//! Bind a Prepare opening to a retained job and one project document.
use crate::projects::{Library, PlanTarget};
use cad_prepare::{Part, Plan};
use cad_runtime::{CadEngine, ExportFormat};
use dioxus::prelude::*;
use dioxus_prepare::{Actions, Availability, Source, Workspace};
use parameters::Design;
use std::rc::Rc;

struct Launch {
    id: u64,
    download_only: bool,
    job: (u32, u32),
    target: PlanTarget,
    label: Option<fn(&Part) -> Option<String>>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Host {
    active: Signal<Option<Launch>>,
    generation: Signal<u64>,
    library: Library,
    engine: CadEngine,
    design: Signal<Design>,
}

pub fn use_prepare(
    generation: Signal<u64>,
    library: Library,
    engine: CadEngine,
    design: Signal<Design>,
) -> Host {
    Host {
        active: use_signal(|| None),
        generation,
        library,
        engine,
        design,
    }
}

impl Host {
    pub fn active(self) -> bool {
        self.active.read().is_some()
    }

    pub fn open(self, label: Option<fn(&Part) -> Option<String>>) {
        self.open_with_policy(label, false);
    }

    pub fn open_with_policy(
        mut self,
        label: Option<fn(&Part) -> Option<String>>,
        download_only: bool,
    ) {
        if self.active() || !self.engine.can_export() {
            return;
        }
        let Some(job) = self.engine.accepted_job(&self.design.peek()) else {
            return;
        };
        let target = self.library.manufacturing();
        if !self.library.matches_plan(&target, &self.design.peek()) {
            return;
        }
        // Supersede pending file reads, local opens and startup restore
        // before any async measurement can complete.
        self.generation += 1;
        self.library.1.set(String::new());
        let id = *self.generation.peek();
        self.active.set(Some(Launch {
            id,
            download_only,
            job,
            target,
            label,
        }));
        if self.engine.stock().is_none() {
            self.engine.export(ExportFormat::Stock, None);
        }
    }

    fn check(self, id: u64) -> Result<PlanTarget, String> {
        let design = self.design.read();
        self.active
            .read()
            .as_ref()
            .filter(|launch| {
                launch.id == id
                    && *self.generation.read() == id
                    && self.engine.accepted_job(&design) == Some(launch.job)
                    && self.library.matches_plan(&launch.target, &design)
            })
            .map(|launch| launch.target.clone())
            .ok_or_else(|| "Plan source changed".into())
    }

    fn close(mut self, id: u64) {
        if self
            .active
            .peek()
            .as_ref()
            .is_none_or(|launch| launch.id != id)
        {
            return;
        }
        if self.check(id).is_ok() && self.engine.stock().is_none() {
            self.engine.cancel_stock();
        }
        self.active.set(None);
        crate::focus::focus(
            if self.engine.can_export() {
                "prepare"
            } else {
                "projects"
            }
            .into(),
        );
    }

    fn update(
        mut self,
        id: u64,
        change: impl FnOnce(&PlanTarget, Design) -> Result<(), String>,
    ) -> Result<(), String> {
        let target = self.check(id)?;
        if self.active.peek().as_ref().is_some_and(|s| s.download_only) {
            return Err("This opening supports plate downloads only.".into());
        }
        change(&target, (self.design)())?;
        // A first save promotes a standalone design. Accept exactly our
        // own in-memory transition without remounting either workspace.
        self.active.write().as_mut().unwrap().target = self.library.manufacturing();
        Ok(())
    }
}

#[component]
pub fn Panel(host: Host, reserved_views: u32, budget_mib: u32) -> Element {
    let active = host.active.read();
    let Some(launch) = active.as_ref() else {
        return rsx! {};
    };
    let id = launch.id;
    let engine = host.engine;
    let message = if host.check(id).is_err() {
        "Plan source changed. Reopen Prepare.".to_owned()
    } else if let Some(data) = engine.stock() {
        return rsx! { Measured { key:"{id}", host, id, data, reserved_views, budget_mib } };
    } else {
        format!("Measuring manufacturing geometry · {}", engine.status())
    };
    rsx! {
        div {class:"p-8",
            button {class:"btn",onmounted:move |e|async move{let _=e.set_focus(true).await;},
                onclick:move |_|host.close(id),"Back to Design"}
            p { "{message}" }
        }
    }
}

#[component]
fn Measured(host: Host, id: u64, data: Rc<str>, reserved_views: u32, budget_mib: u32) -> Element {
    let source = use_hook(|| {
        let target = host.check(id).ok()?;
        let stock = serde_json::from_str(&data).ok()?;
        let mut source =
            Source::new(id, target.document, target.revision, stock, target.saved).ok()?;
        if let Some(label) = host.active.peek().as_ref()?.label {
            source = source.with_labels(label);
        }
        let manifest = host.engine.manifest();
        let design = host.design.peek();
        if design.model == "assembly" {
            source = source.with_labels(|part| {
                let id = manifest["instances"][part.instance]["id"].as_str()?;
                let item = design.parameters["instances"]
                    .as_array()?
                    .iter()
                    .find(|i| i["id"] == id)?;
                Some(item["name"].as_str()?.to_owned())
            });
        } else if design.model == "washer" || design.model == "solid-part" {
            source =
                source.with_labels(|_| Some(crate::projects::design_name(&design.model).into()));
        }
        Some(Rc::new(source))
    });
    let engine = host.engine;
    let library = host.library;
    let repair =
        use_hook(|| host.design.peek().model == "enclosure" && library.incomplete_hardware());
    let mut checking = use_signal(|| false);
    let project_name = use_signal(|| {
        format!(
            "{} · print plan",
            crate::projects::design_name(&host.design.peek().model)
        )
    });
    let actions = Actions {
        preview: use_callback(move |()| host.check(id).ok().and_then(|_| engine.preview())),
        rescue: use_callback(move |()| {
            host.update(id, |target, design| library.rescue_plan(target, &design))
        }),
        save: use_callback(move |(plan, local)| {
            host.update(id, |target, design| {
                library.store_plan(target, design, plan, local, &project_name.peek())
            })
        }),
        delete: use_callback(move |plan| {
            host.update(id, |target, design| {
                library.delete_plan(target, &design, &plan)
            })
        }),
        backup: use_callback(move |()| {
            if host.check(id).is_ok() && library.active() {
                if library.incomplete_hardware() {
                    let mut feedback = library.1;
                    feedback.set("Backup paused. Complete all three hardware measurements or clear them in Design, then retry.".into());
                } else {
                    library.backup();
                }
            }
        }),
        export: use_callback(move |(plan, only): (Plan, Option<u32>)| {
            let Ok(target) = host.check(id) else { return };
            if !*checking.peek()
                && engine.can_export()
                && plan.document == target.document
                && plan.revision == target.revision
            {
                let ext = if only.is_some() {
                    ExportFormat::Plate
                } else {
                    ExportFormat::Plates
                };
                let scope = only.map_or_else(|| "plates".to_string(), |n| format!("plate-{n}"));
                let count = plan
                    .copies
                    .iter()
                    .filter(|c| c.included && (only.is_none() || c.plate == only))
                    .count();
                let body = serde_json::to_string(&(plan, only)).unwrap();
                // Stable, non-security filename discriminator for this layout.
                let key = body.bytes().fold(0x811c9dc5u32, |h, b| {
                    (h ^ u32::from(b)).wrapping_mul(0x01000193)
                });
                checking.set(true);
                let mut feedback = library.1;
                feedback.set(String::new());
                spawn(async move {
                    let allowed = library.check_head(true).await;
                    checking.set(false);
                    if host.check(id).is_ok() && engine.can_export() {
                        let mut name = format!(
                            "{}-{count}pcs-{key:08x}-{scope}",
                            library.output_name(&host.design.peek())
                        );
                        if allowed
                            && let Some(mark) =
                                library.check_fit(&host.design.peek(), &engine.manifest())
                        {
                            name.push_str(mark);
                            let body = if mark.is_empty() {
                                body
                            } else {
                                format!("{mark}\n{body}")
                            };
                            engine.export_named(ext, Some(body), Some(name));
                        } else {
                            feedback.set(
                                "Download cancelled. Review the saved revision and fit before continuing."
                                    .into(),
                            );
                        }
                    }
                });
            }
        }),
        close: use_callback(move |()| host.close(id)),
    };
    let Some(source) = source else {
        return rsx! {div{class:"p-8",
            p{"Invalid manufacturing response. Reload the matching app and worker."}
            button{class:"btn",onmounted:move |e|async move{let _=e.set_focus(true).await;},
                onclick:move |_|host.close(id),"Back to Design"}
        }};
    };
    let availability = if checking() {
        Availability::Busy("Checking saved revision…".into())
    } else if engine.can_export() {
        Availability::Ready
    } else if engine.failure().is_some() {
        Availability::Failed(engine.status())
    } else {
        Availability::Busy(engine.status())
    };
    let project_status = library.plan_status();
    let download_only = host.active.read().as_ref().is_some_and(|s| s.download_only);
    let identity = library.source_title(&host.design.read());
    let fit = library.fit(&host.design.read(), &engine.manifest());
    let check_pairs = (host.design.read().model == "assembly"
        && matches!(fit, cad_documents::fit::Fit::Unchecked(_)))
    .then(|| EventHandler::new(move |()| engine.export(ExportFormat::Interference, None)));
    let conflict = fit.warning().map(|message| {
        if matches!(fit, cad_documents::fit::Fit::Conflict(_)) {
            format!("Fit conflict · {message}")
        } else {
            message.to_owned()
        }
    });
    let fit_clear = matches!(fit, cad_documents::fit::Fit::Clear);
    let feedback = (library.1)();
    let incomplete = host.design.read().model == "enclosure" && library.incomplete_hardware();
    rsx! {
        if repair {
            div{class:"limit-warning hardware-repair",role:"alert",
                p{if incomplete {"Complete the measurements to save or back up. Clear them in Design."}
                else {"Save the plan or retry your backup."}}
                for (i,key) in ["Width","Depth","Height"].into_iter().enumerate(){
                    label{class:"text-xs","{key} · mm"
                        input{id:"repair-{i}",class:"input input-sm w-full",r#type:"number",min:"0.001",max:"2000",step:"any",
                            value:"{library.hardware().0[i]}",aria_invalid:library.hardware_axes()[i].is_none(),
                            oninput:move |e|{
                                let mut fields=library.hardware().0;
                                fields[i]=e.value();
                                library.edit_hardware(fields);
                                let mut feedback=library.1;
                                feedback.set(String::new());
                            }}
                    }
                }
            }
        }
        Workspace { source, actions, availability, project_status, persistence:library.persistence(),project_name, reserved_views, budget_mib,download_only,identity,feedback,conflict,check_pairs,fit_clear }
    }
}
