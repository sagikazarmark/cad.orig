//! Native phase timings. Browser actions are measured independently in prepare55.mjs.
use cad_kit::Quality;
use generators::prepare::{Plan, kernel::Material};
use std::{hint::black_box, time::Instant};

fn main() {
    let design =
        serde_json::from_str(include_str!("../../../examples/gridfinity-layout.json")).unwrap();
    let mut samples = vec![];
    for _ in 0..20 {
        let start = Instant::now();
        let job = generators::generate(&design, 1, Quality::Preview, || 0.).unwrap();
        let built = Instant::now();
        let material = Material::from_job(&job).unwrap();
        let stock = &material.stock;
        let mut plan = Plan::seed(stock, "example".into(), 1);
        let measured = Instant::now();
        plan.arrange(stock, None).unwrap();
        let packed = Instant::now();
        assert!(plan.errors(stock, None).is_empty());
        let validated = Instant::now();
        let bytes = material.export(&job, &plan, Some(1)).unwrap();
        black_box(bytes);
        let exported = Instant::now();
        let ms = |a: Instant, b: Instant| b.duration_since(a).as_secs_f64() * 1000.;
        samples.push(serde_json::json!({
            "kernel_preview":ms(start,built),"measure":ms(built,measured),
            "plan":ms(measured,packed),"validate":ms(packed,validated),
            "check_and_write":ms(validated,exported)
        }));
    }
    println!("{}", serde_json::to_string_pretty(&samples).unwrap());
}
