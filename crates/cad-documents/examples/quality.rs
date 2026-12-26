//! Compare complete jobs and fine export from a retained solid. Emit JSONL.
use cad_kit::Quality;
use serde_json::json;
use std::time::Instant;

fn main() {
    let start = Instant::now();
    let clock = || start.elapsed().as_secs_f64() * 1000.;
    for spec in cad_documents::catalog() {
        let mut designs = vec![("default", spec.defaults)];
        if spec.id == "nuc-rackmount" {
            for (name, d) in &spec.presets {
                if d.parameters["layout"] == "tray" && d.parameters["device"] == "nuc8"
                    || d.parameters["spacers"] == true
                {
                    designs.push((name, d.clone()));
                }
            }
        }
        for (case, d) in designs {
            for round in 0..3 {
                for i in 0..3 {
                    let quality = [
                        Quality::Interactive,
                        Quality::Preview,
                        Quality::Manufacturing,
                    ][(round + i) % 3];
                    let t = clock();
                    let job = cad_documents::generate(&d, 1, quality, clock).unwrap();
                    let built = clock();
                    let scene = job.scene.encode();
                    let encoded = clock();
                    let stl = job.export("stl", None).unwrap();
                    let end = clock();
                    let n = u32::from_le_bytes(stl[80..84].try_into().unwrap());
                    assert_eq!(stl.len(), 84 + 50 * n as usize);
                    println!(
                        "{}",
                        json!({"model":spec.id,"case":case,"round":round,"requested":quality,
                        "effective":job.manifest["tessellation"]["quality"],"phases":job.manifest["timings_ms"],
                        "job_ms":built-t,"encode_ms":encoded-built,"stl_ms":end-encoded,
                        "scene_bytes":scene.len(),"triangles":job.manifest["triangles"],"stl_triangles":n})
                    );
                }
            }
        }
    }
}
