//! Native release example staged in the archived `generators` crate.
use cad_kit::{BuildCache, Job, Quality, probe, timed};
use parameters::Design;
use serde_json::{Value, json};
use std::time::Instant;

fn defaults(model: &str) -> Design {
    generators::catalog()
        .into_iter()
        .find(|s| s.id == model)
        .unwrap()
        .defaults
}

fn generate(cache: &mut BuildCache, design: &Design, revision: u32) -> Job {
    let start = Instant::now();
    generators::generate_cached(
        design,
        revision,
        Quality::Preview,
        || start.elapsed().as_secs_f64() * 1000.,
        cache,
    )
    .unwrap()
}

struct Output {
    manifest: Value,
    scene: Vec<u8>,
    stl: Option<Vec<u8>>,
    sample: Value,
}

fn measure(
    cache: &mut BuildCache,
    design: &Design,
    revision: u32,
    hits: usize,
    stl: bool,
) -> Output {
    let input = serde_json::to_string(design).unwrap();
    probe::reset();
    let start = Instant::now();
    let parsed = timed!("parse", serde_json::from_str(&input).unwrap());
    let job = timed!("generate", generate(cache, &parsed, revision));
    let manifest = timed!("encode_manifest", job.manifest.to_string());
    let scene = timed!("encode_scene", job.scene.encode());
    probe::record("request", start);
    let events = probe::events();
    let mut us = json!({});
    for (name, times) in &events {
        us[*name] = json!(times.iter().sum::<u64>() as f64 / 1000.);
    }
    let mut manifest: Value = serde_json::from_str(&manifest).unwrap();
    let fields = manifest.as_object_mut().unwrap();
    let counters = fields.remove("cache").unwrap();
    let phases = fields.remove("timings_ms").unwrap();
    let mut sum = 0.;
    for name in ["validation", "solid", "mesh", "packet"] {
        let ms = phases[name].as_f64().unwrap();
        sum += ms;
        us[name] = json!((ms * 1_000_000.).round() / 1000.);
    }
    assert!((sum - phases["total"].as_f64().unwrap()).abs() < 1e-6);
    let misses = job.assembly.parts.len() - hits;
    for key in ["solid_hits", "mesh_hits"] {
        assert_eq!(counters[key], hits);
    }
    for key in ["solid_misses", "mesh_misses", "solid_builds"] {
        assert_eq!(counters[key], misses);
    }
    let count = |key| events.get(key).map_or(0, Vec::len);
    assert_eq!(count("copy_out"), hits);
    assert_eq!(count("tessellate"), misses);
    assert_eq!(count("copy_in"), if cache.bypass { 0 } else { misses });
    if cache.bypass {
        for key in ["entries", "mesh_entries", "mesh_bytes"] {
            assert_eq!(counters[key], 0);
        }
    }
    if design.model == "nuc-rackmount" {
        for key in [
            "flange",
            "joint_boolean",
            "rail",
            "vents",
            "holder_boolean",
            "holder_clean",
        ] {
            assert_eq!(count(key), misses);
        }
    }
    let sample = json!({"us":us, "events_ns":events, "cache":counters});
    // Outside timed spans: compare independently tessellated manufacturing output too.
    let stl = stl.then(|| job.export("stl", None).unwrap());
    Output {
        manifest,
        scene,
        stl,
        sample,
    }
}

fn pair(
    cache: &mut BuildCache,
    d: &Design,
    path: &str,
    hits: usize,
    revision: u32,
    check_stl: bool,
) {
    let mut bypass = BuildCache::default();
    bypass.bypass = true;
    let cold_first = revision.is_multiple_of(2);
    let (a, b) = if cold_first {
        let b = measure(&mut bypass, d, revision, 0, check_stl);
        (measure(cache, d, revision, hits, check_stl), b)
    } else {
        let a = measure(cache, d, revision, hits, check_stl);
        (a, measure(&mut bypass, d, revision, 0, check_stl))
    };
    assert_eq!(a.manifest, b.manifest);
    assert!(a.scene == b.scene, "scene mismatch: {path} {revision}");
    assert!(a.stl == b.stl, "STL mismatch: {path} {revision}");
    let params = &d.parameters;
    println!(
        "{}",
        json!({
            "revision":revision, "path":path, "bypass_first":cold_first,
            "left":params["device"], "clearance":params["side_clearance"],
            "plate":params["instances"][0], "triangles":a.manifest["triangles"],
            "equal_scene_bytes":a.scene.len(), "equal_manifest_except_cache_and_time":true,
            "equal_stl_bytes":a.stl.map(|v| v.len()), "cached":a.sample, "bypass":b.sample,
        })
    );
}

