//! Browser lifetime of the active design, retained CAD job and project library.
use crate::{assembly, measure::Measurement, prepare, projects, views};
use cad_runtime::use_cad_engine;
use dioxus::prelude::*;
use parameters::Design;

#[wasm_bindgen::prelude::wasm_bindgen(module = "/src/editor.js")]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=editCopy)]
    pub(crate) fn edit_copy(json: &str, destination: &str) -> bool;
    #[wasm_bindgen::prelude::wasm_bindgen(js_name=receiveCopy)]
    fn receive_copy() -> Option<String>;
}

/// Fixed at boot. Query flags cannot grant an editor the app doesn't own.
#[derive(Clone, Copy, PartialEq)]
pub enum Application {
    Customizer,
    Studio { parts: bool },
}

#[derive(Clone, Copy, PartialEq)]
pub enum Editor {
    Inspect,
    Configure,
    Solid,
    Assembly,
}

impl Application {
    pub fn solid_editing(self) -> bool {
        matches!(self, Self::Studio { parts: true })
    }

    pub fn editor(self, model: &str) -> Editor {
        match model {
            "assembly" => Editor::Assembly,
            "solid-part" if self.solid_editing() => Editor::Solid,
            "solid-part" => Editor::Inspect,
            _ if self == Self::Customizer && cad_documents::family(model).is_some() => {
                Editor::Configure
            }
            _ => Editor::Inspect,
        }
    }
}

