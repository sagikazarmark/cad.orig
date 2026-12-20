//! One CAD session. The host supplies a monotonic millisecond clock and executes
//! scheduler commands. No threads, DOM or CAD kernel needed for the state machine.
use preview::Packet;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

#[cfg(feature = "web")]
mod web;
#[cfg(feature = "web")]
pub use web::{CadEngine, use_cad_engine};

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub mod native;

pub const DEBOUNCE_MS: u64 = 150;
pub const TIMEOUT_MS: u64 = 15_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Step,
    Stl,
    Glb,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Step => "step",
            Self::Stl => "stl",
            Self::Glb => "glb",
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
    Build { model: String, gap: String },
    Export { ext: ExportFormat },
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
#[derive(Debug)]
pub enum Output<B> {
    Ready,
    Preview {
        packet: Arc<Packet>,
        manifest: Value,
    },
    Artifact {
        ext: ExportFormat,
        bytes: B,
    },
    /// The kernel rejected this input but remains usable for a different build.
    ModelingError(String),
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
    model: String,
    gap: String,
    due: u64,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Dormant,
    Starting,
    Running,
    Rejected(String),
    Failed(FailureKind, String),
}

#[derive(Debug)]
struct Flight {
    command: Command,
    deadline: u64,
}

#[derive(Debug, Default)]
pub struct Scheduler {
    epoch: u32,
    revision: u32,
    request: u32,
    state: State,
    latest: Option<Inputs>,
    active: Option<Flight>,
    export: Option<ExportFormat>,
    preview: Option<Arc<Packet>>,
    manifest: Value,
}

impl Scheduler {
    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn preview(&self) -> Option<Arc<Packet>> {
        self.preview.clone()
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
        self.preview
            .as_ref()
            .is_some_and(|p| p.revision == self.revision)
    }

    pub fn can_export(&self) -> bool {
        matches!(self.state, State::Running)
            && self.current()
            && self.active.is_none()
            && self.export.is_none()
    }

    pub fn status(&self) -> String {
        let rev = self.revision;
        let mut text = match &self.state {
            State::Failed(_, error) => format!("{error} · Restart CAD to retry r{rev}"),
            State::Rejected(error) => {
                format!("Modeling error r{rev}: {error} · Edit inputs or restart CAD")
            }
            State::Dormant if rev == 0 => "CAD idle".into(),
            _ if self.latest.is_none() => {
                format!("Invalid r{rev} · Choose NUC7 or NUC8 and a gap from 0 to 1 mm")
            }
            State::Starting => format!("Starting CAD for r{rev}"),
            _ if !self.current() => format!("Building r{rev}"),
            _ if !self.can_export() => format!("Exporting r{rev}"),
            _ => format!("Ready · r{rev}"),
        };
        if (!self.current() || self.failed())
            && let Some(p) = &self.preview
        {
            text.push_str(&format!(" · last valid r{}", p.revision));
        }
        text
    }

    /// Even an incomplete edit invalidates all prior work and pending exports.
    /// Keep the previous preview available until a replacement is validated.
    pub fn generate(&mut self, model: &str, gap: &str, now: u64) {
        self.revision += 1;
        self.export = None;
        self.latest = None;
        if matches!(self.state, State::Rejected(_)) {
            self.state = State::Running;
        }
        if !matches!(model, "nuc7" | "nuc8")
            || !gap.parse::<f64>().is_ok_and(|v| (0.0..=1.0).contains(&v))
        {
            return;
        }
        let first = matches!(self.state, State::Dormant);
        self.latest = Some(Inputs {
            model: model.into(),
            gap: gap.into(),
            due: if first { now } else { now + DEBOUNCE_MS },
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

    pub fn export(&mut self, ext: ExportFormat) -> bool {
        if !self.can_export() {
            return false;
        }
        self.export = Some(ext);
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
                    "CAD timeout (15 s)".into(),
                );
            }
            return None;
        }
        let operation = match self.state {
            State::Dormant | State::Failed(..) | State::Rejected(_) => return None,
            State::Starting => Operation::Start,
            State::Running if self.current() => Operation::Export {
                ext: self.export.take()?,
            },
            State::Running => {
                let i = self.latest.as_ref().filter(|i| now >= i.due)?;
                Operation::Build {
                    model: i.model.clone(),
                    gap: i.gap.clone(),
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
            deadline: now + TIMEOUT_MS,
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
        let operation = self.active.take()?.command.operation;
        if operation != Operation::Start && ticket.revision != self.revision {
            return None;
        }
        match (operation, payload()) {
            (Operation::Start, Ok(Output::Ready)) => self.state = State::Running,
            (Operation::Build { .. }, Ok(Output::Preview { packet, manifest }))
                if packet.revision == ticket.revision && manifest.is_object() =>
            {
                if let Err(error) = packet.validate() {
                    self.fault(ticket.epoch, FailureKind::Serialization, error);
                    return None;
                }
                self.preview = Some(packet);
                self.manifest = manifest;
            }
            (Operation::Export { ext }, Ok(Output::Artifact { ext: actual, bytes }))
                if ext == actual && self.current() =>
            {
                let model = &self.latest.as_ref()?.model;
                return Some(Artifact {
                    ticket,
                    filename: format!("{model}-r{}.{}", ticket.revision, ext.extension()),
                    bytes,
                });
            }
            (Operation::Build { .. }, Ok(Output::ModelingError(message))) => {
                self.state = State::Rejected(message);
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
            Operation::Build { model, gap } => {
                self.job = Some((t.epoch, t.revision));
                let mut packet = Packet::fixed();
                packet.revision = t.revision;
                Ok(Output::Preview {
                    packet: Arc::new(packet),
                    manifest: serde_json::json!({"inputs":{"model": model, "gap_mm": gap.parse::<f64>().ok()}}),
                })
            }
            Operation::Export { ext } if self.job == Some((t.epoch, t.revision)) => {
                Ok(Output::Artifact {
                    ext,
                    bytes: ext.extension().as_bytes().into(),
                })
            }
            _ => Err("Missing mock job".into()),
        }
    }
}
