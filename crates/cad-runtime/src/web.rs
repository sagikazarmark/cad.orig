use super::*;
use dioxus::prelude::*;
use js_sys::{Array, Reflect, Uint8Array};
use serde_json::json;
use wasm_bindgen::prelude::*;
use web_sys::{
    Blob, ErrorEvent, HtmlAnchorElement, MessageEvent, Url, Worker, WorkerOptions, WorkerType,
};

// Bump with engine-worker.js and cad-worker when the wire or scene contract changes.
const PROTOCOL: u32 = 1;
const RELOAD: &str = "Reload the page or update the UI and CAD worker together.";

/// Scope-owned, reactive handle. Copies refer to the same worker and scheduler.
#[derive(Clone, Copy, PartialEq)]
pub struct CadEngine {
    driver: Signal<Driver>,
    geometry: Signal<Option<Rc<Scene>>>,
    download_feedback: Option<Signal<String>>,
}

/// One discrete, display-only submission. The scheduler checks the request
/// number and scene identity before exposing an accepted revision.
#[derive(Clone, Copy, PartialEq)]
pub struct Validation {
    probe: CadEngine,
    epoch: u32,
    revision: u32,
    deadline: u64,
}

impl Validation {
    pub fn result(self, candidate: &Design) -> Option<Result<(), String>> {
        let d = self.probe.driver.read();
        let s = &d.scheduler;
        if (s.epoch(), s.revision()) != (self.epoch, self.revision) {
            return Some(Err("The geometry check was superseded.".into()));
        }
        if now() >= self.deadline {
            return Some(Err("Geometry check timed out".into()));
        }
        // This scheduler's revisions identify proposals, not saved jobs.
        // A retry starts a fresh validation worker when necessary.
        if s.failure().is_some() {
            let message = match &s.state {
                State::Rejected(errors) => {
                    let reason = errors
                        .iter()
                        .find(|e| !e.warning)
                        .map_or("Build rejected", |e| e.message.as_str());
                    format!("Modeling error: {reason}")
                }
                State::Failed(_, error) => {
                    let reason = if error.starts_with("Worker failed:") {
                        error.strip_suffix(RELOAD).unwrap_or(error).trim_end()
                    } else {
                        error.as_str()
                    };
                    reason.to_owned()
                }
                _ => "Invalid proposal. Check the parameters.".into(),
            };
            return Some(Err(message));
        }
        if !s.can_export() {
            return None;
        }
        Some(
            if d.display == Some(false)
                && s.latest.as_ref().is_some_and(|i| i.design == *candidate)
                && s.manifest()["configuration"] == json!(candidate)
            {
                Ok(())
            } else {
                Err("Geometry does not match the proposed edit.".into())
            },
        )
    }

    pub fn cancel(self) {
        self.probe.update(|d| {
            if (d.scheduler.epoch(), d.scheduler.revision()) == (self.epoch, self.revision) {
                d.fail(FailureKind::Worker, "Geometry check cancelled".into());
            }
        });
    }
}

/// Call once per component instance. The worker starts on the first valid
/// `generate`. Dropping the component disconnects the worker and timers.
pub fn use_cad_engine() -> CadEngine {
    CadEngine {
        driver: use_signal(Driver::default),
        geometry: use_signal(|| None),
        download_feedback: None,
    }
}

impl CadEngine {
    /// Attach the workspace's shared download status before starting the worker.
    pub fn with_download_feedback(mut self, feedback: Signal<String>) -> Self {
        self.download_feedback = Some(feedback);
        self
    }

    /// Dedicated validator. No typing debounce, retained export job or
    /// shared slot with the optional draft/inspection previews.
    pub fn validate_display(self, design: Design) -> Validation {
        let start = now();
        let deadline = start + TIMEOUT_MS;
        self.update(|d| {
            d.display = Some(false);
            d.check_deadline = Some(deadline);
            if d.scheduler.failed() {
                d.scheduler.restart(start);
            }
            d.scheduler.commit(design, start);
        });
        let d = self.driver.peek();
        Validation {
            probe: self,
            epoch: d.scheduler.epoch(),
            revision: d.scheduler.revision(),
            deadline,
        }
    }

    /// Dedicated, disposable Studio view. A display-only driver cannot
    /// subsequently issue export requests, even if its caller retains it.
    pub fn display(&self, design: Design, fine: bool) {
        self.update(|d| {
            d.display = Some(fine);
            if d.scheduler.failed() {
                d.scheduler.restart(now());
            }
            if d.scheduler.latest.is_none() {
                d.scheduler.commit(design, now());
            } else {
                d.scheduler.generate(Some(design), now());
            }
        });
    }