pub fn use_desk(
    application: Application,
    default_model: &str,
    blank: bool,
    onreset: Callback<()>,
) -> projects::Desk {
    let model = use_hook(|| crate::query().get("model"));
    let copying = use_hook(|| {
        !blank
            && crate::query().has("copy")
            && (application.solid_editing() || application == Application::Customizer)
    });
    let resuming = use_hook(|| !blank && !copying && crate::query().has("resume"));
    let restore = model.is_none() && !blank && !copying && !resuming;
    let requested = use_hook(|| {
        resuming
            .then(receive_copy)
            .flatten()
            .and_then(|v| serde_json::from_str::<(String, String, u32)>(&v).ok())
            .filter(|(id, doc, rev)| {
                *rev > 0
                    && [id, doc]
                        .iter()
                        .all(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            })
    });
    let payload = use_hook(move || copying.then(receive_copy).flatten());
    let document = use_hook(|| {
        payload
            .as_ref()
            .filter(|_| crate::query().has("document"))
            .and_then(|v| cad_documents::project::Project::parse(v.as_bytes()).ok())
            .filter(|p| {
                p.documents.len() == 1
                    && matches!(
                        application.editor(&p.current().design.model),
                        Editor::Solid | Editor::Configure
                    )
            })
    });
    let copy = use_hook(|| {
        if let Some(p) = &document {
            return Some((p.current().name.clone(), p.current().design.clone()));
        }
        payload
            .as_ref()
            .and_then(|v| serde_json::from_str::<(String, Design)>(v).ok())
            .filter(|(_, d)| {
                matches!(
                    application.editor(&d.model),
                    Editor::Solid | Editor::Configure
                )
            })
            .and_then(|(name, d)| cad_documents::project::checked(d).ok().map(|d| (name, d)))
    });
    let filename = use_signal(|| copy.as_ref().map(|(name, _)| name.clone()));
    let message = use_signal(|| {
        if copying && copy.is_none() {
            "The editor copy was unavailable. This is the default design. Use Open JSON to load a downloaded design.".to_string()
        } else if resuming && requested.is_none() {
            "The project link expired. Open your saved project from Projects.".to_string()
        } else {
            String::new()
        }
    });
    let feedback = use_signal(String::new);
    let engine = use_cad_engine().with_download_feedback(feedback);
    let view = views::use_view();
    let design = use_signal(move || {
        let catalog = cad_documents::catalog();
        let initial = copy.map(|(_, d)| d).unwrap_or_else(|| {
            catalog
                .iter()
                .find(|s| Some(s.id) == model.as_deref())
                .or_else(|| catalog.iter().find(|s| s.id == default_model))
                .expect("registered application default")
                .defaults
                .clone()
        });
        if !blank {
            engine.generate(Some(initial.clone()));
        }
        initial
    });
    let import_id = use_signal(|| 0u64);
    let exploded = use_signal(|| false);
    let selection = use_signal(|| None);
    let whole = use_signal(|| false);
    let hidden = use_signal(Vec::<String>::new);
    let target = use_signal(|| Some(String::new()));
    let revision_key = use_signal(|| 0usize);
    use_context_provider(|| crate::focus::Mount(revision_key));
    let original = use_signal(|| None::<Design>);
    let library = projects::Library(
        use_signal(move || projects::State::session(document)),
        feedback,
    );
    let prepare = prepare::use_prepare(import_id, library, engine, design);
    let desk = projects::Desk {
        application,
        design,
        library,
        engine,
        message,
        import_id,
        selection,
        whole,
        target,
        exploded,
        measurement: use_signal(Measurement::default),
        pending: use_signal(|| false),
        assembly: assembly::use_workspace(),
        onreset,
        view,
        prepare,
        feedback,
        hidden,
        revision_key,
        original,
        filename,
        template: use_signal(|| None),
        tabs: use_signal(Default::default),
    };

    use_hook(move || {
        desk.list(restore);
        if let Some((id, doc, rev)) = requested {
            desk.load_document(id, false, true, Some((doc, rev)));
        }
    });
    // Keep an edited standalone configuration available during a rebuild,
    // even if the form has been reset to defaults. Retire the copy only
    // once the worker accepts this opening's replacement.
    use_effect(move || {
        if application == Application::Customizer && !desk.library.active() && !desk.in_template() {
            let current = design.read();
            if desk.tabs.read().contains_key(&current.model)
                && engine.accepted_job(&current).is_some()
            {
                let mut tabs = desk.tabs;
                tabs.write().remove(&current.model);
            }
        }
    });
    // A cancellable preview never owns a document revision or recovery slot.
    use_effect(move || {
        if (desk.pending)()
            && application == Application::Customizer
            && desk.library.awaiting_change(&design.read())
            && application.editor(&design.read().model) == Editor::Configure
            && !desk.transitioning()
            && engine.accepted_job(&design.read()).is_some()
        {
            let mut desk = desk;
            match desk.library.finish_change(&design.peek()) {
                Ok(()) => desk.pending.set(false),
                Err(e) => {
                    desk.message.set(e);
                    engine.set_draft(true);
                }
            }
        }
    });
    desk
}

use crate::projects::{Desk, confirm, consent};
use dioxus_viewport::{Orientation, Pose};

pub enum Intent {
    Resume(Design),
    Create(Design),
    Import(Design),
    Fork(Design),
}

impl Desk {
    pub fn application(self) -> Application {
        self.application
    }

    pub fn preview_plain(self) -> Option<dioxus_viewport::Geometry> {
        self.preview(None::<fn(&serde_json::Value, &mut [preview::Body])>)
    }

    pub fn preview(
        self,
        decorate: Option<impl FnOnce(&serde_json::Value, &mut [preview::Body])>,
    ) -> Option<dioxus_viewport::Geometry> {
        views::visible_geometry(
            self.engine,
            &self.hidden.read(),
            &self.assembly().hidden.read(),
            (self.exploded)(),
            decorate,
        )
    }

    pub fn pending(self) -> bool {
        (self.pending)() || self.assembly().pending()
    }

    pub fn edited_slot(self, model: &str) -> bool {
        let current = self.design.peek();
        self.tabs.peek().contains_key(model)
            || (current.model == model
                && !cad_documents::catalog()
                    .iter()
                    .any(|s| s.defaults == *current))
    }

    pub(crate) fn reset(mut self) {
        self.template.set(None);
        self.assembly().reset();
        self.pending.set(false);
        self.hidden.set(Vec::new());
        self.original.set(None);
        self.whole.set(false);
        self.exploded.set(false);
        self.message.set(String::new());
        self.feedback.set(String::new());
        self.target.set(Some(String::new()));
        self.onreset.call(());
    }

    pub(crate) fn activate(mut self, next: Design) {
        self.filename.set(None);
        self.import_id += 1;
        self.revision_key += 1;
        self.reset();
        // Even equal inputs in different documents get distinct worker tickets.
        self.engine.open(next.clone());
        self.design.set(next);
    }

    pub fn open(mut self, intent: Intent) {
        self.import_id += 1;
        if self.prepare.active() || self.library.deleting() || self.in_template() {
            return;
        }
        let resume = matches!(intent, Intent::Resume(_));
        let fork = matches!(intent, Intent::Fork(_));
        let import = matches!(intent, Intent::Import(_));
        if !resume && !import && self.application != Application::Customizer {
            return;
        }
        let next = match intent {
            Intent::Resume(d) | Intent::Create(d) | Intent::Import(d) | Intent::Fork(d) => d,
        };
        if self.library.active() {
            if fork {
                self.fork();
            } else if !import || !self.library.local() || !embedded(&next) || consent() {
                self.add(next);
            }
            return;
        }
        let current = self.design.peek().clone();
        let switching = current.model != next.model;
        if resume && !switching {
            return;
        }
        let edited = !cad_documents::catalog()
            .iter()
            .any(|s| s.defaults == current);
        let replacing = if switching || self.tabs.peek().contains_key(&next.model) {
            self.tabs
                .peek()
                .get(&next.model)
                .is_some_and(|d| d.design != next || d.hardware.iter().any(|v| !v.is_empty()))
        } else {
            edited && current != next
                || current.model == "enclosure"
                    && self.library.hardware().0.iter().any(|v| !v.is_empty())
        };
        if ((self.draft() || self.retaining_configuration())
            && !confirm("Discard the unfinished input? Cancel to correct it first."))
            || (!resume
                && replacing
                && !confirm(
                    "Replace this generator’s design in this tab? Cancel to download its JSON first from the toolbar or Projects.",
                ))
        {
            return;
        }
        if switching {
            self.remember();
            if current.model == "enclosure" {
                self.library.discard_hardware();
            }
            self.view.camera.set(Pose::oriented(Orientation::Isometric));
        }
        let retained = self.tabs.peek().contains_key(&current.model);
        let previous = self.tabs.write().remove(&next.model);
        if let Some(tab) = previous.filter(|_| resume) {
            self.activate(tab.design);
            if self.design.peek().model == "enclosure" {
                self.library.edit_hardware(tab.hardware);
            }
            self.filename.set(tab.filename);
            self.feedback.set("Reopened from this tab".into());
            return;
        }
        if next.model == "enclosure" {
            self.library.edit_hardware(Default::default());
        }
        self.activate(next);
        if fork {
            self.original.set(Some(current));
        }
        if switching && retained {
            self.feedback.set("Previous design kept in this tab".into());
        }
    }

    pub fn publish(mut self, next: Design, committed: bool) -> bool {
        self.import_id += 1;
        if self.application.editor(&next.model) != Editor::Configure
            || self.prepare.active()
            || self.library.deleting()
            || next.model != self.design.peek().model
        {
            return false;
        }
        if let Some(error) = cad_documents::validate(&next)
            .into_iter()
            .find(|d| !d.warning)
        {
            self.message.set(error.message);
            return false;
        }
        // Layout commands have already been applied to their undo history.
        if let Err(e) = self.library.accept(&next) {
            self.message.set(e);
            return false;
        }
        self.build(next, committed);
        true
    }

    fn publish_validated(mut self, next: Design, committed: bool) -> bool {
        if let Err(e) = self.library.check_change(&next) {
            self.message.set(e);
            return false;
        }
        self.pending.set(self.library.awaiting_change(&next));
        self.build(next, committed);
        true
    }

    pub(crate) fn build(mut self, next: Design, committed: bool) {
        self.message.set(String::new());
        self.selection.set(None);
        // Layout definitions can be renumbered when recipes split or disappear.
        // Visibility is scoped to the geometry that supplied those IDs.
        self.hidden.set(Vec::new());
        self.measurement.set(Default::default());
        self.target.set(Some(String::new()));
        if committed {
            self.engine.commit(next.clone());
        } else {
            self.engine.generate(Some(next.clone()));
        }
        self.design.set(next);
    }

    pub fn form_edit(mut self, next: Design, committed: bool, fallback: &Design) {
        if self.application.editor(&next.model) != Editor::Configure
            || self.design.peek().model != next.model
            || next.model != fallback.model
            || self.prepare.active()
            || self.library.deleting()
        {
            return;
        }
        self.import_id += 1;
        if *self.design.peek() == next && !*self.pending.peek() {
            return;
        }
        self.hidden.set(vec![]);
        if !self.library.active() && next != *fallback {
            self.remember_design(fallback);
        }
        if cad_documents::validate(&next).iter().any(|d| !d.warning) {
            self.message.set(String::new());
            self.selection.set(None);
            self.target.set(Some(String::new()));
            self.engine.generate(None);
            self.design.set(next);
        } else if self.publish_validated(next, committed) {
            if !self.library.active() && *self.design.peek() == *fallback {
                self.tabs.write().remove(&self.design.peek().model);
            }
            self.engine.set_draft(false);
        } else {
            // The form still holds unaccepted text. Block save and export until repaired.
            self.pending.set(true);
            self.engine.set_draft(true);
        }
    }
}

pub fn embedded(design: &Design) -> bool {
    design.model == "assembly"
        && design.parameters["definitions"]
            .as_array()
            .is_some_and(|defs| {
                defs.iter()
                    .any(|d| d["component"]["model"] == "step-reference")
            })
}
