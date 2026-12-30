//! Edits stay local until the worker has checked this exact revision.
use super::*;
use cad_runtime::Validation;
use parameters::Design;
use wasm_bindgen::closure::Closure;

pub(super) struct EditRequest {
    pub select: String,
    pub command: Command,
    pub first: Option<(Document, String)>,
}

impl EditRequest {
    pub fn request<'a>(&self, state: &'a State) -> Result<Request<'a>, String> {
        Ok(match &self.first {
            Some((doc, id)) => Request::First(doc.clone(), id.clone()),
            None => Request::Edit(
                state.session.as_ref().ok_or("Create a part first")?,
                self.command.clone(),
            ),
        })
    }
}

fn describe(message: String, doc: Option<&Document>) -> String {
    let Some(doc) =
        doc.filter(|d| d.has_profiles() || d.history.iter().any(|f| f.op.role() == Role::Sketch))
    else {
        return message;
    };
    let Some((_, reason)) = message
        .split_once(": ")
        .filter(|(prefix, _)| prefix.starts_with("Modeling error"))
        .or_else(|| message.split_once(" · "))
    else {
        return message;
    };
    let Some((id, _)) = reason.split_once(':') else {
        return message;
    };
    let id = id.to_owned();
    affected_message(message, doc, &id)
}

pub(super) fn affected_message(message: String, doc: &Document, id: &str) -> String {
    let Ok(plan) = doc.compile() else {
        return message;
    };
    let mut changed = std::collections::BTreeSet::from([id.to_string()]);
    plan.include_consumers(&mut changed);
    let labels = names(
        doc,
        doc.history
            .iter()
            .filter(|f| changed.contains(&f.id))
            .map(|f| f.id.clone()),
    );
    if labels.is_empty() {
        message
    } else {
        format!("{message} · Affects: {labels}")
    }
}

pub(super) struct Proposal {
    edit: EditRequest,
    expected: Authority,
    source: Design,
    candidate: Design,
    import: u64,
    was_draft: bool,
    drawing: Option<drawing::Pending>,
    validation: Validation,
}

impl Ui {
    pub(super) fn stage(
        mut self,
        action: Option<Action>,
        drawing: Option<(String, drawing::Pending)>,
    ) -> Result<(), String> {
        if self.checking.peek().is_some() {
            return Err("Geometry check in progress".into());
        }
        let blank = *self.blank.peek();
        let ui = self;
        let mut s = self.state.write();
        s.error.clear();
        if action.is_none() && s.form.options.cutter == "Surface hole" && !s.form.hole.accepted {
            return Err("Confirm the new reader requirement before applying the hole.".into());
        }
        if let Some(input) = &s.form.input
            && (action.is_some() || drawing.is_some() || !input.current(ui, &s))
        {
            return Err(finish::STALE.into());
        }
        let (mut select, command, first) = if let Some(pick) = self.pick.peek().as_ref() {
            if action.is_some() || drawing.is_some() {
                return Err("Cancel the selection first.".into());
            }
            pick.command(ui, &s)?
        } else {
            s.prepare(blank, action)?
        };
        let drawing = drawing.map(|(id, guard)| {
            select = id;
            guard
        });
        let edit = EditRequest {
            select,
            command,
            first: first.map(|doc| (doc, projects::new_id())),
        };
        let candidate = self
            .desk
            .preview_part(&s.expected, edit.request(&s)?)
            .map_err(|e| {
                // First-solid IDs can overlap any previous document in this tab.
                describe(
                    e,
                    s.session.as_ref().filter(|_| !blank).map(Session::document),
                )
            })?;
        let was_draft = *self.draft.peek();
        self.desk.engine.set_draft(true);
        self.draft.set(true);
        if self.pick.peek().is_none() && s.form.input.is_none() {
            self.desk.import_id += 1;
        }
        let validation = self.validator.validate_display(candidate.clone());
        self.checking.set(Some(Proposal {
            edit,
            expected: s.expected.clone(),
            source: self.desk.design.peek().clone(),
            candidate,
            import: *self.desk.import_id.peek(),
            was_draft,
            drawing,
            validation,
        }));
        Ok(())
    }

    fn publish(mut self, edit: EditRequest, validation: Validation) -> Result<(), String> {
        let mut s = self.state.write();
        let first = edit.first.is_some();
        s.publish(self.desk, edit, validation)?;
        self.pick.set(None);
        if first {
            self.created
                .set(Some((*self.desk.revision_key.peek(), s.notice.clone())));
        }
        self.drawing.set(None);
        self.draft.set(false);
        self.blank.set(false);
        self.panel.set("Inspector");
        focus_properties();
        Ok(())
    }