    /// Cancel the draft and release its scene without repeatedly spawning
    /// workers. Outstanding replies are stale by revision. Display-only
    /// status is sticky until the owning document scope drops.
    pub fn clear_display(&self) {
        self.update(|d| {
            if d.display.is_some() {
                d.scheduler.generate(None, now());
                d.scheduler.preview = None;
                d.scheduler.manifest = Value::Null;
            }
        });
    }

    pub fn showing(&self, design: &Design, fine: bool) -> bool {
        let d = self.driver.read();
        d.display == Some(fine)
            && d.scheduler.can_export()
            && d.scheduler
                .latest
                .as_ref()
                .is_some_and(|i| i.design == *design)
    }

    pub fn display_ready(&self) -> bool {
        let d = self.driver.read();
        d.display.is_some() && d.scheduler.can_export()
    }

    pub fn set_draft(&self, editing: bool) {
        self.update(|d| d.scheduler.set_draft(editing));
    }

    pub fn generate(&self, design: Option<Design>) {
        self.clear_feedback();
        self.update(|d| d.scheduler.generate(design, now()));
    }

    pub fn commit(&self, design: Design) {
        self.clear_feedback();
        self.update(|d| d.scheduler.commit(design, now()));
    }

    pub fn open(&self, design: Design) {
        self.update(|d| {
            d.stock = None;
            d.scheduler.open(design, now());
        });
    }

    pub fn restart(&self) {
        self.update(|d| {
            d.worker = None;
            d.scheduler.restart(now());
        });
    }

    fn clear_feedback(&self) {
        if let Some(mut feedback) = self.download_feedback {
            feedback.set(String::new());
        }
    }

    pub fn export(&self, ext: ExportFormat, part: Option<String>) {
        self.export_named(ext, part, None)
    }

    pub fn export_named(&self, ext: ExportFormat, part: Option<String>, stem: Option<String>) {
        self.update(|d| {
            if d.display.is_none() && d.scheduler.export(ext, part) {
                d.stem = stem;
                self.clear_feedback();
            }
        });
    }

    pub fn preview(&self) -> Option<Rc<Scene>> {
        self.geometry.read().clone()
    }

    /// Identifies accepted geometry across exports, including a failed
    /// transfer. Reopening identical inputs still changes this identity.
    pub fn accepted_job(&self, design: &Design) -> Option<(u32, u32)> {
        let d = self.driver.read();
        let s = &d.scheduler;
        (d.display.is_none() && !s.draft && s.current() && s.latest.as_ref()?.design == *design)
            .then(|| (s.epoch(), s.revision()))
    }

    /// A pending pick keeps the retained build while export is disabled.
    /// The editor must also check its own draft generation and authority.
    pub fn retained_build(&self, design: &Design, draft: bool) -> Option<Ticket> {
        let d = self.driver.read();
        let s = &d.scheduler;
        if d.display.is_some() || s.draft != draft || s.latest.as_ref()?.design != *design {
            return None;
        }
        s.build_ticket()
    }

    pub fn cancel_stock(&self) {
        self.update(|d| d.scheduler.cancel_stock());
    }

    pub fn stock(&self) -> Option<Rc<str>> {
        let d = self.driver.read();
        let (ticket, stock) = d.stock.as_ref()?;
        (ticket.epoch == d.scheduler.epoch() && ticket.revision == d.scheduler.revision())
            .then(|| stock.clone())
    }

    pub fn manifest(&self) -> Value {
        self.driver.read().scheduler.manifest().clone()
    }

    pub fn status(&self) -> String {
        self.driver.read().scheduler.status()
    }

    pub fn failure(&self) -> Option<FailureKind> {
        self.driver.read().scheduler.failure()
    }

    /// Current modeling rejection only. Superseded jobs cannot publish findings.
    pub fn modeling_diagnostics(&self) -> Vec<Diagnostic> {
        self.driver.read().scheduler.diagnostics().to_vec()
    }

    pub fn can_export(&self) -> bool {
        let d = self.driver.read();
        d.display.is_none() && d.scheduler.can_export()
    }

