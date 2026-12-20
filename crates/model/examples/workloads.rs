//! One process for the entire sweep. Input: `name quality strategy` per line.
use anyhow::{Result, ensure};
use serde_json::json;
use std::{fs, io, path::Path, time::Instant};

fn main() -> Result<()> {
    let dest = match std::env::args().nth(1).as_deref() {
        None => Path::new("out/workloads/native"),
        Some("--parts") => Path::new("out/workloads-parts/native"),
        _ => anyhow::bail!("usage: workloads [--parts]"),
    };
    fs::create_dir_all(dest)?;
    let epoch = Instant::now();
    let mut rack = Vec::new();
    for (i, request) in io::stdin().lines().enumerate() {
        let line = request?;
        let fields = line.split_whitespace().collect::<Vec<_>>();
        ensure!(fields.len() == 3, "expected name, quality and strategy");
        let input: &[u8] = if fields[0] == "modify" { &rack } else { &[] };
        let result = model::workloads::run(fields[0], fields[1], fields[2], input, || {
            epoch.elapsed().as_secs_f64() * 1000.
        });
        let mut record = match result {
            Ok(output) => {
                if fields == ["rack", "normal", "batch"] {
                    rack.clone_from(&output.step);
                }
                for (ext, bytes) in [
                    ("step", output.step),
                    ("stl", output.stl),
                    ("glb", output.glb),
                ] {
                    fs::write(dest.join(format!("{i}.{ext}")), bytes)?;
                }
                output.report
            }
            Err(error) => json!({"error":format!("{error:#}")}),
        };
        if let Ok(status) = fs::read_to_string("/proc/self/status")
            && let Some(hwm) = status.lines().find(|line| line.starts_with("VmHWM:"))
        {
            record["peak_rss_kib"] = json!(
                hwm.split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse::<usize>().ok())
            );
        }
        println!("{record}");
    }
    Ok(())
}
