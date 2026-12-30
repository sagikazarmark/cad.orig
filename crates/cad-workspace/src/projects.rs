//! One mounted editor, one in-memory project. Only a completed transaction
//! advances `head`. Changes during a write require a second transaction.
use crate::assembly;
use cad_documents::editing::{Accepted, Authority, Request, accept_checked, preview};
use cad_documents::fit::{self, Fit};
use cad_documents::project::{self, Project};
use cad_project::Kind;
use dioxus::{dioxus_core::spawn_forever, prelude::*, web::WebEventExt};
use parameters::Design;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
mod comparison;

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
pub fn new_id() -> String {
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
    url.search_params().delete("copy");
    url.search_params().delete("resume");
    w.history()?
        .replace_state_with_url(&JsValue::NULL, "", Some(&url.href()))
}
use crate::focus::element;
fn download_project(body: &str, filename: &str) -> Result<(), JsValue> {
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
    a.set_download(filename);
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
                && b.closest("[inert]").ok().flatten().is_none()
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
pub fn confirm(text: &str) -> bool {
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
    writer: std::cell::RefCell<project::Writer>,
    local: bool,
    head: Option<JsValue>,
    serial: u64,
    dirty: bool,
    writing: bool,
    deleting: bool,
    error: Option<String>,
    newer: bool,
    return_focus: Option<web_sys::HtmlElement>,
    hardware: std::collections::BTreeMap<String, [String; 3]>,
    notice: String,
    names: Vec<(String, String)>,
    list_epoch: u64,
    read_epoch: u64,
    transition: Option<(u64, u64)>,
    open: bool,
    creating: Option<bool>,
    comparison: Vec<String>,
    compared: String,
}

impl State {
    pub(crate) fn session(project: Option<Project>) -> Self {
        Self {
            dirty: project.is_some(),
            project,
            ..Self::default()
        }
    }
    fn encode(&self) -> Result<String, String> {
        self.writer
            .borrow_mut()
            .encode(self.project.as_ref().ok_or("Missing project")?)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Library(pub Signal<State>, pub(crate) Signal<String>);

#[derive(Clone, PartialEq)]
pub struct PlanTarget {
    project: Option<String>,
    pub document: String,
    pub revision: u32,
    pub saved: Option<cad_prepare::Plan>,
}

impl PlanTarget {
    fn matches(&self, state: &State, design: &Design) -> bool {
        if state.deleting {
            return false;
        }
        match (&state.project, &self.project) {
            (None, None) => self.saved.is_none(),
            (Some(p), Some(id)) => {
                let d = p.current();
                p.id == *id
                    && d.id == self.document
                    && d.revision == self.revision
                    && d.design == *design
                    && d.plan == self.saved
            }
            _ => false,
        }
    }
}

impl Library {
    pub(crate) async fn document_copy(self) -> Result<String, String> {
        if self.hardware_pending() {
            return Err(
                "Save or discard this tab’s hardware edits in Projects before copying.".into(),
            );
        }
        let serial = self.0.peek().serial;
        let verified = self.check_head(false).await;
        let state = self.0.peek();
        if serial != state.serial || state.deleting || state.writing || self.hardware_pending() {
            return Err("The document changed. Review it before copying.".into());
        }
        let p = state.project.as_ref().ok_or("Open a document first")?;
        if (!verified || state.error.is_some()) && state.local {
            let d = p.current();
            let size = d.hardware_mm.map_or_else(
                || "no saved hardware".into(),
                |[w, h, z]| format!("hardware {w} × {h} × {z} mm"),
            );
            if !confirm(&format!(
                "This tab may be older than the saved project. Copy this tab’s {} · r{} ({size}) anyway? Cancel and choose Open saved project to use the latest version.",
                d.name, d.revision
            )) {
                return Err("Copy cancelled. Open the saved project for the latest measurements and quantities.".into());
            }
        }
        p.independent(new_id(), new_id())?.encode()
    }
    /// Recheck the exact head, including the body (records can be removed
    /// and recreated). Ignore delayed reads for a different local edit.
    pub(crate) async fn check_head(mut self, exporting: bool) -> bool {
        let (id, serial, head, title) = {
            let s = self.0.peek();
            let (Some(p), Some(head)) = (&s.project, &s.head) else {
                return true;
            };
            if !s.local {
                return true;
            }
            (
                p.id.clone(),
                s.serial,
                head.clone(),
                format!("{} · r{}", p.current().name, p.current().revision),
            )
        };
        let result = JsFuture::from(storage("load", &id, &head, "", "")).await;
        let s = self.0.peek();
        if s.serial != serial
            || s.head.as_ref() != Some(&head)
            || !s.local
            || s.project.as_ref().is_none_or(|p| p.id != id)
        {
            return false;
        }
        let current = result.as_ref().is_ok_and(|row| {
            let row = js_sys::Array::from(row);
            let expected = js_sys::Array::from(&head);
            row.get(0) == expected.get(0) && row.get(1) == expected.get(1)
        });
        // A different document can change the project head without changing
        // the manufacturing source. Keep the stale head for the next save.
        let matching_source = exporting
            && !current
            && result.as_ref().is_ok_and(|row| {
                js_sys::Array::from(row)
                    .get(0)
                    .as_string()
                    .and_then(|body| Project::parse(body.as_bytes()).ok())
                    .is_some_and(|latest| {
                        let doc = s.project.as_ref().unwrap().current();
                        latest.id == id && latest.live(&doc.id) == Some(doc)
                    })
            });
        let newer = !current;
        let changed = s.newer != newer;
        drop(s);
        if changed {
            self.0.write().newer = newer;
        }
        if matching_source {
            return true;
        }
        if !current && exporting {
            let reason = if result.is_err() {
                "The saved project could not be verified."
            } else {
                "Another tab changed this project."
            };
            return confirm(&format!(
                "{reason} Export this tab’s {title} anyway? Cancel and use Projects → Reload saved for the latest version."
            ));
        }
        current
    }

    pub fn hardware(self) -> ([String; 3], Option<[f64; 3]>) {
        let s = self.0.read();
        let doc = s.project.as_ref().map(Project::current);
        let key = doc.map_or("", |d| d.id.as_str());
        let saved = doc.and_then(|d| d.hardware_mm);
        (
            s.hardware
                .get(key)
                .cloned()
                .or_else(|| saved.map(|dims| dims.map(|x| x.to_string())))
                .unwrap_or_default(),
            saved,
        )
    }
    pub fn hardware_size(self) -> Option<[f64; 3]> {
        let [a, b, c] = self.hardware_axes();
        Some([a?, b?, c?])
    }
    pub(crate) fn incomplete_hardware(self) -> bool {
        self.hardware().0.iter().any(|v| !v.is_empty()) && self.hardware_size().is_none()
    }
    pub fn hardware_axes(self) -> [Option<f64>; 3] {
        hardware_axes(self.hardware().0)
    }

    pub fn discard_hardware(mut self) {
        let mut s = self.0.write();
        let key = s
            .project
            .as_ref()
            .map(|p| p.active.clone())
            .unwrap_or_default();
        s.hardware.remove(&key);
        s.read_epoch += 1;
    }

    fn hardware_pending(self) -> bool {
        let s = self.0.read();
        let Some(p) = &s.project else { return false };
        let doc = p.current();
        doc.design.model == "enclosure"
            && s.hardware.contains_key(&doc.id)
            && (self.hardware_size() != doc.hardware_mm
                || (doc.hardware_mm.is_none() && s.hardware[&doc.id].iter().any(|v| !v.is_empty())))
    }

    fn keep_edits(mut self) -> bool {
        if !self.hardware_pending() {
            return true;
        }
        let Some([a, b, c]) = self.hardware_size() else {
            self.0.write().open = true;
            self.0.write().notice =
                "Complete the three hardware measurements or discard the changes.".into();
            return false;
        };
        if !confirm(&format!(
            "Keep the changed hardware ({a} × {b} × {c} mm) in this document and its backups? Cancel to leave it in this tab."
        )) {
            return false;
        }
        if let Err(e) = self.save_hardware(Some([a, b, c])) {
            self.0.write().notice = e;
            return false;
        }
        true
    }

    pub fn plan_summary(self) -> Option<String> {
        let s = self.0.read();
        let doc = s.project.as_ref()?.current();
        let p = doc.plan.as_ref()?;
        let count = p.copies.iter().filter(|c| c.included).count();
        let state = if p.revision != doc.revision {
            "Placement needs review"
        } else if p.copies.iter().any(|c| c.included && c.plate.is_none()) {
            "Quantities saved · review placement"
        } else {
            "Saved plan"
        };
        Some(format!("{state} ×{count} · r{}", p.revision))
    }

    pub(crate) fn fit(self, design: &Design, manifest: &serde_json::Value) -> Fit {
        if design.model != "enclosure" {
            return fit::assembly(design, &manifest["interference"]);
        }
        let (fields, saved) = self.hardware();
        let current = if fields.iter().any(|s| !s.is_empty()) {
            fit::hardware(design, self.hardware_axes(), "Current")
        } else {
            Fit::NotRequested
        };
        if let Some(size) = saved {
            let stored = fit::hardware(design, size.map(Some), "Saved");
            if matches!(current, Fit::NotRequested | Fit::Clear)
                || matches!(stored, Fit::Conflict(_)) && !matches!(current, Fit::Conflict(_))
            {
                return stored;
            }
        }
        current
    }

    pub(crate) fn conflict(self, design: &Design, manifest: &serde_json::Value) -> Option<String> {
        self.fit(design, manifest).warning().map(str::to_owned)
    }

    pub(crate) fn check_fit(
        self,
        design: &Design,
        manifest: &serde_json::Value,
    ) -> Option<&'static str> {
        let fit = self.fit(design, manifest);
        if let Some(conflict) = fit.warning() {
            let question = if matches!(fit, Fit::Unchecked(_)) {
                "Download an unchecked test prototype?"
            } else {
                "Download a test prototype with this conflict?"
            };
            if !confirm(&format!(
                "{conflict}\n\n{question} The filename will record the override."
            )) {
                return None;
            }
        }
        Some(fit.suffix())
    }

    pub fn edit_hardware(mut self, fields: [String; 3]) {
        let mut s = self.0.write();
        let key = s
            .project
            .as_ref()
            .map(|p| p.active.clone())
            .unwrap_or_default();
        s.read_epoch += 1;
        s.hardware.insert(key, fields);
    }

    pub fn save_hardware(mut self, dimensions: Option<[f64; 3]>) -> Result<(), String> {
        {
            let mut s = self.0.write();
            if s.deleting {
                return Err("Project is being removed".into());
            }
            s.project
                .as_mut()
                .ok_or("Create a project first")?
                .set_hardware(dimensions)?;
            let key = s.project.as_ref().unwrap().active.clone();
            s.hardware.remove(&key);
        }
        self.changed(true);
        Ok(())
    }

    pub fn output_name(self, design: &Design) -> String {
        use sha2::{Digest, Sha256};
        let digest = format!("{:x}", Sha256::digest(serde_json::to_vec(design).unwrap()));
        let mut label = design.model.clone();
        if design.model == "washer"
            && let Some(b) = design.parameters["bore"].as_f64()
        {
            label.push_str(&format!("-bore{}mm", b.to_string().replace('.', "p")));
        }
        label.push_str(&format!("-{}", &digest[..16]));
        let state = self.0.read();
        if let Some(p) = &state.project {
            if state.newer || state.error.is_some() {
                label.push_str("-unverified");
            }
            let d = p.current();
            format!("{}-{}-{}-r{}", label, &p.id[..8], &d.id[..8], d.revision)
        } else {
            format!("{label}-standalone")
        }
    }
    pub fn source_title(self, design: &Design) -> String {
        let state = self.0.read();
        let title = state.project.as_ref().map_or_else(
            || format!("Standalone · {}", design_name(&design.model)),
            |p| format!("{} / {}", p.name, document_title(p, p.current())),
        );
        if let Some(bore) = design.parameters["bore"].as_f64() {
            format!("{title} · Ø{bore} mm bore")
        } else if let Some(root) = design.parameters["root"]["id"].as_str() {
            let label = design.parameters["history"]
                .as_array()
                .and_then(|history| history.iter().find(|f| f["id"] == root))
                .and_then(|f| f["label"].as_str())
                .unwrap_or(root);
            format!("{title} · Output: {label}")
        } else {
            title
        }
    }
    pub(crate) fn rescue_plan(
        mut self,
        target: &PlanTarget,
        design: &Design,
    ) -> Result<(), String> {
        if !consent() {
            return Err("Save cancelled".into());
        }
        {
            let mut s = self.0.write();
            if !target.matches(&s, design) || s.writing {
                return Err("Wait for the current save.".into());
            }
            let p = s.project.as_mut().ok_or("Missing project")?;
            p.id = new_id();
            let name = format!("{} · copy", p.name);
            if name.len() <= 128 {
                p.name = name;
            }
            s.head = None;
            s.local = true;
            s.error = None;
        }
        let _ = project_route();
        self.changed(true);
        Ok(())
    }
    pub fn manufacturing(self) -> PlanTarget {
        let state = self.0.peek();
        let p = state.project.as_ref();
        let d = p.map(Project::current);
        PlanTarget {
            project: p.map(|p| p.id.clone()),
            document: d.map_or_else(new_id, |d| d.id.clone()),
            revision: d.map_or(1, |d| d.revision),
            saved: d.and_then(|d| d.plan.clone()),
        }
    }
    pub fn matches_plan(self, target: &PlanTarget, design: &Design) -> bool {
        target.matches(&self.0.read(), design)
    }
    pub fn plan_status(self) -> Option<String> {
        // Subscribe even when standalone: the first save creates the project.
        self.0.read().project.as_ref().map(|_| self.status(false))
    }
    pub(crate) fn persistence(self) -> dioxus_prepare::Persistence {
        use dioxus_prepare::Persistence;
        let s = self.0.read();
        if s.error.is_some() {
            Persistence::Failed
        } else if s.local && !s.dirty && !s.writing && !s.deleting && !s.newer {
            Persistence::Saved
        } else {
            Persistence::Memory
        }
    }
    pub fn delete_plan(
        mut self,
        target: &PlanTarget,
        design: &Design,
        expected: &cad_prepare::Plan,
    ) -> Result<(), String> {
        {
            let mut s = self.0.write();
            if !target.matches(&s, design) {
                return Err("Plan source changed".into());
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
        target: &PlanTarget,
        design: Design,
        plan: cad_prepare::Plan,
        local: bool,
        name: &str,
    ) -> Result<(), String> {
        let fresh = target.project.is_none();
        if design.model == "enclosure" && self.incomplete_hardware() {
            return Err(
                "Plan not saved. Complete all three hardware measurements or clear them first."
                    .into(),
            );
        }
        if fresh {
            cad_project::label(name)?;
        }
        if fresh && local && !consent() {
            return Err("Save cancelled".into());
        }
        let hardware = self
            .hardware_size()
            .filter(|_| fresh && design.model == "enclosure")
            .filter(|[a, b, c]| {
                confirm(&format!(
                    "Include private hardware measurements ({a} × {b} × {c} mm) with the design and plan? Cancel saves only the design and plan."
                ))
            });
        if !fresh && !self.keep_edits() {
            return Err("Plan save cancelled. Review hardware in Design.".into());
        }
        {
            let mut s = self.0.write();
            if !target.matches(&s, &design)
                || plan.document != target.document
                || plan.revision != target.revision
            {
                return Err("Plan source changed".into());
            }
            let clean = !s.dirty;
            if let Some(p) = s.project.as_mut() {
                if clean && p.current().plan.as_ref() == Some(&plan) {
                    return Ok(());
                }
                p.save_plan(plan)?;
            } else {
                let mut p = Project::new(
                    new_id(),
                    name,
                    plan.document.clone(),
                    design_name(&design.model),
                    design,
                )?;
                if hardware.is_some() {
                    p.set_hardware(hardware)?;
                }
                p.save_plan(plan)?;
                if p.current().design.model == "enclosure"
                    && let Some(fields) = s.hardware.remove("")
                {
                    s.hardware.insert(p.active.clone(), fields);
                }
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
            .map(|d| {
                let thickness = d.design.parameters["thickness"]
                    .as_f64()
                    .map_or_else(String::new, |v| format!(" · {v} mm thick"));
                let suffix = format!("{thickness} · {} · r{}", document_token(&d.id), d.revision);
                let title = format!(
                    "{}{}",
                    d.name
                        .chars()
                        .take(64usize.saturating_sub(suffix.chars().count()))
                        .collect::<String>()
                        .trim_end(),
                    suffix
                );
                (title, d.design.clone())
            })
            .collect()
    }
    pub fn active(self) -> bool {
        self.0.read().project.is_some()
    }
    pub fn local(self) -> bool {
        self.0.peek().local
    }
    pub(crate) fn saved_id(self) -> Option<String> {
        let s = self.0.read();
        s.project
            .as_ref()
            .filter(|_| s.local && !s.dirty && !s.writing && !s.deleting)
            .map(|p| serde_json::to_string(&(&p.id, &p.active, p.current().revision)).unwrap())
    }
    pub fn saving(self) -> bool {
        self.0.read().writing
    }
    pub fn deleting(self) -> bool {
        self.0.read().deleting
    }
    pub(crate) fn awaiting_change(self, next: &Design) -> bool {
        self.0
            .peek()
            .project
            .as_ref()
            .is_some_and(|p| p.current().design != *next)
    }
    pub(crate) fn finish_change(mut self, next: &Design) -> Result<(), String> {
        // A failed import may have reported an error while this preview was
        // in flight. Publishing the old document must not hide that error.
        let notice = self.0.peek().notice.clone();
        self.accept(next)?;
        if !notice.is_empty() {
            self.0.write().notice = notice;
        }
        Ok(())
    }
    pub(crate) fn accept(mut self, next: &Design) -> Result<(), String> {
        if self.0.peek().deleting {
            return Err("Project is being removed".into());
        }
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
    pub fn save(self) {
        // A failed save keeps the project dirty and exposes the error in status.
        let _ = self.start_save();
    }

    /// Return the exact checked body submitted to local storage so a
    /// simultaneous backup needs no second full-project validation.
    fn start_save(mut self) -> Result<Option<String>, String> {
        let (serial, id, request, body) = {
            let mut s = self.0.write();
            if !s.local || !s.dirty || s.writing || s.deleting {
                return Ok(None);
            }
            let body = match s.encode() {
                Ok(body) => body,
                Err(error) => {
                    s.error = Some(error.clone());
                    return Err(error);
                }
            };
            s.writing = true;
            s.error = None;
            let p = s.project.as_ref().unwrap();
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
                body,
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
                    s.newer = false;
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
        Ok(Some(body))
    }
    pub fn backup(mut self) {
        self.1.set(String::new());
        if !self.keep_edits() {
            self.1.set("Backup cancelled. Complete the three hardware measurements or discard the changes in Design.".into());
            return;
        }
        let body = self.start_save().and_then(|submitted| {
            if let Some(body) = submitted {
                return Ok(body);
            }
            self.0.peek().encode()
        });
        let stamp = js_sys::Date::new_0()
            .to_iso_string()
            .as_string()
            .unwrap_or_default();
        let token = self
            .0
            .peek()
            .project
            .as_ref()
            .map(|p| p.id.chars().take(8).collect::<String>())
            .unwrap_or_default();
        let filename = format!(
            "private-{token}-{}.cadproject.json",
            stamp.replace([':', '.'], "-")
        );
        let result = body.and_then(|body| {
            download_project(&body, &filename).map_err(|_| "Backup download failed.".to_string())
        });
        if let Err(error) = result {
            self.1.set(format!("Backup failed. {error}"));
            let _ = web_sys::window().unwrap().alert_with_message(&error);
        } else {
            self.1.set(format!("Download started: {filename}"));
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
        } else if s.newer {
            "Saved version changed · check Projects".into()
        } else {
            "Saved locally".into()
        };
        if self.hardware_pending() {
            format!("Hardware in this tab only · {text}")
        } else if draft {
            format!("Draft pending · {text}")
        } else {
            text
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Desk {
    pub(crate) application: crate::services::Application,
    pub library: Library,
    pub design: Signal<Design>,
    pub engine: cad_runtime::CadEngine,
    pub message: Signal<String>,
    pub import_id: Signal<u64>,
    pub selection: Signal<Option<dioxus_viewport::Hit>>,
    pub whole: Signal<bool>,
    pub target: Signal<Option<String>>,
    pub exploded: Signal<bool>,
    pub measurement: Signal<crate::measure::Measurement>,
    pub pending: Signal<bool>,
    pub(crate) assembly: assembly::Workspace,
    pub(crate) onreset: Callback<()>,
    pub view: crate::views::View,
    pub prepare: crate::prepare::Host,
    pub feedback: Signal<String>,
    pub hidden: Signal<Vec<String>>,
    pub revision_key: Signal<usize>,
    pub original: Signal<Option<Design>>,
    pub(crate) filename: Signal<Option<String>>,
    pub(crate) template: Signal<Option<crate::templates::Session>>,
    // At most one standalone design per generator. Never serialize this map
    // into a project (it can contain unrelated private reference files).
    pub(crate) tabs: Signal<std::collections::BTreeMap<String, ParkedDesign>>,
}

#[derive(Clone)]
pub(crate) struct ParkedDesign {
    pub design: Design,
    pub filename: Option<String>,
    pub hardware: [String; 3],
}

impl Desk {
    pub(crate) fn retaining_configuration(self) -> bool {
        let current = self.design.peek();
        !self.library.active()
            && self.tabs.peek().contains_key(&current.model)
            && self.engine.accepted_job(&current).is_none()
    }
    pub fn remember(self) {
        if !self.retaining_configuration() {
            self.remember_design(&self.design.peek());
        }
    }
    pub(crate) fn remember_design(mut self, current: &Design) {
        if self.library.active() {
            return;
        }
        if cad_documents::validate(current).iter().any(|d| !d.warning) {
            return;
        }
        let filename = self.filename.peek().clone();
        let hardware = if current.model == "enclosure" {
            self.library.hardware().0
        } else {
            Default::default()
        };
        if filename.is_none()
            && hardware.iter().all(String::is_empty)
            && cad_documents::catalog()
                .iter()
                .any(|s| s.defaults == *current)
        {
            self.tabs.write().remove(&current.model);
        } else {
            self.tabs.write().insert(
                current.model.clone(),
                ParkedDesign {
                    design: current.clone(),
                    filename,
                    hardware,
                },
            );
        }
    }

    pub fn authority(self) -> Authority {
        Authority::capture(
            *self.revision_key.peek(),
            self.library.0.peek().project.as_ref(),
        )
    }

    pub fn preview_part(
        self,
        expected: &Authority,
        request: Request<'_>,
    ) -> Result<Design, String> {
        if !self.application.solid_editing() {
            return Err("Solid editing is disabled".into());
        }
        let state = self.library.0;
        preview(
            expected,
            *self.revision_key.peek(),
            &state.peek().project,
            request,
        )
        .map(|(design, _)| design)
    }

    pub fn part(
        mut self,
        expected: &Authority,
        request: Request<'_>,
        validation: cad_runtime::Validation,
    ) -> Result<Accepted, String> {
        if !self.application.solid_editing() {
            return Err("Solid editing is disabled".into());
        }
        let first = matches!(request, Request::First(..));
        let mut state = self.library.0;
        let accepted = {
            let mut s = state.write();
            if s.deleting {
                return Err("Project is being removed".into());
            }
            // Validate every browser proposal, including primitive Booleans.
            // Publish the exact checked document only after worker success.
            accept_checked(
                expected,
                *self.revision_key.peek(),
                &mut s.project,
                request,
                |candidate| {
                    validation
                        .result(candidate)
                        .ok_or("Check the geometry before applying")?
                },
            )?
        };
        if first {
            if !self.library.active() && self.design.peek().model != accepted.design.model {
                self.remember();
            }
            if !self.library.active() {
                self.tabs.write().remove(&accepted.design.model);
            }
            self.activate(accepted.design.clone());
        } else {
            self.import_id += 1;
            self.selection.set(None);
            self.engine.set_draft(false);
            self.engine.commit(accepted.design.clone());
            self.design.set(accepted.design.clone());
            self.measurement.set(Default::default());
        }
        if self.library.active() {
            self.library.changed(false);
        }
        Ok(accepted)
    }
    fn notice(self, text: impl Into<String>) {
        let mut state = self.library.0;
        let mut s = state.write();
        s.notice = text.into();
        s.open = true;
    }
    pub(crate) fn draft(self) -> bool {
        self.pending()
            || self.assembly.trial.peek().is_some()
            || cad_documents::validate(&self.design.peek())
                .iter()
                .any(|d| !d.warning)
    }
    fn can_leave(self) -> bool {
        let state = self.library.0;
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
    fn can_replace_project(self) -> bool {
        self.can_leave()
            && (!self.library.hardware_pending()
                || confirm(
                    "Discard the hardware changes in this tab? Cancel to finish the measurements or keep them in the current document.",
                ))
    }
    fn display(self) {
        let design = self
            .library
            .0
            .peek()
            .project
            .as_ref()
            .unwrap()
            .current()
            .design
            .clone();
        self.activate(design);
    }
    fn install(self, p: Project, local: bool, head: Option<JsValue>) {
        if !self.library.active()
            && (p.current().design != *self.design.peek()
                || self.library.hardware().0.iter().any(|v| !v.is_empty()))
        {
            self.remember();
        }
        let mut state = self.library.0;
        let new = head.is_none();
        {
            let mut s = state.write();
            s.read_epoch += 1;
            s.serial += 1;
            s.project = Some(p);
            s.hardware.clear();
            s.newer = false;
            s.creating = None;
            s.writer = Default::default();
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
                self.library.save();
            }
        }
    }
    fn create(self, local: bool) {
        if element("component-library").is_some() && !self.library.active() {
            self.library.close_drawer();
            let mut message = self.message;
            message.set("Select a component first, then save it from Projects.".into());
            crate::focus::focus("component-search".into());
            return;
        }
        let mut state = self.library.0;
        let mut s = state.write();
        s.creating = Some(local);
        s.open = true;
        s.notice.clear();
        s.return_focus = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element())
            .and_then(|e| e.dyn_into().ok());
    }
    fn create_named(self, local: bool, name: String, title: String, hardware: Option<[f64; 3]>) {
        if !self.can_leave() || self.draft() {
            return;
        }
        match Project::new(new_id(), &name, new_id(), &title, (self.design)()) {
            Ok(mut p) => {
                if hardware.is_some()
                    && let Err(e) = p.set_hardware(hardware)
                {
                    self.notice(e);
                    return;
                }
                let mut state = self.library.0;
                state.write().creating = None;
                state.write().open = false;
                let keep = p.current().design.model == "enclosure";
                let (fields, _) = self.library.hardware();
                self.install(p, local, None);
                if keep {
                    let mut tabs = self.tabs;
                    tabs.write().remove("enclosure");
                    self.library.edit_hardware(fields);
                }
            }
            Err(e) => self.notice(e),
        }
    }
    fn copy(self, local: bool) {
        if self.draft() || self.library.0.peek().writing || (local && !consent()) {
            return;
        }
        if !self.library.keep_edits() {
            return;
        }
        let Some(mut p) = self.library.0.peek().project.clone() else {
            return;
        };
        p.id = new_id();
        if local {
            let name = format!(
                "{} · copy {}",
                p.name.chars().take(28).collect::<String>(),
                &p.id[..4]
            );
            p.name = name;
        }
        self.install(p, local, None);
    }

    fn archive_copy(self) {
        if !self.can_leave() || self.draft() || !self.library.keep_edits() {
            return;
        }
        let Some(mut p) = self.library.0.peek().project.clone() else {
            return;
        };
        if !confirm(
            "Create a session copy with only live documents? Links to trashed sources will be removed. The saved project stays unchanged.",
        ) {
            return;
        }
        p.documents.retain(|d| !d.trashed);
        let live: Vec<_> = p.documents.iter().map(|d| d.id.clone()).collect();
        for doc in &mut p.documents {
            if doc
                .origin
                .as_ref()
                .is_some_and(|o| !live.contains(&o.source))
            {
                doc.origin = None;
            }
        }
        p.id = new_id();
        p.name = format!("{} · compact", p.name.chars().take(28).collect::<String>());
        if let Err(e) = p.set_hardware(p.current().hardware_mm) {
            self.notice(e);
            return;
        }
        self.install(p, false, None);
        self.notice("Compact session copy. Save as copy or download a backup before leaving.");
    }
    fn ticket(mut self) -> (u64, u64) {
        self.import_id += 1;
        let mut state = self.library.0;
        let mut s = state.write();
        s.read_epoch += 1;
        let ticket = (s.read_epoch, *self.import_id.peek());
        s.transition = Some(ticket);
        ticket
    }
    pub(crate) fn transitioning(self) -> bool {
        let s = self.library.0.read();
        s.deleting || s.transition == Some((s.read_epoch, (self.import_id)()))
    }
    fn finish_transition(self, ticket: (u64, u64)) -> bool {
        let mut state = self.library.0;
        if state.peek().transition == Some(ticket) {
            state.write().transition = None;
        }
        self.current(ticket)
    }
    fn current(self, (epoch, id): (u64, u64)) -> bool {
        let state = self.library.0;
        let s = state.peek();
        s.read_epoch == epoch && *self.import_id.peek() == id && !s.deleting && !s.writing
    }
    pub fn list(self, startup: bool) {
        let mut state = self.library.0;
        state.write().list_epoch += 1;
        let list = state.peek().list_epoch;
        let ticket = (state.peek().read_epoch, *self.import_id.peek());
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
                && !self.library.active()
                && !self.draft()
            {
                self.load(last, false, true);
            }
        });
    }
    pub(crate) fn load(self, id: String, previous: bool, startup: bool) {
        self.load_document(id, previous, startup, None);
    }
    pub(crate) fn load_document(
        self,
        id: String,
        previous: bool,
        startup: bool,
        expected: Option<(String, u32)>,
    ) {
        if !startup && !self.can_replace_project() {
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
            if !self.finish_transition(ticket) {
                return;
            }
            let read = |row: JsValue| {
                let body = js_sys::Array::from(&row)
                    .get(0)
                    .as_string()
                    .ok_or("Malformed record")?;
                let mut p = Project::parse(body.as_bytes())?;
                if let Some(selected) = js_sys::Array::from(&row).get(2).as_string() {
                    p.activate(&selected)?;
                }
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
                        if let Some((doc, rev)) = expected
                            && (doc != p.active || rev != p.current().revision)
                        {
                            let latest =
                                format!("{} · r{}", p.current().name, p.current().revision);
                            if doc == p.active {
                                if !confirm(&format!(
                                    "This tab requested r{rev}. Open the latest saved {latest}? Cancel to leave the project closed and keep working in the original tab."
                                )) {
                                    self.notice("Project not opened. The original tab still has your earlier revision.");
                                    return;
                                }
                            } else if let Some(requested) = p.live(&doc) {
                                let message = format!(
                                    "The saved project now opens on {latest}. Open the latest saved {} · r{} instead (requested r{rev})? Cancel to open {latest}.",
                                    requested.name, requested.revision
                                );
                                if confirm(&message) {
                                    p.activate(&doc).unwrap();
                                }
                            } else if !confirm(&format!(
                                "The requested document is no longer available. Open {latest}?"
                            )) {
                                self.notice("Choose a saved project or recovery copy.");
                                return;
                            }
                        }
                        self.install(p, true, Some(head));
                        if !startup {
                            self.library.changed(true);
                        }
                    }
                }
                Err(e) => self.notice(format!("{e}. Try Previous save or import a backup.")),
            }
        });
    }
    pub(crate) fn import(self, file: web_sys::File, local: bool) {
        if !self.can_replace_project() {
            return;
        }
        let ticket = self.ticket();
        if file.size() > cad_project::PROJECT_BYTES as f64 {
            self.finish_transition(ticket);
            self.notice("Project exceeds 9 MiB");
            return;
        }
        spawn_forever(async move {
            let result = JsFuture::from(file.array_buffer()).await;
            if !self.finish_transition(ticket) {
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
        let mut state = self.library.0;
        if !self.can_leave()
            || !confirm(
                "Permanently remove this local project, trash and previous save? The current project stays in this tab only.",
            )
        {
            return;
        }
        if self.library.0.peek().dirty || self.library.0.peek().head.is_none() {
            return;
        }
        let ticket = self.ticket();
        let request = {
            let mut s = state.write();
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
            if !self.finish_transition(ticket) {
                return;
            }
            match result {
                Ok(_) => {
                    let mut s = state.write();
                    s.project.as_mut().unwrap().id = new_id();
                    s.writer = Default::default();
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
        if !self.library.keep_edits() {
            // A native select changes before the event. Keep its label in
            // sync with the still-active document when switching is cancelled.
            if let Some(select) = element("switch-document")
                && let Some(p) = &self.library.0.peek().project
            {
                let _ = js_sys::Reflect::set(&select, &"value".into(), &p.active.as_str().into());
            }
            return;
        }
        let mut state = self.library.0;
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
        self.library.changed(true);
    }
    pub fn add(self, d: Design) {
        let name = design_name(&d.model);
        self.edit(|p| p.add(new_id(), name, d));
    }
    fn recover_enclosure(mut self) {
        let Some(tab) = self.tabs.peek().get("enclosure").cloned() else {
            return;
        };
        let id = new_id();
        let [Some(w), Some(d), Some(h)] = hardware_axes(tab.hardware) else {
            self.notice("Complete all three measurements before adding this enclosure.");
            return;
        };
        if !confirm(&format!(
            "Include {w} × {d} × {h} mm in this project and its private backups? Cancel keeps the enclosure in this tab."
        )) {
            return;
        }
        self.edit(|p| {
            let mut next = p.clone();
            next.add(id.clone(), "Recovered enclosure", tab.design)?;
            next.set_hardware(Some([w, d, h]))?;
            *p = next;
            Ok(())
        });
        if self
            .library
            .0
            .peek()
            .project
            .as_ref()
            .is_some_and(|p| p.active == id)
        {
            self.tabs.write().remove("enclosure");
            self.library.close_drawer();
        }
    }
    fn duplicate(self, quantities: bool) {
        if self.draft() {
            self.notice("Apply or cancel the unfinished draft before changing documents.");
            return;
        }
        if self.library.keep_edits()
            && let Some(name) = prompt("Variant name", "Variant")
        {
            self.edit(|p| p.duplicate(new_id(), &name, quantities));
        }
    }

    pub(crate) fn fork(self) {
        if self.application == crate::services::Application::Customizer {
            self.edit(|p| p.derive(new_id(), "Editable assembly", Kind::Fork));
        }
    }
}

impl Library {
    fn dismiss_and_return(mut self) {
        let target = self.0.write().return_focus.take();
        self.close_drawer();
        if let Some(el) = target.filter(|e| e.is_connected() && e.tag_name() == "INPUT") {
            let _ = el.focus();
        } else if let Some(el) = element("projects") {
            let _ = el.focus();
        }
    }
    fn close_drawer(mut self) {
        let mut state = self.0.write();
        state.open = false;
        state.creating = None;
        state.return_focus = None;
    }

    // Focus can leave a file input or a removed document row via the page
    // body. Check the next destination, including when relatedTarget was null.
    pub(crate) fn dismiss_outside(self, event: FocusEvent) {
        if self.0.peek().open
            && let Some(target) = event.data().as_web_event().target()
            && let Ok(target) = target.dyn_into::<web_sys::Element>()
            && target.closest(".project-switcher").ok().flatten().is_none()
        {
            self.close_drawer();
        }
    }

    pub(crate) fn dismiss_on_escape(self, event: &KeyboardEvent) -> bool {
        if self.0.peek().open && event.key() == Key::Escape && !event.is_composing() {
            event.prevent_default();
            event.stop_propagation();
            self.dismiss_and_return();
            return true;
        }
        false
    }
}

pub(crate) fn design_name(model: &str) -> &'static str {
    cad_documents::catalog()
        .iter()
        .find(|spec| spec.id == model)
        .map_or("Design", |spec| spec.name)
}

impl Desk {
    pub fn recover_previous(self) {
        let id = self.library.0.peek().project.as_ref().map(|p| p.id.clone());
        if self.library.local()
            && let Some(id) = id
        {
            self.load(id, true, false);
        }
    }
    pub(crate) fn file_title(self) -> String {
        if let Some(project) = &self.library.0.peek().project {
            let d = project.current();
            return format!("{} · r{}-{}", d.name, d.revision, document_token(&d.id));
        }
        self.title()
    }
    pub fn title(self) -> String {
        if let Some(project) = &self.library.0.read().project {
            return document_title(project, project.current());
        }
        (self.filename)().unwrap_or_else(|| design_name(&self.design.read().model).to_owned())
    }
    pub fn fork_source(self) -> Option<(String, String)> {
        let s = self.library.0.read();
        let p = s.project.as_ref()?;
        let o = p
            .current()
            .origin
            .as_ref()
            .filter(|o| o.kind == Kind::Fork)?;
        let src = p.live(&o.source)?;
        Some((src.id.clone(), format!("{} · r{}", src.name, o.revision)))
    }
    pub fn activate_document(self, id: &str) {
        self.edit(|p| p.activate(id));
    }
}

fn hardware_axes(fields: [String; 3]) -> [Option<f64>; 3] {
    fields.map(|s| s.parse::<f64>().ok().filter(|v| *v > 0. && *v <= 2000.))
}

// Imported project IDs may share a long prefix. Use the same short identifier
// in the switcher, downloads and the assembly placement dialog.
fn document_token(id: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(id.as_bytes()))[..8].to_owned()
}

fn document_title(project: &Project, d: &cad_project::Document) -> String {
    let mut name = format!("{} · r{}", d.name, d.revision);
    if project
        .documents
        .iter()
        .any(|other| other.id != d.id && other.name == d.name)
    {
        name.push_str(&format!(" · {}", document_token(&d.id)));
    }
    name
}

#[component]
pub(crate) fn Documents(desk: Desk) -> Element {
    let state = desk.library.0.read();
    let Some(p) = state.project.as_ref() else {
        return rsx! {};
    };
    rsx! {
        select{id:"switch-document",class:"select select-sm w-full",aria_label:"Switch document",
            value:"{p.active}",onchange:move |e|desk.edit(|p|p.activate(&e.value())),
            for d in p.documents.iter().filter(|d|!d.trashed){
                option{value:"{d.id}",selected:d.id==p.active,{document_title(p,d)}}
            }
        }
    }
}

fn difference(line: &str) -> String {
    let Some((path, values)) = line.split_once(": ") else {
        return line.into();
    };
    let label = path
        .trim_start_matches('/')
        .trim_end_matches("_dmm")
        .replace('/', " › ")
        .replace('_', " ");
    format!("{label}: {values}")
}

fn requirements(d: &cad_project::Document) -> String {
    let hardware = d.hardware_mm.map_or_else(
        || "no saved hardware".into(),
        |[x, y, z]| {
            let result = cad_documents::hardware_conflict(&d.design, [x, y, z])
                .map_or_else(|| "clear".to_owned(), |r| format!("hits {r}"));
            format!("hardware {x} × {y} × {z} mm ({result})")
        },
    );
    let plan = d.plan.as_ref().map_or_else(
        || "no print plan".into(),
        |p| {
            let pieces = p.copies.iter().filter(|c| c.included).count();
            let placed = p.copies.iter().filter(|c| c.plate.is_some()).count();
            format!("{pieces} planned · {placed} placed at r{}", p.revision)
        },
    );
    format!("{}: {hardware} · {plan}", d.name)
}

#[component]
fn NewProject(desk: Desk, local: bool, valid: bool) -> Element {
    let mut include = use_signal(|| false);
    let hardware = desk
        .library
        .hardware_size()
        .filter(|_| desk.design.read().model == "enclosure");
    let incomplete = desk.design.read().model == "enclosure" && desk.library.incomplete_hardware();
    let mut name = use_signal(|| "New project".to_string());
    let mut title = use_signal(move || desk.title());
    let mut state = desk.library.0;
    rsx! {
        form{class:"grid gap-3 text-sm",onsubmit:move |e| {
            e.prevent_default();
            if valid && !incomplete {desk.create_named(local,name(),title(),hardware.filter(|_|include()));}
        },
            label{"Project name" input{id:"project-name",class:"input w-full",required:true,maxlength:128,value:"{name}",onmounted:move |e|async move{let _=e.set_focus(true).await;},oninput:move |e|name.set(e.value())}}
            label{"First document" input{class:"input w-full",required:true,maxlength:128,value:"{title}",oninput:move |e|title.set(e.value())}}
            if let Some([a,b,c])=hardware {
                label{input{id:"keep-hardware",r#type:"checkbox",checked:include(),onchange:move |e|include.set(e.checked())}
                    " Include hardware · {a} × {b} × {c} mm (project v3)"}
            }
            label{"Location"
                select{class:"select w-full",value:if local{"local"}else{"session"},onchange:move |e|state.write().creating=Some(e.value()=="local"),
                    option{value:"local",selected:local,"This browser · autosave"}
                    option{value:"session",selected:!local,"This tab · until reload"}
                }
            }
            if local{p{"Saves private names, embedded STEP files, original headers, trash and one previous save in this browser profile and origin. Browser data can be cleared. Keep a private backup."}}
            else{p{"Download a backup before leaving. Reloading clears the session."}}
            if incomplete{p{role:"alert","Cancel and complete or clear the hardware measurements before saving."}}
            button{class:"btn btn-primary",r#type:"submit",disabled:!valid||incomplete,if local{"Save locally"}else{"Create session"}}
            button{class:"btn",r#type:"button",onclick:move |_|desk.library.dismiss_and_return(),"Cancel"}
        }
    }
}

#[component]
pub fn Switcher(
    desk: Desk,
    #[props(default)] choosing: bool,
    draft: bool,
    valid: bool,
    part_draft: bool,
    standalone_edited: bool,
) -> Element {
    let mut wireframes = use_signal(|| false);
    let library = desk.library;
    let mut state = library.0;
    let s = state.read();
    let status = library.status(draft);
    // Rebuilding a saved document can pause actions without making a draft.
    // Part drafts already have a separate status below the viewport.
    let valid = valid && !part_draft;
    let tabs = desk.tabs.read();
    let warn = s.deleting
        || s.hardware
            .get("")
            .is_some_and(|fields| fields.iter().any(|v| !v.is_empty()))
        || library.hardware_pending()
        || s.dirty
        || s.writing
        || draft
        || part_draft
        || !tabs.is_empty()
        || standalone_edited;
    use_project_keys(warn);
    if desk.in_template() {
        return rsx! {button {id:"close-template",class:"btn btn-sm",onclick:move |_|desk.close_template(),"Back to design"}};
    }
    let waiting = s.writing || s.deleting;
    let current = s.project.as_ref().map(|p| p.name.as_str());
    let empty = choosing && current.is_none();
    rsx! {
        div {class:"project-switcher min-w-0 text-xs",
            button{id:"check-project-head",hidden:true,onclick:move |_|{spawn(async move{library.check_head(false).await;});},"Check saved revision"}
            button{id:"project-shortcut",hidden:true,onclick:move |_|{
                if !valid || waiting || state.peek().creating.is_some() {return}
                if !library.active(){desk.create(true);}
                else if library.local(){if library.keep_edits(){library.save();}}else{library.backup();}
            },"Save project"}
            button{id:"projects",class:"btn btn-sm max-w-full",aria_expanded:"{s.open}",aria_controls:"library",
                onclick:move |_|{
                    let open=!state.peek().open;
                    if open{state.write().open=true;desk.list(false);}else{library.close_drawer();}
                },
                title:current.unwrap_or("Save or open a project"),
                {crate::icon(crate::Icon::Projects)} span{class:"project-label","Projects"}
                if let Some(name)=current{span{class:"sr-only"," · {name} · "{desk.title()}}}
            }
            div{id:"save-status",role:"status",class:"wrap-anywhere","{status}"}
            if s.open {
                div{id:"library",role:"region",aria_label:"Projects",class:"fixed top-16 left-2 z-50 grid max-h-[82dvh] w-[min(36rem,94vw)] gap-3 overflow-auto rounded-box border border-base-300 bg-base-100 p-4 shadow-xl wrap-anywhere",
                    div{class:"flex items-center justify-between",
                        strong{class:"text-base",if empty{"Open a project"}else if s.creating.is_some(){"Create project"}else{{desk.title()}}}
                        button{class:"btn btn-sm",id:"close-projects",onclick:move |_|library.dismiss_and_return(),"Close"}
                    }
                    if !s.notice.is_empty(){p{role:"status",class:"font-bold","{s.notice}"}}
                    if empty{
                        p{"Choose your first component in the library before creating a project."}
                    }
                    if let Some(local)=s.creating {
                        NewProject{desk,local,valid}
                    }else{
                    if !empty{
                    section{class:"document-save grid gap-2",
                        if let Some(p)=&s.project {
                            strong{"{p.name} · {status}"}
                            if library.hardware_pending(){
                                div{class:"limit-warning",
                                    p{"Hardware changes are excluded from autosave."}
                                    button{class:"btn btn-sm",onclick:move |_|{library.keep_edits();},"Keep changes"}
                                    button{class:"btn btn-sm",onclick:move |_|{
                                        let mut s=state.write();
                                        let key=s.project.as_ref().unwrap().active.clone();
                                        s.hardware.remove(&key);
                                    },"Discard hardware changes"}
                                }
                            }
                            if let Some(plan)=library.plan_summary(){p{"{plan}"}}
                            if let Some(reason)=library.conflict(&desk.design.read(),&desk.engine.manifest()){p{class:"limit-warning","{reason}"}}
                            if s.local && (s.error.is_some()||s.newer){
                                div{class:"limit-warning",
                                    p{"Autosave paused. Keep this tab’s work before reloading the saved project."}
                                    button{class:"btn btn-sm",disabled:waiting,onclick:move |_|library.backup(),"Download rescue backup"}
                                }
                            }else{p{if s.local{"Edits autosave in this browser."}else{"This session ends on reload. Download a backup to keep all documents."}}}
                            h3{class:"font-semibold text-sm","Independent variant"}
                            p{"Copies the active design and saved hardware. Placements and locks start empty."}
                            div{class:"flex gap-2 flex-wrap",
                                button{class:"btn btn-sm",id:"save-variant",disabled:!valid||waiting,onclick:move |_|desk.duplicate(false),"Duplicate document"}
                                if p.current().plan.is_some(){
                                    p{class:"text-xs","Duplicate document starts without a print plan. To carry print settings over, choose:"}
                                    button{class:"btn btn-sm",id:"duplicate-quantities",disabled:!valid||waiting,onclick:move |_|desk.duplicate(true),"Duplicate with quantities and printer"}
                                }
                            }
                        }else{
                            button{class:"btn btn-primary btn-sm",id:"configuration-local",disabled:waiting||!valid,onclick:move |_|desk.create(true),"New local project"}
                            p{"Autosave this design and its variants in this browser."}
                        }
                        button{class:"btn btn-sm",id:"configuration-download",aria_describedby:"configuration-requires",disabled:!valid||s.deleting,onclick:move |_|crate::files::download_design(desk,&desk.design.peek()),{crate::files::DOWNLOAD_DESIGN}}
                        p{id:"configuration-requires","One editable "{design_name(&desk.design.read().model)}" v{desk.design.read().model_version} design. Excludes hardware notes and plate layouts. Use Prepare for print files."}
                        if cad_documents::supports_materialize(&desk.design.read().model){p{"Keep layout settings and notes private."}}
                    }
                    if s.project.is_none(){p{"Local to this browser profile and origin. Can be cleared. Keep private backups: names, trash and original STEP headers included."}}
                    if s.notice.contains(": model.unknown") || s.notice.contains(": model.version") {
                        p {id:"project-recovery",
                            "A required model or version is unavailable. Keep the original project and reopen it in a build that supports that model and version."
                        }
                    }
                    if s.project.is_none(){
                        p{"Switch generators to resume designs in this tab. Reloading clears them. A new project saves only the current design."}
                    }
                    }
                    if !tabs.is_empty(){
                        strong{"Designs kept in this tab"}
                        if s.project.is_some() && let Some(tab)=tabs.get("enclosure"){
                            p{"Private enclosure · finish measurements before adding. Design JSON excludes them."}
                            div{class:"grid grid-cols-3 gap-1",
                                for (i,key) in ["Width","Depth","Height"].into_iter().enumerate(){
                                    label{class:"text-xs","{key} · mm"
                                        input{id:"parked-{i}",class:"input input-sm w-full",r#type:"number",min:"0.001",max:"2000",step:"any",
                                            value:"{tab.hardware[i]}",oninput:move |e|{
                                                let mut tabs=desk.tabs;
                                                if let Some(tab)=tabs.write().get_mut("enclosure"){tab.hardware[i]=e.value();}
                                            }}
                                    }
                                }
                            }
                            button{id:"recover-enclosure",class:"btn btn-sm",disabled:!valid||waiting,onclick:move |_|desk.recover_enclosure(),"Add enclosure with private measurements"}
                        }
                        for spec in cad_documents::catalog().into_iter().filter(|spec|tabs.contains_key(spec.id)){
                            button{class:"btn btn-sm",onclick:move |_|{
                                if let Some(d)=desk.tabs.peek().get(spec.id) {
                                    crate::files::download_named(desk,&d.design,d.filename.as_deref());
                                }
                            },"Download {spec.name} JSON"}
                        }
                        p{"Private files may include original STEP text and headers."}
                    }
                    if let Some(p)=&s.project {
                        div{class:"grid gap-1 border-t border-base-300 pt-2",
                            h2{class:"font-semibold text-sm","Documents and variants · {p.documents.len()} of 8 including trash"}
                            if p.documents.iter().any(|d|d.trashed) && s.local {
                                button{class:"btn btn-sm",disabled:waiting||s.dirty,onclick:move |_|desk.archive_copy(),"Make compact copy without trash"}
                            }
                            p{"Switching resets undo and selection."}
                            for d in &p.documents {
                                {
                                    let id=d.id.clone();
                                    let compare=id.clone();
                                    let active=id==p.active;
                                    let end=&id[id.len()-6..];
                                    rsx!{
                                        div{key:"{id}",class:"project-document",
                                            if d.trashed{
                                                button{class:"btn btn-sm",onclick:move |_|desk.edit(|p|p.trash(&id,false)),"Restore {d.name} · {end}"}
                                            }else{
                                                button{class:"btn btn-sm min-w-0 flex-1 h-auto justify-start py-2 whitespace-normal",class:if active{"btn-primary"},
                                                    aria_describedby:"requires-{id}",
                                                    "data-document":"{d.id}",aria_pressed:"{active}",onclick:move |_|if !active{desk.edit(|p|p.activate(&id))},
                                                    "{d.name} · {end} · r{d.revision}"
                                                }
                                                span{id:"requires-{d.id}","data-requires":"{d.id}",class:"text-xs",
                                                    "Requires {d.design.model} v{d.design.model_version}"
                                                }
                                                if !active&&d.design.model==p.current().design.model && d.design.model_version==p.current().design.model_version {
                                                    button{class:"btn btn-sm","data-compare":"{d.id}",onclick:move |_|{
                                                        let mut s=state.write();
                                                        let Some(p)=s.project.as_ref() else{return};
                                                        if let Some(other)=p.live(&compare){
                                                            let mut lines=project::compare(&other.design,&p.current().design).unwrap_or_else(|e|vec![e]);
                                                             lines.insert(0,format!("{} → {} · {} parameter difference{}. Geometry unchecked.",other.name,p.current().name,lines.len(),if lines.len()==1{""}else{"s"}));
                                                             if [other,p.current()].iter().any(|d|d.plan.is_some()||d.hardware_mm.is_some()){
                                                                 lines.insert(1,requirements(other));
                                                                 lines.insert(2,requirements(p.current()));
                                                             }
                                                             wireframes.set(false);
                                                             s.compared=compare.clone();
                                                             s.comparison=lines;
                                                             crate::focus::reveal("comparison".into());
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
                                div{id:"comparison",tabindex:"-1",role:"region",aria_label:"Parameter comparison",
                                    class:"rounded-box bg-base-200 p-2",for line in &s.comparison {p{{difference(line)}}}
                                    if let Some(other)=p.live(&s.compared){
                                        button{class:"btn btn-sm mt-2",aria_expanded:wireframes(),onclick:move |_|wireframes.toggle(),
                                            if wireframes(){"Hide wireframes"}else{"Compare wireframes"}
                                        }
                                        if wireframes(){
                                            comparison::Wireframes{desk,other:other.design.clone(),current:p.current().design.clone(),names:[other.name.clone(),p.current().name.clone()]}
                                        }else if other.design.model=="washer"{
                                        {let pair=[other,p.current()];
                                        let scale=pair.iter().filter_map(|d|d.design.parameters["outside_diameter"].as_f64()).fold(1.,f64::max);
                                        rsx!{div{class:"grid grid-cols-2 gap-2",for d in pair{
                                            if let (Some(od),Some(bore))=(d.design.parameters["outside_diameter"].as_f64(),d.design.parameters["bore"].as_f64()){
                                                figure{
                                                    svg{view_box:"-55 -55 110 110",role:"img","aria-label":"{d.name} · diameter {od} mm, bore {bore} mm",
                                                        circle{r:50.*od/scale,fill:"var(--color-primary)"}
                                                        circle{r:50.*bore/scale,fill:"var(--color-base-200)"}
                                                    }
                                                    figcaption{"{d.name} · Ø{bore} mm"}
                                                }
                                            }
                                        }}}}
                                        }
                                    }
                                }
                            }
                            div{class:"flex flex-wrap gap-1",
                                button{class:"btn btn-sm",onclick:move |_|desk.edit(|p|{
                                    if let Some(n)=prompt("Rename document",&p.current().name){p.rename(&n)?;}Ok(())
                                }),"Rename document"}
                                button{class:"btn btn-sm",onclick:move |_|desk.edit(|p|{p.first();Ok(())}),"Move first"}
                                if desk.application == crate::services::Application::Customizer && cad_documents::supports_materialize(&p.current().design.model){
                                    button{class:"btn btn-sm",onclick:move |_|desk.fork(),"Fork assembly"}
                                }
                                button{class:"btn btn-sm",onclick:move |_|if confirm("Move active document to recoverable trash?"){
                                    desk.edit(|p|p.trash(&p.active.clone(),true))
                                },"Trash document"}
                            }
                            p{"Open design JSON to add another document."}
                            h3{class:"mt-3 font-semibold text-sm","Project and backups"}
                            p{"Keep a private backup. Browser storage can be cleared. Backups include names, trash and original STEP headers."}
                            div{class:"flex flex-wrap gap-1",
                                if s.local {
                                    button{id:"save-now",class:"btn btn-sm",disabled:!valid,onclick:move |_|if library.keep_edits(){library.save()},"Save now"}
                                    {let id=p.id.clone();rsx!{button{class:"btn btn-sm",disabled:waiting,onclick:move |_|desk.load(id.clone(),false,false),"Reload saved"}}}
                                }
                                button{class:"btn btn-sm",id:if !s.local{"configuration-local"}else{"save-copy"},disabled:waiting,onclick:move |_|desk.copy(true),"Save as copy"}
                                if s.local {
                                    button{class:"btn btn-sm",disabled:waiting,onclick:move |_|desk.copy(false),"Continue in session"}
                                }
                                button{class:"btn btn-sm btn-primary",id:"backup",onclick:move |_|library.backup(),"Download private backup"}
                                button{class:"btn btn-sm",onclick:move |_|desk.edit(|p|{
                                    if let Some(n)=prompt("Rename project",&p.name){p.name=cad_project::label(&n)?;}Ok(())
                                }),"Rename project"}
                            }
                        }
                    }
                    details{class:"project-browser",open:s.project.is_none(),
                    summary{class:"text-sm font-semibold cursor-pointer","Open, import or recover projects"}
                    div{class:"flex flex-wrap gap-1",
                        for (local,title,import) in [(true,"New local project","Import project"),(false,"New session","Open in session")]{
                            if !empty && (!local || s.project.is_some()){
                            button{class:"btn btn-sm",disabled:waiting||!valid,onclick:move |_|desk.create(local),"{title}"}
                            }
                            label{class:"file btn btn-sm relative overflow-hidden focus-within:outline-2","{import}"
                                input{r#type:"file",accept:".json",aria_label:"{import}",disabled:waiting,
                                    class:"absolute inset-0 w-full opacity-0",onchange:move |event:FormEvent|{
                                        let input=event.data().as_web_event().target().unwrap().unchecked_into::<web_sys::HtmlInputElement>();
                                        if let Some(f)=input.files().and_then(|a|a.get(0)){input.set_value("");desk.import(f,local);}
                                    }}
                            }
                        }
                    }
                    if !s.names.is_empty(){strong{"On this device · open or recover"}}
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
                    }
                    }
                    if s.local && s.creating.is_none(){
                        details{summary{class:"cursor-pointer","Manage local storage"}
                            button{class:"btn btn-sm btn-outline",disabled:waiting||s.dirty,onclick:move |_|desk.delete(),"Remove local project and recovery"}
                        }
                    }
                }
            }
        }
        if s.error.is_some() {
            details{class:"save-recovery",open:true,
                summary{class:"cursor-pointer font-semibold",
                    span{role:"alert",
                        if s.error.as_deref()==Some("Conflict") {"Another tab changed this project."}
                        else{"Local save failed."}
                    }
                }
                div{class:"flex flex-wrap gap-2 items-center",
                    p{"Your edits remain in this tab. Reloading replaces them with the saved version."}
                    button{class:"btn btn-sm",disabled:waiting,onclick:move |_|library.backup(),"Download private backup"}
                    button{class:"btn btn-sm",disabled:waiting||!valid,onclick:move |_|desk.copy(true),"Save as separate project"}
                }
            }
        }
    }
}