    pub fn diagnostics(&self) -> String {
        let d = self.driver.read();
        let s = &d.scheduler;
        let m = &d.metrics;
        json!({
            "epoch": s.epoch(), "revision": s.revision(), "failure":s.failure(),
            "accepted": s.accepted(), "diagnostics": s.diagnostics(),
            "active": s.active(), "status": s.status(), "can_export": d.display.is_none() && s.can_export(),
            "manifest": s.manifest(), "timings": s.manifest().get("timings_ms"),
            "capacity": m.capacity, "initialCapacity": m.initial_capacity,
            "ready": m.ready, "worker": m.worker, "coupon": m.coupon,
            "transfer": m.transfer, "encoding": m.encoding, "decode": m.decode,
            "bytes": m.bytes, "artifact": m.artifact, "start": m.start,
            "received": m.received, "build": m.build,
        })
        .to_string()
    }

    fn update(mut self, action: impl FnOnce(&mut Driver)) {
        let handle = self;
        let Ok(mut d) = self.driver.try_write() else {
            return;
        };
        let before = d.scheduler.accepted();
        action(&mut d);
        // Keep geometry subscribers (in particular, BVH construction) asleep
        // across edits, timers, errors, exports and worker restarts.
        if before != d.scheduler.accepted() {
            self.geometry.set(d.scheduler.preview());
        }
        if let Err(error) = d.drive(handle) {
            d.fail(FailureKind::Worker, format!("CAD worker: {error:?}"));
            d.urls.clear();
        }
    }
}

fn clock() -> web_sys::Performance {
    web_sys::window().unwrap().performance().unwrap()
}

fn now() -> u64 {
    clock().now() as u64
}

#[derive(Default)]
struct Metrics {
    ready: Option<f64>,
    worker: Option<f64>,
    coupon: Option<u32>,
    capacity: Option<u64>,
    initial_capacity: Option<u64>,
    transfer: Option<f64>,
    encoding: Option<f64>,
    decode: Option<f64>,
    bytes: Option<u32>,
    start: Option<f64>,
    received: Option<f64>,
    build: Option<f64>,
    artifact: Value,
}

#[derive(Default)]
struct Driver {
    stem: Option<String>,
    display: Option<bool>,
    check_deadline: Option<u64>,
    stock: Option<(Ticket, Rc<str>)>,
    scheduler: Scheduler,
    worker: Option<Session>,
    timer: Option<Timer>,
    metrics: Metrics,
    urls: Vec<Download>,
}

impl Driver {
    fn fail(&mut self, kind: FailureKind, message: String) {
        self.check_deadline = None;
        self.scheduler.fault(self.scheduler.epoch(), kind, message);
        self.worker = None;
        self.timer = None;
    }

    fn drive(&mut self, handle: CadEngine) -> Result<(), JsValue> {
        self.timer = None;
        let time = now();
        if self.check_deadline.is_some_and(|until| time >= until) {
            self.fail(FailureKind::Timeout, "Geometry check timed out".into());
            return Ok(());
        }
        self.urls.retain(|url| url.expires > time);
        if let Some(command) = self.scheduler.poll(time) {
            if command.operation == Operation::Start {
                self.metrics = Metrics::default();
                self.worker = Some(Session::new(handle, command.ticket.epoch)?);
            }
            self.metrics.start = Some(clock().now());
            // Keep design numbers (including large integers) out of JS Number.
            let mut fields = json!(command);
            fields["protocol"] = json!(PROTOCOL);
            if let Some(design) = fields.get_mut("design") {
                *design = Value::String(design.to_string());
                if let Some(fine) = self.display {
                    fields["kind"] = json!("display-v1");
                    fields["fine"] = json!(fine);
                }
            }
            let request = js_sys::JSON::parse(&fields.to_string())?;
            self.worker
                .as_ref()
                .ok_or("Worker unavailable")?
                .worker
                .post_message(&request)?;
        }
        if self.scheduler.failed() {
            self.worker = None;
        }
        if self.scheduler.failure().is_some() || self.scheduler.can_export() {
            self.check_deadline = None;
        }
        let deadline = self
            .scheduler
            .wake_at()
            .into_iter()
            .chain(self.check_deadline)
            .chain(self.urls.iter().map(|d| d.expires))
            .min();
        if let Some(due) = deadline {
            self.timer = Some(Timer::new(handle, due)?);
        }
        Ok(())
    }

