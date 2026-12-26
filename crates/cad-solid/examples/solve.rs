//! Measure one maximum-size sketch independently of parser, UI and kernel.
use cad_solid::{Constraint, Plane, Point, Rule, Sketch};
use std::{hint::black_box, time::Instant};

fn main() {
    let mut sketch = Sketch {
        plane: Plane::Xy,
        points: (0..16)
            .map(|i| Point {
                id: format!("p{i}"),
                u: i.into(),
                v: 0.,
            })
            .collect(),
        lines: vec![],
        circles: vec![],
        profiles: vec![],
        constraints: vec![Constraint {
            id: "pin".into(),
            rule: Rule::Fixed { point: "p0".into() },
        }],
    };
    for i in 1..=23 {
        sketch.constraints.push(Constraint {
            id: format!("join{i}"),
            rule: Rule::Coincident {
                start: format!("p{}", (i - 1) % 16),
                end: format!("p{}", i % 16),
            },
        });
    }
    let mut samples = Vec::new();
    for i in 0..1100 {
        let start = Instant::now();
        let result = black_box(&sketch).solve(&Default::default()).unwrap();
        let elapsed = start.elapsed().as_nanos();
        assert_eq!(
            (result.freedom, result.redundant.len(), result.residual_mm),
            (0, 8, 0.)
        );
        if i >= 100 {
            samples.push(elapsed);
        }
    }
    samples.sort_unstable();
    println!(
        "32 scalars, 48 equations, 1000 solves after 100 warm-ups: median {} ns, p95 {} ns",
        samples[499], samples[949]
    );
    assert!(samples[949] <= 2_000_000);
}