    fn restore(mut self, was_draft: bool, drawing: Option<drawing::Pending>, error: String) {
        self.draft.set(was_draft);
        self.desk.engine.set_draft(was_draft || *self.blank.peek());
        if let Some(drawing) = drawing {
            drawing.reject(error);
        } else {
            self.state.write().error = error;
            self.panel.set("Inspector");
            focus("part-error".into());
        }
    }

    pub(super) fn stop_check(mut self) {
        let proposal = self.checking.write().take();
        if let Some(p) = proposal {
            p.validation.cancel();
            self.restore(
                p.was_draft,
                p.drawing,
                "Check cancelled. No changes applied.".into(),
            );
        }
    }

    pub(super) fn check_result(mut self) {
        let result = {
            let pending = self.checking.read();
            let Some(p) = pending.as_ref() else { return };
            let Some(result) = p.validation.result(&p.candidate) else {
                return;
            };
            result
        };
        let p = self.checking.write().take().unwrap();
        let current = *self.desk.design.peek() == p.source
            && *self.desk.import_id.peek() == p.import
            && self.desk.authority() == p.expected
            && self.state.peek().expected == p.expected
            && self.state.peek().revision == p.edit.command.expected_revision
            && *self.blank.peek() == p.edit.first.is_some()
            && *self.draft.peek()
            && !self.desk.prepare.active()
            && !self.desk.library.deleting()
            && self
                .state
                .peek()
                .form
                .input
                .as_ref()
                .is_none_or(|input| input.current(self, &self.state.peek()))
            && self
                .pick
                .peek()
                .as_ref()
                .is_none_or(|pick| pick.current(self, &self.state.peek()))
            && p.drawing.is_none_or(|draft| draft.current(self));
        if !current {
            self.restore(
                p.was_draft,
                p.drawing,
                "The part changed. Cancel and reopen the edit.".into(),
            );
        } else if let Err(reason) = result {
            let advice = match p.edit.command.action {
                Action::Undo => "Undo was not applied. The current part is unchanged.",
                Action::Redo => "Redo was not applied. The current part is unchanged.",
                Action::Batch { .. } if !p.was_draft => "The current part is unchanged.",
                Action::Batch { .. } if reason.starts_with("Modeling error:") => {
                    "Edit the proposal or cancel."
                }
                Action::Batch { .. } => "Retry or cancel the edit.",
            };
            let reason = describe(reason, Document::open(&p.candidate).ok().as_ref());
            self.restore(p.was_draft, p.drawing, format!("{reason} · {advice}"));
        } else if let Err(error) = self.publish(p.edit, p.validation) {
            self.restore(p.was_draft, p.drawing, error);
        }
    }
}

// Keep the sketch (and its local history) mounted under this native dialog.
#[component]
pub(super) fn Progress(ui: Ui) -> Element {
    let mut listener = use_signal(|| None::<Closure<dyn Fn(web_sys::Event)>>);
    let stop = use_callback(move |()| ui.stop_check());
    use_drop(move || {
        if let Some(el) = element("profile-check")
            && let Some(callback) = listener.peek().as_ref()
        {
            let _ =
                el.remove_event_listener_with_callback("cancel", callback.as_ref().unchecked_ref());
        }
    });
    rsx! {
        dialog{id:"profile-check",class:"m-auto rounded-box bg-base-100 text-base-content p-4",
            aria_label:"Check geometry",
            onmounted:move |_|{
                let Some(dialog)=element("profile-check").and_then(|el|el.dyn_into::<web_sys::HtmlDialogElement>().ok()) else {return};
                let callback=Closure::<dyn Fn(web_sys::Event)>::new(move |e:web_sys::Event|{e.prevent_default();stop.call(());});
                if dialog.add_event_listener_with_callback("cancel",callback.as_ref().unchecked_ref()).is_err()
                    || dialog.show_modal().is_err(){ui.stop_check();}
                listener.set(Some(callback));
            },
            onkeydown:move |event|{
                event.stop_propagation();
                if event.key()==Key::Escape {
                    event.prevent_default();
                    if !event.is_auto_repeating(){ui.stop_check();}
                }
            },
            p{role:"status","Checking solid geometry…"}
            button{id:"cancel-check",class:"btn btn-sm mt-3",onclick:move |_|ui.stop_check(),"Cancel check"}
        }
    }
}
