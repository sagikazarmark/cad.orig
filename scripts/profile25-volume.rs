//! Per-job volume reuse candidate in an isolated M2 archive.
use cad_kit::{BuildCache, Quality, REUSE};
use parameters::Design;
use serde_json::json;
use std::time::Instant;

fn pair(d: &Design, quality: Quality, rev: u32, caches: &mut [BuildCache; 2], warm: bool) {
    let order = if rev.is_multiple_of(2) {
        [0, 1]
    } else {
        [1, 0]
    };
    let mut times = [0.; 2];
    let mut previous = None;
    for side in order {
        REUSE.set(side == 1);
        let start = Instant::now();
        let mut job = generators::generate_cached(
            d,
            rev,
            quality,
            || start.elapsed().as_secs_f64() * 1000.,
            &mut caches[side],
        )
        .unwrap();
        times[side] = start.elapsed().as_secs_f64() * 1000.;
        let fields = job.manifest.as_object_mut().unwrap();
        fields.remove("timings_ms");
        if warm {
            assert_eq!(fields["cache"]["solid_builds"], 0);
            assert_eq!(fields["cache"]["mesh_hits"], job.assembly.parts.len());
        }
        // Check the post-mesh solid on both sides, outside the measured interval.
        for (i, part) in job.assembly.parts.iter().enumerate() {
            assert_eq!(
                fields["parts"][i]["volume_mm3"].as_f64().unwrap().to_bits(),
                part.solid.volume().to_bits()
            );
        }
        let output = (job.manifest, job.scene.encode());
        if let Some(other) = previous.take() {
            assert!(other == output, "output mismatch: {} {rev}", d.model);
        } else {
            previous = Some(output);
        }
    }
    println!(
        "{}",
        json!({
            "model":d.model, "quality":quality, "revision":rev, "warm":warm, "reuse_first":order[0]==1,
            "equal_output":true, "control":times[0], "reuse":times[1], "saving":times[0]-times[1]
        })
    );
}

fn main() {
    for spec in generators::catalog() {
        let mut d = spec.defaults;
        for (i, quality) in [
            Quality::Interactive,
            Quality::Manufacturing,
            Quality::Preview,
        ]
        .into_iter()
        .enumerate()
        {
            let mut caches = Default::default();
            pair(&d, quality, i as u32 + 1, &mut caches, false);
            if quality == Quality::Preview && matches!(spec.id, "nuc-rackmount" | "assembly") {
                for j in 1..=20 {
                    if spec.id == "assembly" {
                        d.parameters["instances"][0]["rotation"] = json!(17.);
                        d.parameters["instances"][0]["translation"][0] = json!(j as f64 / 10.);
                    }
                    pair(&d, quality, j + 3, &mut caches, true);
                }
            }
        }
    }
}
