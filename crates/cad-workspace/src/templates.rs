//! Standalone template openings never enter the catalog, project or tab map.
use crate::{
    files,
    projects::{Desk, confirm},
    services::Application,
};
use cad_documents::solid_inputs::{Proposal, package::Template};
use cad_runtime::{CadEngine, use_cad_engine};
use dioxus::prelude::*;
use dioxus_parameters::{DescriptorForm, Draft, DraftId, Findings, FormModel, Validity};
use parameters::{Design, Diagnostic};
use serde_json::Value;
use std::rc::Rc;

#[derive(Clone)]
pub struct Installed {
    package: Rc<Template>,
    model: FormModel,
}

impl PartialEq for Installed {
    fn eq(&self, other: &Self) -> bool {
        self.model == other.model
    }
}

impl Installed {
    pub fn new(package: Template) -> Result<Self, Diagnostic> {
        let model = FormModel::new(package.inputs().descriptor().clone())?;
        Ok(Self {
            package: Rc::new(package),
            model,
        })
    }

    pub fn package(&self) -> &Template {
        &self.package
    }
}

pub(crate) struct Session {
    installed: Installed,
    values: Value,
    previous: Design,
    original: Option<Design>,
}

impl Desk {
    pub fn in_template(self) -> bool {
        self.template.read().is_some()
    }

    fn can_leave_template(self) -> bool {
        let session = self.template.peek();
        let Some(s) = session.as_ref() else {
            return true;
        };
        (!self.pending() && s.values == *s.installed.package.initial())
            || confirm("Discard template changes? Cancel to download the variant first.")
    }

    pub(crate) fn close_template(mut self) {
        if self.prepare.active() || !self.can_leave_template() {
            return;
        }
        let previous = self.template.take();
        if let Some(s) = previous {
            self.activate(s.previous);
            self.original.set(s.original);
        }
    }

    fn install_template(mut self, installed: Installed, design: Design) {
        if self.application() != Application::Customizer
            || self.prepare.active()
            || self.library.active()
            || !self.can_leave_template()
        {
            return;
        }
        if !self.in_template() && (self.draft() || self.retaining_configuration()) {
            self.message
                .set("Finish or cancel the current edit before opening a template.".into());
            return;
        }
        let (previous, original) = self
            .template
            .take()
            .map(|s| (s.previous, s.original))
            .unwrap_or_else(|| (self.design.peek().clone(), self.original.peek().clone()));
        self.activate(design);
        self.template.set(Some(Session {
            values: installed.package.initial().clone(),
            installed,
            previous,
            original,
        }));
    }

    pub(crate) fn save_variant(mut self) {
        let result = (|| {
            let session = self.template.peek();
            let s = session.as_ref().ok_or("Template closed")?;
            let package = s.installed.package();
            let proposal = package
                .inputs()
                .evaluate(&s.values, None)
                .map_err(|d| d.message)?;
            if self.pending()
                || self.prepare.active()
                || self
                    .engine
                    .retained_build(&proposal.design, false)
                    .is_none()
            {
                return Err("Wait for a valid preview before saving.".to_owned());
            }
            download(package, &s.values, "variant.cad-template.json")
        })();
        match result {
            Ok(()) => self
                .feedback
                .set("Download started: variant.cad-template.json".into()),
            Err(message) => self.message.set(message),
        }
    }
}

pub fn download(package: &Template, values: &Value, name: &str) -> Result<(), String> {
    let bytes = package.variant(values).map_err(|d| d.message)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "Invalid template encoding")?;
    files::save_text(name, text).map_err(|_| "Could not download the template.".into())
}

/// Hold one display-only worker across replacements so local variants can
/// reopen offline. Release it when returning to the previous design.
#[component]
pub(crate) fn Opening(desk: Desk, mut checking: Signal<Option<(u64, Installed)>>) -> Element {
    let probe = use_cad_engine();
    rsx! {
        for (ticket,installed) in checking().filter(|(id,_)|*id==(desk.import_id)()) {
            CheckOpening{key:"{ticket}",desk,ticket,installed,probe,done:move |_|checking.set(None)}
        }
    }
}

/// Check each distinct advertised configuration before replacing the
/// retained job. Any intervening edit, import or Prepare invalidates the ticket.
#[component]
fn CheckOpening(
    desk: Desk,
    ticket: u64,
    installed: Installed,
    probe: CadEngine,
    done: EventHandler<()>,
) -> Element {
    let checks = use_hook(|| {
        let package = installed.package();
        let d = package.inputs().descriptor();
        let mut values = vec![("Defaults".to_owned(), d.defaults.clone())];
        for preset in &d.presets {
            if !values.iter().any(|(_, v)| v == &preset.values) {
                values.push((format!("Preset {}", preset.name), preset.values.clone()));
            }
        }
        values.retain(|(_, v)| v != package.initial());
        values.push(("Opening values".into(), package.initial().clone()));
        Rc::new(values)
    });
    let mut index = use_signal(|| 0usize);
    let mut active = use_signal(|| None);
    let total = checks.len();
    use_drop(move || probe.clear_display());
    use_effect(move || {
        if *desk.import_id.read() != ticket {
            return;
        }
        let mut message = desk.message;
        let (label, values) = &checks[index()];
        let Some((check, design)) = active() else {
            match installed.package.inputs().evaluate(values, None) {
                Err(issue) => {
                    message.set(issue.message);
                    done.call(());
                }
                Ok(p) => active.set(Some((probe.validate_display(p.design.clone()), p.design))),
            }
            return;
        };
        match check.result(&design) {
            None => return,
            Some(Err(e)) => message.set(format!("{label}: {e}")),
            Some(Ok(())) if index() + 1 < total => {
                index += 1;
                active.set(None);
                return;
            }
            Some(Ok(())) => desk.install_template(installed.clone(), design),
        }
        done.call(());
    });
    rsx! {span {role:"status","Checking template {index()+1} of {total}…"}}
}

