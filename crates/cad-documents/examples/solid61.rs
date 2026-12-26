//! Same release Job and preview phases as the production worker.
#[cfg(feature = "kernel")]
fn main() {
    use serde_json::json;
    use std::{fs, path::PathBuf, time::Instant};
    let start = Instant::now();
    let root = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let now = || start.elapsed().as_secs_f64() * 1000.;
    let sample = |name: &str| {
        let file = if name == "disjoint" {
            root.join("disjoint.invalid")
        } else {
            root.join(format!("designs/{name}.json"))
        };
        let input = fs::read(file).unwrap();
        let begin = now();
        cad_input::preflight(&input, cad_input::DESIGN_BYTES).unwrap();
        let design = serde_json::from_slice(&input).unwrap();
        let result = cad_documents::generate(&design, 1, cad_kit::Quality::Preview, now);
        let mut row = match result {
            Ok(job) => {
                let t = now();
                let bytes = job.scene.encode();
                let encoding = now() - t;
                let mut row = job.manifest["timings_ms"].clone();
                row["volume"] = job.manifest["parts"][0]["volume_mm3"].clone();
                row["scene"] = json!(bytes.len());
                row["encoding"] = json!(encoding);
                std::hint::black_box(job.manifest.to_string());
                row
            }
            Err(e) => {
                assert_eq!(name, "disjoint");
                assert_eq!(e[0].code, "build.empty");
                json!({"error":e[0].code})
            }
        };
        row["elapsed"] = json!(now() - begin);
        row["name"] = json!(name);
        row["input"] = json!(input.len());
        row["rss_kib"] = json!(
            fs::read_to_string("/proc/self/status")
                .unwrap()
                .lines()
                .find_map(|l| l.strip_prefix("VmRSS:"))
                .unwrap()
                .split_whitespace()
                .next()
                .unwrap()
                .parse::<usize>()
                .unwrap()
        );
        row
    };
    let first = sample("plate");
    let cold = now();
    // Stream results: retaining JSON samples in a Vec biases RSS upwards.
    print!("{{\"first\":{first},\"cold\":{cold},\"samples\":[");
    let mut separator = "";
    for _ in 0..40 {
        for name in [
            "plate",
            "wide",
            "diameter",
            "suppressed",
            "restored",
            "wider",
            "walls",
            "larger",
            "moved",
            "long",
            "disjoint",
            "common",
        ] {
            print!("{separator}{}", sample(name));
            separator = ",";
        }
    }
    println!("]}}");
}
#[cfg(not(feature = "kernel"))]
fn main() {
    panic!("use scripts/verified.sh and --features kernel")
}