fn pairs(n: u32) {
    let mut rack = defaults("nuc-rackmount");
    let mut cache = BuildCache::default();
    drop(generate(&mut cache, &rack, 1));
    let mut rev = 2;
    for (i, (a, b)) in [("nuc7", "nuc8"), ("nuc8", "nuc7")].into_iter().enumerate() {
        if i > 0 {
            rack.parameters["device"] = json!(a);
            drop(generate(&mut cache, &rack, rev));
            rev += 1;
        }
        for j in 0..n {
            rack.parameters["side_clearance"] =
                json!((105 + 4 * (j + i as u32 * n)) as f64 / 1000.);
            for (device, path, hits) in [(a, "shared", 0), (b, "one", 1), (a, "return", 2)] {
                rack.parameters["device"] = json!(device);
                pair(&mut cache, &rack, path, hits, rev, j == 0);
                rev += 1;
            }
        }
    }
    let mut mount = defaults("assembly");
    let mut cache = BuildCache::default();
    drop(generate(&mut cache, &mount, rev));
    for i in 1..=n {
        let base = &mut mount.parameters["instances"][0];
        base["translation"][0] = json!(i as f64 / 10.);
        base["rotation"] = json!(17.);
        base["name"] = json!("Rotated base");
        pair(&mut cache, &mount, "placement", 3, rev + i, i == 1);
    }
}

// glibc malloc.h, mallinfo2 (2.33+). Include separately mmapped allocations.
#[repr(C)]
struct MallInfo {
    arena: usize,
    ordblks: usize,
    smblks: usize,
    hblks: usize,
    hblkhd: usize,
    usmblks: usize,
    fsmblks: usize,
    uordblks: usize,
    fordblks: usize,
    keepcost: usize,
}

fn heap() -> usize {
    unsafe extern "C" {
        fn mallinfo2() -> MallInfo;
    }
    // SAFETY: Linux glibc ABI above, no parameters or borrowed memory.
    let info = unsafe { mallinfo2() };
    info.uordblks + info.hblkhd
}

fn snapshot(cache: &mut BuildCache, d: &Design, rev: u32, path: &str) -> Value {
    probe::reset();
    let before = heap();
    let job = generate(cache, d, rev);
    let active = heap();
    let wire = (job.manifest.to_string(), job.scene.encode());
    let encoded = heap();
    drop(wire);
    let stats = job.manifest["cache"].clone();
    drop(job);
    let retained = heap();
    println!(
        "{}",
        json!({"revision":rev, "path":path, "cache":stats,
                          "before":before, "active":active, "encoded":encoded, "retained":retained})
    );
    assert!(stats["entries"].as_u64().unwrap() <= 16);
    assert!(stats["mesh_bytes"].as_u64().unwrap() <= 16 * 1024 * 1024);
    stats
}

fn memory() {
    let mut rack = defaults("nuc-rackmount");
    let mut cache = BuildCache::default();
    let gauge = defaults("nuc-gauge");
    let washer = defaults("washer");
    let enclosure = defaults("enclosure");
    // Warm process statics and I/O before measuring a fresh cache.
    for design in [&rack, &gauge, &washer, &enclosure] {
        drop(generate(&mut BuildCache::default(), design, 0));
    }
    println!("{}", json!({"path":"start"}));
    let mut rev = 0;
    let mut run = |cache: &mut BuildCache, d: &Design, path| {
        rev += 1;
        snapshot(cache, d, rev, path)
    };
    for i in 0..20 {
        rack.parameters["side_clearance"] = json!((105 + 4 * i) as f64 / 1000.);
        let stats = run(&mut cache, &rack, "rack");
        assert_eq!(stats["solid_builds"], 2);
        assert_eq!(stats["evictions"], if i >= 8 { 2 } else { 0 });
    }
    // Invalid generation cannot publish or reorder pending entries.
    let mut invalid = rack.clone();
    invalid.parameters["side_clearance"] = json!(-1.);
    assert!(
        generators::generate_cached(&invalid, 1000, Quality::Preview, || 0., &mut cache).is_err()
    );
    assert_eq!(run(&mut cache, &rack, "after_invalid")["solid_hits"], 2);
    rack.parameters["side_clearance"] = json!(0.105);
    assert_eq!(run(&mut cache, &rack, "evicted_return")["solid_builds"], 2);
    assert_eq!(run(&mut cache, &rack, "warm")["mesh_hits"], 2);
    for i in 0..20 {
        for (design, field, values) in [
            (&gauge, "clearance", vec![0.15, 0.6]),
            (&washer, "thickness", vec![(25 + i) as f64 / 10.]),
            (
                &enclosure,
                "width",
                vec![(100 + i) as f64, (120 + i) as f64],
            ),
        ] {
            let mut d = design.clone();
            run(&mut cache, &d, "switch");
            for value in values {
                d.parameters[field] = json!(value);
                run(&mut cache, &d, "edit");
            }
        }
    }
    let stats = run(&mut cache, &rack, "after_mixed");
    assert_eq!(stats["mesh_hits"], 2);
    let full = heap();
    cache.drop_meshes();
    let parts = heap();
    drop(cache);
    let empty = heap();
    assert!(full > parts && parts > empty);
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let peak = status
        .lines()
        .find(|line| line.starts_with("VmHWM:"))
        .unwrap();
    println!(
        "{}",
        json!({"path":"release", "full":full, "parts":parts, "empty":empty,
                          "peak_rss_kib":peak.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap()})
    );
    assert_eq!(
        run(&mut BuildCache::default(), &rack, "fresh")["solid_builds"],
        2
    );
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "pairs" => pairs(args[2].parse().unwrap()),
        "memory" => memory(),
        _ => unreachable!(),
    }
}
