//! One CAD session. The host supplies a monotonic millisecond clock and executes
//! scheduler commands. No threads, DOM or CAD kernel needed for the state machine.
use parameters::{Design, Diagnostic};
use preview::{Packet, Scene};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::rc::Rc;

#[cfg(feature = "web")]
mod web;
#[cfg(feature = "web")]
pub use web::{CadEngine, Validation, use_cad_engine};

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub mod native;

pub const DEBOUNCE_MS: u64 = 150;
pub const TIMEOUT_MS: u64 = 15_000;
pub const EXPORT_TIMEOUT_MS: u64 = 90_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Step,
    Stl,
    Glb,
    #[serde(rename = "3mf")]
    ThreeMf,
    Zip,
    Prototype,
    Interference,
    Stock,
    Plate,
    Plates,
    Manifest,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Step => "step",
            Self::Stl => "stl",
            Self::Glb => "glb",
            Self::ThreeMf => "3mf",
            Self::Zip => "zip",
            Self::Prototype => "prototype",
            Self::Interference => "interference",
            Self::Stock => "stock",
            Self::Plate => "plate",
            Self::Plates => "plates",
            Self::Manifest => "manifest",
        }
    }
}

/// A revision identifies geometry. A separate request number distinguishes
/// successive exports of that same geometry, including the same format.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Ticket {
    pub epoch: u32,
    pub revision: u32,
    pub request: u32,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Operation {
    Start,
    Build {
        design: Design,
    },
    Export {
        ext: ExportFormat,
        part: Option<String>,
    },
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Command {
    #[serde(flatten)]
    pub ticket: Ticket,
    #[serde(flatten)]
    pub operation: Operation,
}

/// The byte container is host-specific: a browser artifact never needs to
/// enter UI WASM memory.
pub enum Output<B> {
    Ready,
    Preview {
        scene: Scene,
        manifest: Value,
    },
    Artifact {
        ext: ExportFormat,
        part: Option<String>,
        bytes: B,
    },
    /// The kernel rejected this input but remains usable for a different build.
    ModelingError(Vec<Diagnostic>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub enum FailureKind {
    InvalidParameters,
    Modeling,
    Serialization,
    Worker,
    Trap,
    Timeout,
    Download,
}

#[derive(Debug)]
pub struct Artifact<B> {
    pub ticket: Ticket,
    pub filename: String,
    pub bytes: B,
}

#[derive(Debug)]
struct Inputs {
    design: Design,
    due: u64,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Dormant,
    Starting,
    Running,
    Rejected(Vec<Diagnostic>),
    Failed(FailureKind, String),
}

#[derive(Debug)]
struct Flight {
    command: Command,
    deadline: u64,
    discard: bool,
}

#[derive(Default)]
pub struct Scheduler {
    epoch: u32,
    revision: u32,
    request: u32,
    state: State,
    latest: Option<Inputs>,
    active: Option<Flight>,
    export: Option<(ExportFormat, Option<String>)>,
    draft: bool,
    built: Option<Ticket>,
    preview: Option<Rc<Scene>>,
    manifest: Value,
}

impl Scheduler {
    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn preview(&self) -> Option<Rc<Scene>> {
        self.preview.clone()
    }

    pub fn accepted(&self) -> Option<u32> {
        self.preview.as_ref().map(|s| s.bodies()[0].mesh.revision)
    }

    /// The actual retained build, independent of later export requests.
    /// Old geometry may remain visible after a failure or a new submission.
    pub fn build_ticket(&self) -> Option<Ticket> {
        self.built.filter(|t| {
            matches!(self.state, State::Running)
                && self.current()
                && self.active.is_none()
                && self.export.is_none()
                && t.epoch == self.epoch
                && t.revision == self.revision
        })
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        match &self.state {
            State::Rejected(errors) => errors,
            _ => &[],
        }
    }

    pub fn manifest(&self) -> &Value {
        &self.manifest
    }

    pub fn active(&self) -> Option<&Command> {
        self.active.as_ref().map(|f| &f.command)
    }

    pub fn failed(&self) -> bool {
        matches!(self.state, State::Failed(..))
    }

    pub fn failure(&self) -> Option<FailureKind> {
        match self.state {
            State::Failed(kind, _) => Some(kind),
            State::Rejected(_) => Some(FailureKind::Modeling),
            _ if self.revision != 0 && self.latest.is_none() => {
                Some(FailureKind::InvalidParameters)
            }
            _ => None,
        }
    }

    fn current(&self) -> bool {
        self.accepted() == Some(self.revision)
    }

    pub fn can_export(&self) -> bool {
        matches!(self.state, State::Running)
            && !self.draft
            && self.current()
            && self.active.is_none()
            && self.export.is_none()
    }

    /// Cancel only the measurement. Leave the slot occupied until the
    /// matching reply arrives, so a second request cannot overtake it.
    pub fn cancel_stock(&mut self) {
        if matches!(self.export, Some((ExportFormat::Stock, _))) {
            self.export = None;
        }
        if let Some(f) = &mut self.active
            && matches!(
                f.command.operation,
                Operation::Export {
                    ext: ExportFormat::Stock,
                    ..
                }
            )
        {
            f.discard = true;
        }
    }

    /// An unapplied occurrence or parameter edit keeps the committed job
    /// alive. Cancel can restore eligibility without a trip to the kernel.
    pub fn set_draft(&mut self, editing: bool) {
        self.draft = editing;
        if editing {
            self.export = None;
            if let Some(f) = self.active.as_mut()
                && matches!(f.command.operation, Operation::Export { .. })
            {
                f.discard = true;
            }
        }
    }

    pub fn status(&self) -> String {
        let rev = self.revision;
        let mut text = match &self.state {
            State::Failed(_, error) => format!("{error} · Restart CAD to retry build {rev}"),
            State::Rejected(errors) => {
                let error = errors
                    .iter()
                    .find(|e| !e.warning)
                    .map_or("Build rejected", |e| e.message.as_str());
                format!("Modeling error in build {rev}: {error} · Edit inputs or restart CAD")
            }
            State::Dormant if rev == 0 => "CAD idle".into(),
            _ if self.latest.is_none() => {
                format!("Invalid build {rev} · Check design parameters")
            }
            State::Starting => format!("Starting CAD for build {rev}"),
            _ if !self.current() => format!("Building geometry · {rev}"),
            _ if self.draft => format!("Unapplied edits · showing build {rev}"),
            _ if matches!(self.export, Some((ExportFormat::Interference, _)))
                || self.active.as_ref().is_some_and(|a| {
                    matches!(
                        a.command.operation,
                        Operation::Export {
                            ext: ExportFormat::Interference,
                            ..
                        }
                    )
                }) =>
            {
                "Checking assembly fit…".into()
            }
            _ if !self.can_export() => format!("Exporting build {rev}"),
            _ => format!("Ready · build {rev}"),
        };
        if (!self.current() || self.failed())
            && let Some(previous) = self.accepted()
        {
            text.push_str(&format!(" · last valid build {previous}"));
        }
        text
    }

    /// Even an incomplete edit invalidates all prior work and pending exports.
    /// Keep the previous preview available until a replacement is validated.
    pub fn generate(&mut self, design: Option<Design>, now: u64) {
        self.schedule(design, now, DEBOUNCE_MS);
    }

    /// A discrete choice or explicit Apply has no intermediate typing to
    /// debounce. It still goes through the same single-flight queue.
    pub fn commit(&mut self, design: Design, now: u64) {
        self.schedule(Some(design), now, 0);
    }

    /// A preview is a fallback only within the same open document.
    pub fn open(&mut self, design: Design, now: u64) {
        self.preview = None;
        self.manifest = Value::Null;
        self.set_draft(false);
        self.commit(design, now);
    }

    fn schedule(&mut self, design: Option<Design>, now: u64, delay: u64) {
        self.revision += 1;
        self.export = None;
        self.latest = None;
        if matches!(self.state, State::Rejected(_)) {
            self.state = State::Running;
        }
        let Some(design) = design else { return };
        let first = matches!(self.state, State::Dormant);
        self.latest = Some(Inputs {
            design,
            due: if first { now } else { now + delay },
        });
        if first {
            self.epoch += 1;
            self.state = State::Starting;
        }
    }

    /// Discard the whole previous worker. Regeneration always gets new face
    /// identities, even if the input values are unchanged.
    pub fn restart(&mut self, now: u64) {
        self.epoch += 1;
        self.active = None;
        self.export = None;
        self.state = State::Starting;
        if let Some(inputs) = &mut self.latest {
            self.revision += 1;
            inputs.due = now;
        }
    }

    pub fn export(&mut self, ext: ExportFormat, part: Option<String>) -> bool {
        if !self.can_export() {
            return false;
        }
        if let Some(id) = &part
            && !matches!(ext, ExportFormat::Plate | ExportFormat::Plates)
            && !(ext == ExportFormat::Zip
                && matches!(id.as_str(), "-fit-override" | "-fit-unchecked"))
            && !self.manifest["parts"].as_array().is_some_and(|parts| {
                parts
                    .iter()
                    .any(|p| p["id"] == *id && p["reference"] == false)
            })
        {
            return false;
        }
        self.export = Some((ext, part));
        true
    }

    /// Worker-wide faults (load, trap, transport, timeout) invalidate the
    /// session even if inputs have changed. Job errors go through `receive`.
    pub fn fault(&mut self, epoch: u32, kind: FailureKind, message: String) {
        if self.epoch == epoch && !self.failed() {
            self.state = State::Failed(kind, message);
            self.active = None;
            self.export = None;
        }
    }

    /// Call after an input/event and when `wake_at` expires. Only this method
    /// starts work. No debounce timer is needed while the worker is busy.
    pub fn poll(&mut self, now: u64) -> Option<Command> {
        if let Some(f) = &self.active {
            if now >= f.deadline {
                self.fault(
                    self.epoch,
                    FailureKind::Timeout,
                    "CAD timeout: the worker did not finish in time".into(),
                );
            }
            return None;
        }
        let operation = match self.state {
            State::Dormant | State::Failed(..) | State::Rejected(_) => return None,
            State::Starting => Operation::Start,
            State::Running if self.current() => {
                let (ext, part) = self.export.take()?;
                Operation::Export { ext, part }
            }
            State::Running => {
                let i = self.latest.as_ref().filter(|i| now >= i.due)?;
                Operation::Build {
                    design: i.design.clone(),
                }
            }
        };
        self.request += 1;
        let command = Command {
            ticket: Ticket {
                epoch: self.epoch,
                revision: self.revision,
                request: self.request,
            },
            operation,
        };
        self.active = Some(Flight {
            command: command.clone(),
            discard: false,
            deadline: now
                + if matches!(command.operation, Operation::Export { .. }) {
                    EXPORT_TIMEOUT_MS
                } else {
                    TIMEOUT_MS
                },
        });
        Some(command)
    }

    /// Absolute monotonic milliseconds. Query after `poll`.
    pub fn wake_at(&self) -> Option<u64> {
        if let Some(f) = &self.active {
            return Some(f.deadline);
        }
        if matches!(self.state, State::Running) && !self.current() {
            return self.latest.as_ref().map(|i| i.due);
        }
        None
    }

    /// Reject mismatched replies without consuming the active slot. An exact
    /// completion for a superseded job releases the slot, but its payload
    /// (including an error) is never evaluated. Start belongs to the epoch.
    pub fn receive<B>(
        &mut self,
        ticket: Ticket,
        payload: impl FnOnce() -> Result<Output<B>, String>,
    ) -> Option<Artifact<B>> {
        if self.active()?.ticket != ticket {
            return None;
        }
        let flight = self.active.take()?;
        if flight.discard {
            return None;
        }
        let operation = flight.command.operation;
        if operation != Operation::Start && ticket.revision != self.revision {
            return None;
        }
        match (operation, payload()) {
            (Operation::Start, Ok(Output::Ready)) => self.state = State::Running,
            (Operation::Build { design }, Ok(Output::Preview { scene, manifest }))
                if matches_build(&scene, &manifest, &design, ticket.revision) =>
            {
                // Scene::new/decode validated the packets and instance transforms.
                self.built = Some(ticket);
                self.preview = Some(Rc::new(scene));
                self.manifest = manifest;
            }
            (
                Operation::Export { ext, part },
                Ok(Output::Artifact {
                    ext: actual,
                    part: target,
                    bytes,
                }),
            ) if ext == actual && part == target && self.current() => {
                let prepared = match ext {
                    ExportFormat::Interference => Some("interference.json"),
                    ExportFormat::Stock => Some("stock.json"),
                    ExportFormat::Plate => Some("plate.3mf"),
                    ExportFormat::Plates => Some("plates.zip"),
                    _ => None,
                };
                if let Some(filename) = prepared {
                    return Some(Artifact {
                        ticket,
                        filename: filename.into(),
                        bytes,
                    });
                }
                let model = &self.latest.as_ref()?.design.model;
                let part = part.map_or_else(String::new, |p| format!("-{p}"));
                let suffix = match ext {
                    ExportFormat::Manifest => "manifest.json",
                    ExportFormat::Prototype => "prototype.zip",
                    _ => ext.extension(),
                };
                return Some(Artifact {
                    ticket,
                    filename: format!("{model}{part}-r{}.{suffix}", ticket.revision),
                    bytes,
                });
            }
            (Operation::Build { .. }, Ok(Output::ModelingError(errors))) => {
                self.state = State::Rejected(errors);
            }
            (_, Err(error)) => self.fault(ticket.epoch, FailureKind::Serialization, error),
            _ => self.fault(
                ticket.epoch,
                FailureKind::Serialization,
                "Invalid CAD reply".into(),
            ),
        }
        None
    }
}

// Scene validates its own mesh data, but the manifest travels separately.
// In particular, picking an instance must identify the same exportable part.
fn matches_build(scene: &Scene, manifest: &Value, design: &Design, revision: u32) -> bool {
    let Some(instances) = manifest["instances"].as_array() else {
        return false;
    };
    !scene.bodies().is_empty()
        && manifest["revision"] == revision
        && manifest["configuration"] == serde_json::json!(design)
        && scene.bodies().len() == instances.len()
        && scene.bodies().iter().all(|b| {
            b.mesh.revision == revision
                && manifest["instances"][b.instance.0 as usize]["part"] == b.part.0
                && manifest["parts"][b.part.0 as usize]["id"].is_string()
        })
}

/// Synchronous backend boundary. Keep each backend on one owner thread.
pub trait Backend {
    fn execute(&mut self, command: Command) -> Result<Output<Vec<u8>>, String>;
}

/// Deterministic adapter without OCCT. Its export bytes are test markers.
#[derive(Default)]
pub struct Mock {
    job: Option<(u32, u32)>,
}

impl Backend for Mock {
    fn execute(&mut self, command: Command) -> Result<Output<Vec<u8>>, String> {
        let t = command.ticket;
        match command.operation {
            Operation::Start => {
                self.job = None;
                Ok(Output::Ready)
            }
            Operation::Build { design } => {
                self.job = Some((t.epoch, t.revision));
                let mut packet = Packet::fixed();
                packet.revision = t.revision;
                Ok(Output::Preview {
                    scene: Scene::single(packet),
                    manifest: serde_json::json!({
                        "revision": t.revision, "configuration": design,
                        "parts": [{"id": "wedge", "reference": false}],
                        "instances": [{"part": 0}],
                    }),
                })
            }
            Operation::Export { ext, part } if self.job == Some((t.epoch, t.revision)) => {
                Ok(Output::Artifact {
                    ext,
                    part,
                    bytes: ext.extension().as_bytes().into(),
                })
            }
            _ => Err("Missing mock job".into()),
        }
    }
}