    fn message(&mut self, data: JsValue, feedback: Option<Signal<String>>) {
        let p = clock();
        let received = p.now();
        // Uncorrelated replies cannot clear the watchdog or abort a new job.
        let Some(ticket) = ticket(&data) else { return };
        // A trap poisons this worker even if its job has since been superseded.
        if let Some(message) = get(&data, "trap").as_string() {
            self.scheduler.fault(
                ticket.epoch,
                FailureKind::Trap,
                format!("WASM trap: {message}"),
            );
            return;
        }
        // The timer task and the message task may both be waiting for the UI.
        if self
            .scheduler
            .wake_at()
            .is_some_and(|deadline| received as u64 >= deadline)
            && self.scheduler.active().is_some()
        {
            self.scheduler.poll(received as u64);
            return;
        }
        let metrics = &mut self.metrics;
        let artifact = self.scheduler.receive(ticket, || {
            let meta = get(&data, "meta")
                .as_string()
                .ok_or("Missing reply metadata")?;
            let response: Response = serde_json::from_str(&meta).map_err(|e| e.to_string())?;
            if response.protocol != PROTOCOL {
                let worker = response
                    .protocol
                    .as_u64()
                    .map_or_else(|| "unversioned".into(), |v| v.to_string());
                return Err(format!(
                    "CAD protocol mismatch (UI {PROTOCOL}, worker {worker}). {RELOAD}"
                ));
            }
            let sent = get(&data, "sent")
                .as_f64()
                .ok_or("Missing worker timestamp")?;
            let transfer = (p.time_origin() + received - sent).max(0.);
            metrics.capacity = Some(response.capacity);
            let bytes = || {
                get(&data, "bytes")
                    .dyn_into::<Uint8Array>()
                    .ok()
                    .filter(|b| b.length() > 0)
                    .ok_or("Invalid worker buffer")
            };
            match response.body {
                Body::Ready { coupon } => {
                    metrics.coupon = Some(coupon);
                    metrics.worker = Some(received);
                    metrics.ready = metrics.start.map(|t| received - t);
                    metrics.initial_capacity = metrics.capacity;
                    Ok(Output::Ready)
                }
                Body::Preview { manifest, encoding } => {
                    let buffer = bytes()?;
                    let manifest = serde_json::from_str(&manifest).map_err(|e| e.to_string())?;
                    let t = p.now();
                    let scene = Scene::decode(&buffer.to_vec())?;
                    metrics.decode = Some(p.now() - t);
                    metrics.received = Some(received);
                    metrics.build = metrics.start.map(|t| received - t);
                    metrics.bytes = Some(buffer.length());
                    metrics.transfer = Some(transfer);
                    metrics.encoding = Some(encoding);
                    Ok(Output::Preview { scene, manifest })
                }
                Body::Artifact { ext, part, ms } => {
                    let bytes = bytes()?;
                    let public_part = if matches!(ext, ExportFormat::Plate | ExportFormat::Plates) {
                        None
                    } else {
                        part.as_ref()
                    };
                    metrics.artifact = json!({
                        "ext": ext, "part": public_part, "ms": ms, "bytes": bytes.length(),
                        "revision": ticket.revision, "transfer": transfer,
                    });
                    Ok(Output::Artifact { ext, part, bytes })
                }
                Body::Modeling { diagnostics } => Ok(Output::ModelingError(diagnostics)),
                Body::Error { message } => Err(message),
            }
        });
        if let Some(mut a) = artifact {
            if a.filename == "interference.json" {
                // Scheduler::receive accepted the exact build and request.
                match serde_json::from_slice::<Value>(&a.bytes.to_vec()) {
                    Ok(pairs) if pairs.is_array() => {
                        self.scheduler.manifest["interference"] = pairs
                    }
                    _ => self.fail(FailureKind::Serialization, "Invalid assembly check".into()),
                }
                return;
            }
            if a.filename == "stock.json" {
                match String::from_utf8(a.bytes.to_vec()) {
                    Ok(text) => self.stock = Some((a.ticket, text.into())),
                    Err(_) => self.fail(
                        FailureKind::Serialization,
                        "Invalid manufacturing response".into(),
                    ),
                }
                return;
            }
            if let Some(stem) = self.stem.take() {
                let ext = a.filename.rsplit_once('.').map_or("bin", |(_, ext)| ext);
                a.filename = format!("{stem}.{ext}");
            }
            match Download::new(&a) {
                Ok(url) => {
                    self.urls.push(url);
                    if let Some(mut feedback) = feedback {
                        feedback.set(format!("Download started: {}", a.filename));
                    }
                }
                Err(e) => self.fail(FailureKind::Download, format!("Download failed: {e:?}")),
            }
        }
    }
}