#[component]
pub(crate) fn Inputs(desk: Desk, mount: usize) -> Element {
    let Some(installed) = desk.template.read().as_ref().map(|s| s.installed.clone()) else {
        return rsx! {};
    };
    let d = installed.model.descriptor();
    let mut pending = desk.pending;
    let mut current = desk.template;
    let mut import_id = desk.import_id;
    let mut first = use_signal(|| true);
    rsx! {
        h1{id:"parameters",class:"panel-title wrap-anywhere",tabindex:"-1","{d.name}"}
        p{class:"my-2 text-sm wrap-anywhere","{d.description}"}
        details {class:"my-3 text-xs wrap-anywhere",
            summary{class:"cursor-pointer","Template details"}
            p{"{d.identity.source} / {d.identity.id} · revision {d.identity.revision}"}
            p{"{installed.package.notice()}"}
            p{"Variants include the full construction. Keep a private copy."}
        }
        Form {installed:installed.clone(),engine:desk.engine,
            onedit:move |(values,design):(Value,Option<Design>)|{
                if *desk.revision_key.peek()!=mount || desk.prepare.active(){return;}
                let initial=first.replace(false);
                if initial && design.as_ref()==Some(&*desk.design.peek()){return;}
                import_id+=1;
                if let Some(s)=current.write().as_mut() {s.values=values;} else {return;}
                pending.set(design.is_none());
                if let Some(next)=design {desk.build(next,false);}
                else {desk.engine.generate(None);}
            }}
    }
}

struct Submission {
    id: DraftId,
    values: Value,
    proposal: Result<Proposal, Diagnostic>,
}

/// Both Studio's publication preview and Customizer use the same draft,
/// native validation and worker diagnostic mapping.
#[component]
pub fn Form(
    installed: Installed,
    engine: CadEngine,
    onedit: EventHandler<(Value, Option<Design>)>,
) -> Element {
    let mut submitted = use_signal(|| None::<Submission>);
    let mut accepted = use_signal(|| None::<Value>);
    let mut last = use_signal(|| None::<DraftId>);
    use_effect(move || {
        if let Some(Submission {
            values,
            proposal: Ok(next),
            ..
        }) = &*submitted.read()
            && (engine.showing(&next.design, false) || engine.accepted_job(&next.design).is_some())
        {
            accepted.set(Some(values.clone()));
        }
    });
    let current = submitted.read();
    let external = current.as_ref().and_then(|s| {
        let issues = match &s.proposal {
            Err(issue) => vec![issue.clone()],
            Ok(_) => engine
                .modeling_diagnostics()
                .into_iter()
                .map(|issue| {
                    installed
                        .package
                        .inputs()
                        .project(issue, &s.values, accepted.read().as_ref())
                })
                .collect(),
        };
        (!issues.is_empty()).then_some(Findings { id: s.id, issues })
    });
    let derived = current
        .as_ref()
        .and_then(|s| s.proposal.as_ref().ok())
        .filter(|p| engine.showing(&p.design, false) || engine.accepted_job(&p.design).is_some())
        .map(|p| p.derived_mm.clone())
        .unwrap_or_default();
    let package = installed.package;
    rsx! {
        DescriptorForm {model:installed.model,value:package.initial().clone(),external,onchange:move |_|{},
            onstate:move |draft:Draft|{
                if last.replace(Some(draft.id))==Some(draft.id){return;}
                if draft.validity!=Validity::Valid {
                    submitted.set(None);
                    onedit.call((draft.values,None));
                    return;
                }
                let proposal=package.inputs().evaluate(&draft.values,accepted.peek().as_ref());
                onedit.call((draft.values.clone(),proposal.as_ref().ok().map(|p|p.design.clone())));
                submitted.set(Some(Submission{id:draft.id,values:draft.values,proposal}));
            }}
        if !derived.is_empty(){
            dl {class:"mt-4 grid gap-2 border-t border-base-300 pt-3 text-sm",
                for (label,value) in derived {
                    div {class:"flex justify-between gap-2",dt{class:"wrap-anywhere","{label}"} dd{class:"shrink-0 font-semibold","{value:.2} mm"}}
                }
            }
        }
    }
}
