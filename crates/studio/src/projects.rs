//! One mounted editor, one in-memory project. Only a completed transaction
//! advances `head`. Changes during a write require a second transaction.
use crate::assembly::Editor;
use dioxus::{dioxus_core::spawn_forever, prelude::*, web::WebEventExt};
use generators::project::{self, Kind, Project};
use parameters::Design;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen(module = "/src/store.js")]
extern "C" {
    fn storage(op: &str, id: &str, head: &JsValue, body: &str, name: &str) -> js_sys::Promise;
}

fn delay(ms: i32) -> js_sys::Promise {
    js_sys::Promise::new(&mut |resolve, reject| {
        if let Err(e) = web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
        {
            let _ = reject.call1(&JsValue::NULL, &e);
        }
    })
}
pub(super) fn new_id() -> String {
    let mut bytes = [0; 16];
    web_sys::window()
        .unwrap()
        .crypto()
        .unwrap()
        .get_random_values_with_u8_array(&mut bytes)
        .unwrap();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn project_route() -> Result<(), JsValue> {
    let w = web_sys::window().unwrap();
    let url = web_sys::Url::new(&w.location().href()?)?;
    url.search_params().delete("model");
    url.search_params().delete("new");
    w.history()?
        .replace_state_with_url(&JsValue::NULL, "", Some(&url.href()))
}
fn element(id: &str) -> Option<web_sys::HtmlElement> {
    web_sys::window()?
        .document()?
        .get_element_by_id(id)?
        .dyn_into()
        .ok()
}
fn focus_projects() {
    let cb = Closure::once_into_js(|| {
        if let Some(button) = element("projects") {
            let _ = button.focus();
        }
    });
    let _ = web_sys::window()
        .unwrap()
        .request_animation_frame(cb.unchecked_ref());
}
fn download_project(body: &str) -> Result<(), JsValue> {
    let a: web_sys::HtmlAnchorElement = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .create_element("a")?
        .dyn_into()?;
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("application/json");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(
        &js_sys::Array::of1(&body.into()),
        &options,
    )?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    a.set_href(&url);
    a.set_download("private.cadproject.json");
    a.click();
    spawn_forever(async move {
        let _ = JsFuture::from(delay(10_000)).await;
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    Ok(())
}

fn use_project_keys(warn: bool) {
    let keys = use_hook(|| {
        let doc = web_sys::window().unwrap().document().unwrap();
        let save = Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(|e: web_sys::KeyboardEvent| {
            if !e.is_composing()
                && !e.default_prevented()
                && (e.ctrl_key() || e.meta_key())
                && e.key().eq_ignore_ascii_case("s")
                && let Some(b) = element("project-shortcut")
            {
                e.prevent_default();
                b.click();
            }
        });
        doc.add_event_listener_with_callback("keydown", save.as_ref().unchecked_ref())
            .unwrap();
        std::rc::Rc::new((doc, save))
    });
    use_drop(move || {
        keys.0
            .remove_event_listener_with_callback("keydown", keys.1.as_ref().unchecked_ref())
            .unwrap()
    });
    use_unload_warning(warn);
}

pub(super) fn use_unload_warning(warn: bool) {
    let listener = use_hook(|| {
        std::rc::Rc::new(Closure::<dyn Fn(web_sys::BeforeUnloadEvent)>::new(
            |e: web_sys::BeforeUnloadEvent| {
                e.prevent_default();
                e.set_return_value("true");
            },
        ))
    });
    let set = move |on: bool| {
        let w = web_sys::window().unwrap();
        let cb = listener.as_ref().as_ref().unchecked_ref();
        if on {
            w.add_event_listener_with_callback("beforeunload", cb)
        } else {
            w.remove_event_listener_with_callback("beforeunload", cb)
        }
        .unwrap();
    };
    let remove = set.clone();
    use_drop(move || remove(false));
    use_effect(use_reactive!(|warn| set(warn)));
}
pub(super) fn confirm(text: &str) -> bool {
    web_sys::window()
        .unwrap()
        .confirm_with_message(text)
        .unwrap_or(false)
}
fn prompt(text: &str, default: &str) -> Option<String> {
    web_sys::window()
        .unwrap()
        .prompt_with_message_and_default(text, default)
        .ok()
        .flatten()
}
pub fn consent() -> bool {
    confirm(
        "Save locally in this profile and origin? This retains private names, embedded STEP files and original headers, including trash and one previous save. Browser data can be cleared. Download a separate private backup.",
    )
}
fn reason(error: JsValue) -> String {
    error
        .as_string()
        .unwrap_or_else(|| "Storage unavailable".into())
}

#[derive(Default)]
pub struct State {
    project: Option<Project>,
    local: bool,
    head: Option<JsValue>,
    serial: u64,
    dirty: bool,
    writing: bool,
    deleting: bool,
    error: Option<String>,
    notice: String,
    names: Vec<(String, String)>,
    list_epoch: u64,
    read_epoch: u64,
    open: bool,
    comparison: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Library(pub Signal<State>);

impl Library {
    pub fn manufacturing(self) -> (String, u32, Option<generators::prepare::Plan>) {
        if let Some(p) = &self.0.peek().project {
            let d = p.current();
            return (d.id.clone(), d.revision, d.plan.clone());
        }
        (new_id(), 1, None)
    }
    pub fn delete_plan(mut self, expected: &generators::prepare::Plan) -> Result<(), String> {
        {
            let mut s = self.0.write();
            if s.deleting {
                return Err("Project is being removed".into());
            }
            let p = s.project.as_mut().ok_or("Missing project")?;
            if p.current().plan.as_ref() != Some(expected) {
                return Err("Saved plan changed".into());
            }
            p.delete_plan();
        }
        self.changed(true);
        Ok(())
    }
    pub fn store_plan(
        mut self,
        design: Design,
        plan: generators::prepare::Plan,
        local: bool,
    ) -> Result<(), String> {
        let fresh = !self.active();
        if fresh && local && !consent() {
            return Err("Save cancelled".into());
        }
        {
            let mut s = self.0.write();
            if s.deleting {
                return Err("Project is being removed".into());
            }
            let clean = !s.dirty;
            if let Some(p) = s.project.as_mut() {
                if p.current().design != design {
                    return Err("Design changed".into());
                }
                if clean && p.current().plan.as_ref() == Some(&plan) {
                    return Ok(());
                }
                p.save_plan(plan)?;
            } else {
                let mut p = Project::new(
                    new_id(),
                    "Manufacturing",
                    plan.document.clone(),
                    "Design",
                    design,
                )?;
                p.save_plan(plan)?;
                s.project = Some(p);
                s.local = local;
                s.head = None;
                s.error = None;
                if local {
                    let _ = project_route();
                }
            }
        }
        self.changed(true);
        Ok(())
    }
    pub fn snapshots(self, models: &[&str]) -> Vec<(String, Design)> {
        let state = self.0.read();
        state
            .project
            .iter()
            .flat_map(|p| &p.documents)
            .filter(|d| !d.trashed && models.contains(&d.design.model.as_str()))
            .map(|d| (d.name.clone(), d.design.clone()))
            .collect()
    }
    pub fn active(self) -> bool {
        self.0.peek().project.is_some()
    }
    pub fn local(self) -> bool {
        self.0.peek().local
    }
    pub fn deleting(self) -> bool {
        self.0.read().deleting
    }
    pub fn accept(mut self, next: &Design) -> Result<(), String> {
        let changed = self
            .0
            .peek()
            .project
            .as_ref()
            .is_some_and(|p| p.current().design != *next);
        if changed {
            self.0
                .write()
                .project
                .as_mut()
                .unwrap()
                .commit(next.clone())?;
            self.changed(false);
        }
        Ok(())
    }
    pub fn check_change(self, next: &Design) -> Result<(), String> {
        let s = self.0.peek();
        if s.deleting {
            return Err("Project is being removed".into());
        }
        if let Some(mut p) = s.project.clone()
            && p.current().design != *next
        {
            p.commit(next.clone())?;
            if serde_json::to_vec(&p).map_err(|e| e.to_string())?.len()
                > generators::project::PROJECT_BYTES
            {
                return Err("Project exceeds 9 MiB".into());
            }
        }
        Ok(())
    }
    fn changed(mut self, now: bool) {
        let seq = {
            let mut s = self.0.write();
            s.comparison.clear();
            s.notice.clear();
            s.serial += 1;
            s.read_epoch += 1;
            s.dirty = true;
            if !s.local || s.error.is_some() {
                return;
            }
            s.serial
        };
        if now {
            self.save();
        } else {
            spawn_forever(async move {
                let _ = JsFuture::from(delay(180)).await;
                if self.0.peek().serial == seq {
                    self.save();
                }
            });
        }
    }
    pub fn save(mut self) {
        let (serial, id, request) = {
            let mut s = self.0.write();
            if !s.local || !s.dirty || s.writing || s.deleting {
                return;
            }
            s.writing = true;
            s.error = None;
            let p = s.project.as_ref().unwrap();
            let body = serde_json::to_string(p).unwrap();
            (
                s.serial,
                p.id.clone(),
                storage(
                    "save",
                    &p.id,
                    s.head.as_ref().unwrap_or(&JsValue::NULL),
                    &body,
                    &p.name,
                ),
            )
        };
        spawn_forever(async move {
            let result = JsFuture::from(request).await;
            let mut s = self.0.write();
            if s.project.as_ref().is_none_or(|p| p.id != id) {
                return;
            }
            s.writing = false;
            match result {
                Ok(token) => {
                    s.head = Some(token);
                    s.dirty = s.serial != serial;
                    let again = s.dirty;
                    let name = s.project.as_ref().unwrap().name.clone();
                    s.names.retain(|(key, _)| key != &id);
                    s.names.push((id, name));
                    s.list_epoch += 1;
                    drop(s);
                    if again {
                        self.save();
                    }
                }
                Err(e) => s.error = Some(reason(e)),
            }
        });
    }
    pub fn backup(self) {
        self.save();
        if let Some(p) = &self.0.peek().project
            && download_project(&serde_json::to_string(p).unwrap()).is_err()
        {
            let _ = web_sys::window()
                .unwrap()
                .alert_with_message("Backup download failed.");
        }
    }
    pub fn status(self, draft: bool) -> String {
        let s = self.0.read();
        let text = if let Some(error) = &s.error {
            format!("{error} · unsaved")
        } else if s.deleting {
            "Removing local data".into()
        } else if !s.local && s.notice.starts_with("Storage unavailable") {
            "Storage unavailable · session only".into()
        } else if !s.local {
            "Session only".into()
        } else if s.writing {
            "Saving…".into()
        } else if s.dirty {
            "Unsaved".into()
        } else {
            "Saved locally".into()
        };
        if draft {
            format!("Invalid or unfinished draft · {text}")
        } else {
            text
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Desk {
    pub editor: Editor,
    pub hidden: Signal<Vec<String>>,
    pub revision_key: Signal<usize>,
    pub original: Signal<Option<Design>>,
    // At most one standalone design per generator. Never serialize this map
    // into a project (it can contain unrelated private reference files).
    pub tabs: Signal<std::collections::BTreeMap<String, Design>>,
}

impl Desk {
    pub fn remember(mut self) {
        if self.library().active() {
            return;
        }
        let current = self.editor.design.peek();
        if generators::validate(&current).iter().any(|d| !d.warning) {
            return;
        }
        if generators::catalog().iter().any(|s| s.defaults == *current) {
            self.tabs.write().remove(&current.model);
        } else {
            self.tabs
                .write()
                .insert(current.model.clone(), current.clone());
        }
    }

    pub fn authority(self) -> generators::solid_part::editing::Authority {
        generators::solid_part::editing::Authority::capture(
            *self.revision_key.peek(),
            self.library().0.peek().project.as_ref(),
        )
    }

    pub fn preview_part(
        self,
        expected: &generators::solid_part::editing::Authority,
        request: generators::solid_part::editing::Request<'_>,
    ) -> Result<Design, String> {
        let state = self.library().0;
        let mut project = state.peek().project.clone();
        Ok(generators::solid_part::editing::accept(
            expected,
            *self.revision_key.peek(),
            &mut project,
            request,
        )?
        .design)
    }

    pub fn part(
        mut self,
        expected: &generators::solid_part::editing::Authority,
        request: generators::solid_part::editing::Request<'_>,
    ) -> Result<generators::solid_part::editing::Accepted, String> {
        use generators::solid_part::editing::{Request, accept};
        let first = matches!(request, Request::First(..));
        let mut state = self.library().0;
        let accepted = {
            let mut s = state.write();
            if s.deleting {
                return Err("Project is being removed".into());
            }
            accept(expected, *self.revision_key.peek(), &mut s.project, request)?
        };
        if first {
            if !self.library().active() && self.editor.design.peek().model != "solid-part" {
                self.remember();
            }
            if !self.library().active() {
                self.tabs.write().remove("solid-part");
            }
            self.editor.reset();
            self.hidden.set(vec![]);
            self.original.set(None);
            self.editor.target.set(Some(String::new()));
            self.editor.engine.open(accepted.design.clone());
        } else {
            self.editor.selection.set(None);
            self.editor.engine.set_draft(false);
            self.editor.engine.commit(accepted.design.clone());
        }
        self.editor.import_id += 1;
        self.editor.design.set(accepted.design.clone());
        self.editor.measurement.set(Default::default());
        if self.library().active() {
            self.library().changed(false);
        }
        Ok(accepted)
    }
    fn library(self) -> Library {
        self.editor.library
    }
    fn notice(self, text: impl Into<String>) {
        let mut state = self.library().0;
        let mut s = state.write();
        s.notice = text.into();
        s.open = true;
    }
    fn draft(self) -> bool {
        self.editor.pending()
            || self.editor.trial.peek().is_some()
            || generators::validate(&self.editor.design.peek())
                .iter()
                .any(|d| !d.warning)
    }
    fn can_leave(self) -> bool {
        let state = self.library().0;
        let s = state.peek();
        if s.writing || s.deleting {
            return false;
        }
        if self.draft()
            && !confirm("Discard the unfinished draft? Only committed values are retained.")
        {
            return false;
        }
        !s.dirty
            || confirm(
                "Discard unsaved project changes? Cancel to download a private rescue copy first.",
            )
    }
    fn display(mut self) {
        let design = self
            .library()
            .0
            .peek()
            .project
            .as_ref()
            .unwrap()
            .current()
            .design
            .clone();
        self.editor.import_id += 1;
        self.revision_key += 1;
        self.editor.reset();
        self.hidden.set(vec![]);
        self.original.set(None);
        self.editor.whole.set(false);
        self.editor.exploded.set(false);
        self.editor.message.set(String::new());
        self.editor.target.set(Some(String::new()));
        // Even equal inputs in different documents get distinct worker tickets.
        self.editor.engine.open(design.clone());
        self.editor.design.set(design);
    }
    fn install(self, p: Project, local: bool, head: Option<JsValue>) {
        if !self.library().active()
            && p.current().design != *self.editor.design.peek()
            && !self.draft()
        {
            self.remember();
        }
        let mut state = self.library().0;
        let new = head.is_none();
        {
            let mut s = state.write();
            s.read_epoch += 1;
            s.serial += 1;
            s.project = Some(p);
            s.head = head;
            s.local = local;
            s.dirty = new;
            s.error = None;
            s.comparison.clear();
            s.notice.clear();
        }
        self.display();
        if local {
            let _ = project_route();
            if new {
                self.library().save();
            }
        }
    }
    fn create(self, local: bool) {
        if !self.can_leave() || self.draft() {
            return;
        }
        let Some(name) = prompt("Project name", "New project") else {
            return;
        };
        let Some(title) = prompt("First document", "Nominal") else {
            return;
        };
        if local && !consent() {
            return;
        }
        match Project::new(new_id(), &name, new_id(), &title, (self.editor.design)()) {
            Ok(p) => self.install(p, local, None),
            Err(e) => self.notice(e),
        }
    }
    fn copy(self, local: bool) {
        if self.draft() || self.library().0.peek().writing || (local && !consent()) {
            return;
        }
        let Some(mut p) = self.library().0.peek().project.clone() else {
            return;
        };
        p.id = new_id();
        self.install(p, local, None);
    }
    fn ticket(mut self) -> (u64, u64) {
        self.editor.import_id += 1;
        let mut state = self.library().0;
        state.write().read_epoch += 1;
        let epoch = state.peek().read_epoch;
        (epoch, *self.editor.import_id.peek())
    }
    fn current(self, (epoch, id): (u64, u64)) -> bool {
        let state = self.library().0;
        let s = state.peek();
        s.read_epoch == epoch && *self.editor.import_id.peek() == id && !s.deleting && !s.writing
    }
    pub fn list(self, startup: bool) {
        let mut state = self.library().0;
        state.write().list_epoch += 1;
        let list = state.peek().list_epoch;
        let ticket = (state.peek().read_epoch, *self.editor.import_id.peek());
        spawn_forever(async move {
            let response = JsFuture::from(storage("list", "", &JsValue::NULL, "", "")).await;
            // Opening the panel requests a fresher list. It must not cancel
            // startup restore; an explicit selection or edit invalidates its
            // separate read ticket below.
            let latest = list == state.peek().list_epoch;
            if !latest && !startup {
                return;
            }
            let parsed = response.ok().and_then(|v| {
                serde_json::from_str::<(String, Vec<(String, String)>)>(&v.as_string()?).ok()
            });
            let Some((last, names)) = parsed else {
                if latest {
                    state.write().notice =
                        "Storage unavailable · use session only and download a backup".into();
                }
                return;
            };
            if latest {
                state.write().names = names;
            }
            if startup
                && !last.is_empty()
                && self.current(ticket)
                && !self.library().active()
                && !self.draft()
            {
                self.load(last, false, true);
            }
        });
    }
    fn load(self, id: String, previous: bool, startup: bool) {
        if !startup && !self.can_leave() {
            return;
        }
        if previous
            && !confirm(
                "Open the previous saved project as a separate session copy? The saved project stays unchanged.",
            )
        {
            return;
        }
        let ticket = self.ticket();
        spawn_forever(async move {
            let result = JsFuture::from(storage(
                if previous { "previous" } else { "load" },
                &id,
                &JsValue::NULL,
                "",
                "",
            ))
            .await;
            if !self.current(ticket) {
                return;
            }
            let read = |row: JsValue| {
                let body = js_sys::Array::from(&row)
                    .get(0)
                    .as_string()
                    .ok_or("Malformed record")?;
                let p = Project::parse(body.as_bytes())?;
                if p.id != id {
                    return Err("Wrong local identity".into());
                }
                Ok((p, row))
            };
            match result.map_err(reason).and_then(read) {
                Ok((mut p, head)) => {
                    if previous {
                        p.id = new_id();
                        self.install(p, false, None);
                        self.notice("Recovery · separate session copy. Download or save as copy.");
                    } else {
                        self.install(p, true, Some(head));
                        if !startup {
                            self.library().changed(true);
                        }
                    }
                }
                Err(e) => self.notice(format!("{e}. Try Previous save or import a backup.")),
            }
        });
    }
    fn import(self, file: web_sys::File, local: bool) {
        if !self.can_leave() {
            return;
        }
        if file.size() > project::PROJECT_BYTES as f64 {
            self.notice("Project exceeds 9 MiB");
            return;
        }
        let ticket = self.ticket();
        spawn_forever(async move {
            let result = JsFuture::from(file.array_buffer()).await;
            if !self.current(ticket) {
                return;
            }
            match result
                .map_err(reason)
                .and_then(|v| Project::parse(&js_sys::Uint8Array::new(&v).to_vec()))
            {
                Ok(mut p) => {
                    if local && !consent() {
                        return;
                    }
                    p.id = new_id();
                    self.install(p, local, None);
                }
                Err(e) => self.notice(e),
            }
        });
    }
    fn delete(self) {
        let mut state = self.library().0;
        if !self.can_leave()
            || !confirm(
                "Permanently remove this local project, trash and previous save? The current project stays in this tab only.",
            )
        {
            return;
        }
        let ticket = self.ticket();
        let request = {
            let mut s = state.write();
            if s.dirty || s.head.is_none() {
                return;
            }
            s.deleting = true;
            storage(
                "delete",
                &s.project.as_ref().unwrap().id,
                s.head.as_ref().unwrap(),
                "",
                "",
            )
        };
        spawn_forever(async move {
            let result = JsFuture::from(request).await;
            state.write().deleting = false;
            if !self.current(ticket) {
                return;
            }
            match result {
                Ok(_) => {
                    let mut s = state.write();
                    s.project.as_mut().unwrap().id = new_id();
                    s.head = None;
                    s.local = false;
                    s.dirty = true;
                    drop(s);
                    self.notice("Local project and previous save removed. Session only.");
                    self.list(false);
                }
                Err(e) => self.notice(reason(e)),
            }
        });
    }
    fn edit(self, op: impl FnOnce(&mut Project) -> Result<(), String>) {
        if self.draft() {
            self.notice("Apply or cancel the unfinished draft before changing documents.");
            return;
        }
        let mut state = self.library().0;
        let mut s = state.write();
        if s.deleting {
            return;
        }
        let Some(p) = s.project.as_mut() else { return };
        let old = p.active.clone();
        if let Err(e) = op(p) {
            s.notice = e;
            s.open = true;
            return;
        }
        let switched = old != p.active;
        drop(s);
        if switched {
            self.display();
        }
        self.library().changed(true);
    }
    pub fn add(self, d: Design) {
        self.edit(|p| p.add(new_id(), "New document", d));
    }
    pub fn fork(self) {
        self.edit(|p| p.derive(new_id(), "Editable assembly", Kind::Fork));
    }
}

#[component]
pub fn Switcher(desk: Desk, valid: bool, part_draft: bool, standalone_edited: bool) -> Element {
    let library = desk.library();
    let mut state = library.0;
    let s = state.read();
    let status = library.status(!valid);
    // Part drafts already have a separate status below the viewport.
    let valid = valid && !part_draft;
    let tabs = desk.tabs.read();
    let warn = s.dirty || s.writing || !valid || !tabs.is_empty() || standalone_edited;
    use_project_keys(warn);
    let waiting = s.writing || s.deleting;
    let current = s
        .project
        .as_ref()
        .map(|p| format!("{} · {}", p.name, p.current().name));
    rsx! {
        div {class:"project-switcher min-w-0 text-xs",
            if s.project.is_some(){
                button{id:"project-shortcut",hidden:true,onclick:move |_|{
                    if library.local(){library.save();}else{library.backup();}
                },"Save project"}
            }
            button{id:"projects",class:"btn btn-sm max-w-full",aria_expanded:"{s.open}",aria_controls:"library",
                onclick:move |_|{
                    let open=!state.peek().open;
                    state.write().open=open;
                    if open{desk.list(false);}
                },
                {crate::icon(crate::Icon::Projects)} "Projects"
                if let Some(title)=current {span {class:"hidden max-w-40 truncate sm:inline","{title}"}}
            }
            div{id:"save-status",role:"status",class:"wrap-anywhere","{status}"}
            if s.open {
                div{id:"library",role:"region",aria_label:"Projects",class:"fixed top-16 left-2 z-50 grid max-h-[78dvh] w-[min(26rem,94vw)] gap-3 overflow-auto rounded-box border border-base-300 bg-base-100 p-4 shadow-xl wrap-anywhere",
                    div{class:"flex items-center justify-between",
                        strong{class:"text-base","Projects"}
                        button{class:"btn btn-sm",id:"close-projects",onclick:move |_|{state.write().open=false;focus_projects();},"Close"}
                    }
                    p{"Local to this browser profile and origin. Can be cleared. Keep private backups: names, trash and original STEP headers included. Switching resets undo and selection."}
                    if !s.notice.is_empty(){p{role:"status",class:"font-bold","{s.notice}"}}
                    if s.project.is_none(){
                        p{"Switch generators to resume designs in this tab. Reloading clears them. A new project saves only the current design."}
                    }
                    if !tabs.is_empty(){
                        strong{"Designs kept in this tab"}
                        for spec in generators::catalog().into_iter().filter(|spec|tabs.contains_key(spec.id)){
                            button{class:"btn btn-sm",onclick:move |_|{
                                if let Some(d)=desk.tabs.peek().get(spec.id) && crate::files::save(d).is_err(){
                                    desk.notice("Could not download the design");
                                }
                            },"Download {spec.name} JSON"}
                        }
                        p{"Private files may include original STEP text and headers."}
                    }
                    div{class:"flex flex-wrap gap-1",
                        for (local,title,import) in [(true,"New local project","Import project"),(false,"New session","Open in session")]{
                            button{class:"btn btn-sm",disabled:waiting||!valid,onclick:move |_|desk.create(local),"{title}"}
                            label{class:"file btn btn-sm relative overflow-hidden focus-within:outline-2","{import}"
                                input{r#type:"file",accept:".json",aria_label:"{import}",disabled:waiting,
                                    class:"absolute inset-0 w-full opacity-0",onchange:move |event:FormEvent|{
                                        let input=event.data().as_web_event().target().unwrap().unchecked_into::<web_sys::HtmlInputElement>();
                                        if let Some(f)=input.files().and_then(|a|a.get(0)){input.set_value("");desk.import(f,local);}
                                    }}
                            }
                        }
                    }
                    if let Some(p)=&s.project {
                        div{class:"grid gap-1 border-t border-base-300 pt-2",
                            strong{"{p.name} · {status}"}
                            div{class:"flex flex-wrap gap-1",
                                if s.local {
                                    button{id:"save-now",class:"btn btn-sm",onclick:move |_|library.save(),"Save now"}
                                    {let id=p.id.clone();rsx!{button{class:"btn btn-sm",disabled:waiting,onclick:move |_|desk.load(id.clone(),false,false),"Reload saved"}}}
                                }
                                button{class:"btn btn-sm",disabled:waiting,onclick:move |_|desk.copy(true),"Save as copy"}
                                if s.local {
                                    button{class:"btn btn-sm",disabled:waiting,onclick:move |_|desk.copy(false),"Continue in session"}
                                }
                                button{class:"btn btn-sm btn-primary",id:"backup",onclick:move |_|library.backup(),"Download private backup"}
                                button{class:"btn btn-sm",onclick:move |_|desk.edit(|p|{
                                    if let Some(n)=prompt("Rename project",&p.name){p.name=project::label(&n)?;}Ok(())
                                }),"Rename project"}
                            }
                            for d in &p.documents {
                                {
                                    let id=d.id.clone();
                                    let compare=id.clone();
                                    let active=id==p.active;
                                    let end=&id[id.len()-6..];
                                    rsx!{
                                        div{key:"{id}",class:"flex items-center gap-1",
                                            if d.trashed{
                                                button{class:"btn btn-sm",onclick:move |_|desk.edit(|p|p.trash(&id,false)),"Restore {d.name} · {end}"}
                                            }else{
                                                button{class:"btn btn-sm min-w-0 flex-1 h-auto justify-start py-2 whitespace-normal",class:if active{"btn-primary"},
                                                    "data-document":"{d.id}",aria_pressed:"{active}",onclick:move |_|if !active{desk.edit(|p|p.activate(&id))},
                                                    "{d.name} · {end} · r{d.revision}"
                                                }
                                                if !active&&d.design.model==p.current().design.model{
                                                    button{class:"btn btn-sm","data-compare":"{d.id}",onclick:move |_|{
                                                        let mut s=state.write();
                                                        let Some(p)=s.project.as_ref() else{return};
                                                        if let Some(other)=p.live(&compare){
                                                            let mut lines=project::compare(&other.design,&p.current().design).unwrap_or_else(|e|vec![e]);
                                                            lines.insert(0,format!("{} → {} · {} parameter differences. Geometry unchecked.",other.name,p.current().name,lines.len()));
                                                            s.comparison=lines;
                                                        }
                                                    },"Compare"}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if let Some(o)=&p.current().origin{
                                p{"Historical {o.kind:?} · source r{o.revision} at creation. Independent."
                                    if let Some(src)=p.live(&o.source){
                                        {let id=src.id.clone();rsx!{button{class:"btn btn-sm",id:"open-source",onclick:move |_|desk.edit(|p|p.activate(&id)),"Open current source · {src.name}"}}}
                                    }else{" Source unavailable."}
                                }
                            }
                            if !s.comparison.is_empty(){
                                div{id:"comparison",class:"rounded-box bg-base-200 p-2",for line in &s.comparison {p{"{line}"}}}
                            }
                            div{class:"flex flex-wrap gap-1",
                                button{class:"btn btn-sm",onclick:move |_|desk.edit(|p|{
                                    if let Some(n)=prompt("Rename document",&p.current().name){p.rename(&n)?;}Ok(())
                                }),"Rename document"}
                                button{class:"btn btn-sm",onclick:move |_|desk.edit(|p|{
                                    if let Some(n)=prompt("Variant name","Variant"){p.derive(new_id(),&n,Kind::Variant)?;}Ok(())
                                }),"Duplicate document"}
                                button{class:"btn btn-sm",onclick:move |_|desk.edit(|p|{p.first();Ok(())}),"Move first"}
                                if generators::supports_materialize(&p.current().design.model){
                                    button{class:"btn btn-sm",onclick:move |_|desk.fork(),"Fork assembly"}
                                }
                                button{class:"btn btn-sm",onclick:move |_|if confirm("Move active document to recoverable trash?"){
                                    desk.edit(|p|p.trash(&p.active.clone(),true))
                                },"Trash document"}
                            }
                            p{"Open JSON or choose a generator to add another document."}
                        }
                    }
                    if !s.names.is_empty(){strong{"On this device"}}
                    for (id,name) in &s.names{
                        {
                            let key=id.clone();let prev=id.clone();
                            let suffix=id.chars().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<String>();
                            rsx!{div{key:"{id}",class:"flex flex-wrap gap-1",
                                button{class:"btn btn-sm max-w-full truncate",disabled:waiting,onclick:move |_|desk.load(key.clone(),false,false),"Open {name} · {suffix}"}
                                button{class:"btn btn-sm",disabled:waiting,onclick:move |_|desk.load(prev.clone(),true,false),"Previous save"}
                            }}
                        }
                    }
                    if s.local{
                        button{class:"btn btn-sm btn-outline",disabled:waiting||s.dirty,onclick:move |_|desk.delete(),"Remove local project and recovery"}
                    }
                }
            }
        }
    }
}