#[derive(Deserialize)]
struct Response {
    // Let legacy ready replies reach the explicit recovery diagnostic.
    #[serde(default)]
    protocol: Value,
    capacity: u64,
    #[serde(flatten)]
    body: Body,
}

// Serde buffers flattened, internally tagged fields through deserialize_any.
// With serde_json/arbitrary_precision (Studio) a decimal is then a private
// number map; Number can read both that representation and a normal float.
fn millis<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    serde_json::Number::deserialize(d)?
        .as_f64()
        .ok_or_else(|| serde::de::Error::custom("invalid worker duration"))
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Body {
    Ready {
        coupon: u32,
    },
    Preview {
        manifest: String,
        #[serde(deserialize_with = "millis")]
        encoding: f64,
    },
    Artifact {
        ext: ExportFormat,
        part: Option<String>,
        #[serde(deserialize_with = "millis")]
        ms: f64,
    },
    Error {
        message: String,
    },
    Modeling {
        diagnostics: Vec<Diagnostic>,
    },
}

fn get(data: &JsValue, field: &str) -> JsValue {
    Reflect::get(data, &field.into()).unwrap_or_default()
}

fn ticket(data: &JsValue) -> Option<Ticket> {
    let number = |name| {
        let n = get(data, name).as_f64()?;
        (n == n as u32 as f64).then_some(n as u32)
    };
    Some(Ticket {
        epoch: number("epoch")?,
        revision: number("revision")?,
        request: number("request")?,
    })
}

struct Session {
    worker: Worker,
    _message: Closure<dyn FnMut(MessageEvent)>,
    _error: Closure<dyn FnMut(ErrorEvent)>,
    _invalid: Closure<dyn FnMut()>,
}

impl Session {
    fn new(handle: CadEngine, epoch: u32) -> Result<Self, JsValue> {
        let options = WorkerOptions::new();
        options.set_type(WorkerType::Module);
        let worker = Worker::new_with_options("./engine-worker.js", &options)?;
        let message = Closure::new(move |e: MessageEvent| {
            handle.update(|d| {
                if d.scheduler.epoch() == epoch {
                    d.message(e.data(), handle.download_feedback);
                }
            });
        });
        let error = Closure::new(move |e: ErrorEvent| {
            e.prevent_default();
            let description = e.message();
            handle.update(|d| {
                d.scheduler.fault(
                    epoch,
                    FailureKind::Worker,
                    format!("Worker failed: {description}. {RELOAD}"),
                )
            });
        });
        let invalid = Closure::new(move || {
            handle.update(|d| {
                d.scheduler.fault(
                    epoch,
                    FailureKind::Serialization,
                    "Worker message error".into(),
                )
            });
        });
        worker.set_onmessage(Some(message.as_ref().unchecked_ref()));
        worker.set_onerror(Some(error.as_ref().unchecked_ref()));
        worker.set_onmessageerror(Some(invalid.as_ref().unchecked_ref()));
        Ok(Self {
            worker,
            _message: message,
            _error: error,
            _invalid: invalid,
        })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.worker.set_onmessage(None);
        self.worker.set_onerror(None);
        self.worker.set_onmessageerror(None);
        self.worker.terminate();
    }
}

struct Timer {
    id: i32,
    _callback: Closure<dyn FnMut()>,
}

impl Timer {
    fn new(handle: CadEngine, due: u64) -> Result<Self, JsValue> {
        let callback = Closure::new(move || handle.update(|_| {}));
        let id = web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                callback.as_ref().unchecked_ref(),
                due.saturating_sub(now()) as i32,
            )?;
        Ok(Self {
            id,
            _callback: callback,
        })
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        web_sys::window()
            .unwrap()
            .clear_timeout_with_handle(self.id);
    }
}

struct Download {
    url: String,
    expires: u64,
}

impl Download {
    fn new(artifact: &Artifact<Uint8Array>) -> Result<Self, JsValue> {
        let document = web_sys::window().unwrap().document().ok_or("No document")?;
        let link: HtmlAnchorElement = document.create_element("a")?.dyn_into()?;
        let parts = Array::of1(&artifact.bytes);
        let blob = Blob::new_with_u8_array_sequence(&parts)?;
        let url = Url::create_object_url_with_blob(&blob)?;
        link.set_href(&url);
        link.set_download(&artifact.filename);
        link.click();
        Ok(Self {
            url,
            expires: now() + 1000,
        })
    }
}

impl Drop for Download {
    fn drop(&mut self) {
        let _ = Url::revoke_object_url(&self.url);
    }
}
