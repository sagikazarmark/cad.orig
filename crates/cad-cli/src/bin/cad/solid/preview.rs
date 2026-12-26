//! A fresh native process owns all kernel work for a staged profile edit.
use super::{Checked, Design, Document, Evaluation, Trace, error};
use cad_input::DESIGN_BYTES;
use cad_kit::{Job, Quality};
use parameters::Diagnostic;
use std::{
    io::{self, Read, Write},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(15);
const REPLY_BYTES: usize = 64 * 1024;
// No scene, geometry or source in the reply. A trace contains at most 32 feature IDs.
type Reply = Checked<Option<(Vec<String>, usize, f64)>>;

fn transport(e: impl std::fmt::Display) -> Vec<Diagnostic> {
    error(
        "build.worker",
        format!("Cannot verify candidate preview: {e}"),
    )
}

fn read_bounded(input: impl Read, limit: usize) -> Checked<Vec<u8>> {
    let mut bytes = Vec::new();
    input
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(transport)?;
    if bytes.len() > limit {
        return Err(transport("message too large"));
    }
    Ok(bytes)
}

fn build(evaluate: bool) -> Reply {
    let bytes = read_bounded(io::stdin().lock(), DESIGN_BYTES)?;
    cad_input::preflight(&bytes, DESIGN_BYTES).map_err(|d| vec![d])?;
    let design: Design = serde_json::from_slice(&bytes).map_err(transport)?;
    let start = Instant::now();
    // Include assembly checks, tessellation and scene construction in the gate.
    Job::generate::<Document>(&design, 1, Quality::Preview, || {
        start.elapsed().as_secs_f64() * 1000.
    })?;
    if !evaluate {
        return Ok(None);
    }
    // Job doesn't expose a feature trace. Run the normal evaluator here too,
    // only when the caller needs an uncached --evaluate row.
    let doc = parameters::decode::<Document>(&design.parameters).map_err(|d| vec![d])?;
    let (trace, result) = Evaluation::default().evaluate(&doc, false);
    let volume = result.map_err(|d| vec![d])?;
    Ok(Some((trace.evaluated, trace.kernel_calls, volume)))
}

pub(super) fn worker(evaluate: bool) -> Checked<()> {
    let reply = serde_json::to_vec(&build(evaluate)).map_err(transport)?;
    if reply.len() > REPLY_BYTES {
        return Err(transport("reply too large"));
    }
    let mut output = io::stdout().lock();
    output.write_all(&reply).map_err(transport)?;
    output.flush().map_err(transport)
}

// Keep this guard inside the thread scope: a timeout or setup failure must
// close the child's ends of both pipes *before* joining blocked I/O threads.
struct Worker(Child);

impl Drop for Worker {
    fn drop(&mut self) {
        // After a successful try_wait the process is already reaped.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn exchange(input: &[u8], evaluate: bool, start: Instant) -> Checked<Vec<u8>> {
    let mut cmd = Command::new(std::env::current_exe().map_err(transport)?);
    cmd.args(["solid", "check-candidate"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if evaluate {
        cmd.arg("--evaluate");
    }
    thread::scope(|scope| {
        let mut worker = Worker(cmd.spawn().map_err(transport)?);
        let mut stdin = worker.0.stdin.take().expect("piped stdin");
        let stdout = worker.0.stdout.take().expect("piped stdout");
        let writer = thread::Builder::new()
            .spawn_scoped(scope, move || stdin.write_all(input))
            .map_err(transport)?;
        let reader = thread::Builder::new()
            .spawn_scoped(scope, move || read_bounded(stdout, REPLY_BYTES))
            .map_err(transport)?;
        loop {
            let remaining = TIMEOUT.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                return Err(error(
                    "build.timeout",
                    "Candidate preview exceeded 15 seconds",
                ));
            }
            if let Some(status) = worker.0.try_wait().map_err(transport)? {
                if !status.success() {
                    return Err(transport(status));
                }
                break;
            }
            thread::sleep(remaining.min(Duration::from_millis(5)));
        }
        writer
            .join()
            .map_err(|_| transport("input thread failed"))?
            .map_err(transport)?;
        reader
            .join()
            .map_err(|_| transport("output thread failed"))?
    })
}

pub(super) fn check(doc: &Document, evaluate: bool) -> Checked<Option<(Trace, f64)>> {
    let start = Instant::now();
    let input = serde_json::to_vec(&Design::new(doc)).map_err(transport)?;
    if input.len() > DESIGN_BYTES {
        return Err(error("budget.bytes", "Candidate Design exceeds 1 MiB"));
    }
    let bytes = exchange(&input, evaluate, start)?;
    decode(&bytes, evaluate)
}

fn decode(bytes: &[u8], evaluate: bool) -> Checked<Option<(Trace, f64)>> {
    let reply: Reply = serde_json::from_slice(bytes).map_err(transport)?;
    match reply {
        Ok(None) if !evaluate => Ok(None),
        Ok(Some((evaluated, kernel_calls, volume))) if evaluate && volume > 0. => {
            let trace = Trace {
                evaluated,
                kernel_calls,
            };
            Ok(Some((trace, volume)))
        }
        Err(issues) if issues.iter().any(|d| !d.warning) => Err(issues),
        _ => Err(transport("invalid preview response")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipe_limits_allow_exactly_one_full_message() {
        for limit in [DESIGN_BYTES, REPLY_BYTES] {
            let bytes = vec![b' '; limit + 1];
            assert_eq!(read_bounded(&bytes[..limit], limit).unwrap().len(), limit);
            assert!(read_bounded(bytes.as_slice(), limit).is_err());
        }
    }

    #[test]
    fn replies_must_match_the_requested_work_and_preserve_build_errors() {
        let preview = br#"{"Ok":null}"#;
        let evaluated = br#"{"Ok":[["block"],1,1000.0]}"#;
        assert!(decode(preview, false).unwrap().is_none());
        assert!(decode(preview, true).is_err());
        assert!(decode(evaluated, false).is_err());
        let (trace, volume) = decode(evaluated, true).unwrap().unwrap();
        assert_eq!(trace.kernel_calls, 1);
        assert_eq!(volume, 1000.);
        let empty = decode(br#"{"Err":[]}"#, false).unwrap_err();
        assert_eq!(empty[0].code, "build.worker");
        assert!(decode(br#"{"Ok":null}junk"#, false).is_err());
        let issue = Diagnostic::error("/history/2/op", "build.empty", "Empty solid");
        let reply: Reply = Err(vec![issue.clone()]);
        let bytes = serde_json::to_vec(&reply).unwrap();
        assert_eq!(decode(&bytes, false).unwrap_err(), vec![issue]);
    }
}
