//! Native adapter. Only preview scenes, manifest data and export bytes cross
//! the thread boundary; all kernel objects are created and dropped on it.
use super::*;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

#[derive(Default)]
pub struct Native {
    job: Option<(Ticket, cad_kit::Job)>,
    cache: cad_kit::BuildCache,
}

impl Backend for Native {
    fn execute(&mut self, command: Command) -> Result<Output<Vec<u8>>, String> {
        let t = command.ticket;
        match command.operation {
            Operation::Start => {
                self.job = None;
                self.cache = Default::default();
                model::coupon().map_err(|e| e.to_string())?;
                Ok(Output::Ready)
            }
            Operation::Build { design } => {
                self.job = None;
                let start = Instant::now();
                let job = match cad_documents::generate_cached(
                    &design,
                    t.revision,
                    cad_kit::Quality::Preview,
                    || start.elapsed().as_secs_f64() * 1000.,
                    &mut self.cache,
                ) {
                    Ok(job) => job,
                    Err(errors) => return Ok(Output::ModelingError(errors)),
                };
                let output = Output::Preview {
                    // Retain the job for exports; bodies share immutable mesh data.
                    scene: Scene::new(job.scene.bodies().to_vec())?,
                    manifest: job.manifest.clone(),
                };
                self.job = Some((t, job));
                Ok(output)
            }
            Operation::Export { ext, part } => {
                let (_, job) = self
                    .job
                    .as_ref()
                    .filter(|(id, _)| (id.epoch, id.revision) == (t.epoch, t.revision))
                    .ok_or("Missing native job")?;
                let bytes =
                    cad_documents::manufacturing::transfer(job, ext.extension(), part.as_deref())
                        .map_err(|e| e.to_string())?;
                Ok(Output::Artifact { ext, part, bytes })
            }
        }
    }
}

pub type Reply = (Ticket, Result<Output<Vec<u8>>, String>);

/// One thread per session. Send only commands granted by `Scheduler::poll`.
/// Dropping the sender stops the loop once any synchronous call returns.
pub fn worker<B: Backend + Default + 'static>()
-> std::io::Result<(Sender<Command>, Receiver<Reply>)> {
    let (send, commands) = mpsc::channel::<Command>();
    let (replies, receive) = mpsc::channel();
    std::thread::Builder::new()
        .name("cad".into())
        .spawn(move || {
            let mut engine = B::default();
            for command in commands {
                if replies
                    .send((command.ticket, engine.execute(command)))
                    .is_err()
                {
                    break;
                }
            }
        })?;
    Ok((send, receive))
}
