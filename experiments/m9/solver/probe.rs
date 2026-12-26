//! Standalone experiment, built once per engine and target. See README.md.
#[cfg_attr(elimination, path = "elimination.rs")]
#[cfg_attr(not(elimination), path = "propagation.rs")]
mod engine;

const N: usize = 8;
const ZERO: usize = N;
const LIMIT: usize = 10;
const EPS_MM: f64 = 1e-7;

// x[b] - x[a] = delta. ZERO is a fixed datum outside the unknowns.
#[derive(Clone, Copy)]
struct Row(usize, usize, f64);

struct Basis {
    values: [f64; N + 1],
    rank: usize,
    cycles: [u32; LIMIT], // zero for independent rows, otherwise a rule ID mask
}

impl Basis {
    fn new(seed: [f64; N]) -> Self {
        let mut values = [0.0; N + 1];
        values[..N].copy_from_slice(&seed);
        Self {
            values,
            rank: 0,
            cycles: [0; LIMIT],
        }
    }
}

// status, DOF, redundant IDs, conflict IDs, max residual, eight scalar slots.
type Report = [f64; 5 + N];

fn evaluate(case: u32, width: f64) -> Report {
    let mut out = [0.0; 5 + N];
    out[..5].copy_from_slice(&[3.0, -1.0, 0.0, 0.0, -1.0]);
    if case > 7 || !(0.1..=1000.0).contains(&width) {
        return out;
    }
    // A.x, A.y, B.x, B.y, C.x, C.y, D.x, D.y. The input is deliberately
    // displaced; both dimensions select the positive directed branch.
    let rows = [
        Row(ZERO, 0, 0.0), // fix A.x
        Row(ZERO, 1, 0.0), // fix A.y
        Row(1, 3, 0.0),    // horizontal AB
        Row(5, 7, 0.0),    // horizontal CD
        Row(2, 4, 0.0),    // vertical BC
        Row(6, 0, 0.0),    // vertical DA
        Row(0, 2, width),
        Row(3, 5, 50.0),
        if case == 4 {
            Row(6, 4, width + 1.0) // inconsistent DC, via both verticals
        } else {
            Row(0, 2, width)
        },
        Row(0, 2, width + 1.0),
    ];
    let count = match case {
        1 => 0, // separate free circle
        2 | 4 => 9,
        3 => 10,
        5 => 7, // remove height
        _ => 8,
    };
    let circle = matches!(case, 1 | 6 | 7);
    let bore = [
        Row(ZERO, 0, width - 12.0),
        Row(ZERO, 1, 15.0),
        Row(ZERO, 2, 8.0 / 2.0),
        Row(ZERO, 2, 4.0),
    ];
    let rows = match case {
        6 => &bore[..3],
        7 => &bore[..],
        _ => &rows[..count],
    };
    let (n, seed) = if circle {
        (3, [68.0, 15.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0])
    } else {
        (N, [1.0, 2.0, 79.0, 3.0, 81.0, 48.0, 2.0, 47.0])
    };
    let basis = engine::solve(rows, seed);
    let v = basis.values;
    out[0] = 4.0;
    if !v.iter().all(|x| x.is_finite())
        || (!circle && (v[2] <= v[0] || v[5] <= v[3]))
        || (circle && v[2] <= 0.0)
    {
        return out;
    }
    let mut redundant = 0_u32;
    let mut conflict = 0_u32;
    let mut worst = 0.0_f64;
    for (i, &Row(a, b, delta)) in rows.iter().enumerate() {
        let residual = (v[b] - v[a] - delta).abs();
        if !residual.is_finite() || (residual > EPS_MM && basis.cycles[i] == 0) {
            return out;
        }
        worst = worst.max(residual);
        if residual > EPS_MM {
            conflict |= basis.cycles[i];
        } else if basis.cycles[i] != 0 {
            redundant |= 1 << i;
        }
    }
    out[2] = redundant as f64;
    out[3] = conflict as f64;
    out[4] = worst;
    if conflict != 0 {
        out[0] = 2.0;
        return out; // never publish the independent subset as a solved sketch
    }
    out[0] = if redundant != 0 { 1.0 } else { 0.0 };
    out[1] = (n - basis.rank) as f64;
    for i in 0..n {
        out[5 + i] = if v[i] == 0.0 { 0.0 } else { v[i] };
    }
    out
}

#[no_mangle]
pub extern "C" fn probe(case: u32, width: f64, field: u32) -> f64 {
    evaluate(case, width)
        .get(field as usize)
        .copied()
        .unwrap_or(-1.0)
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use std::{hint::black_box, time::Instant};

    // The Node reader passes the same inputs to the native and Wasm probes.
    let mut args = std::env::args().skip(1);
    while let Some(case) = args.next() {
        let case = case.parse().unwrap();
        let width = args.next().unwrap().parse().unwrap();
        let report: Report = std::array::from_fn(|i| probe(case, width, i as u32));
        for _ in 0..32 {
            assert_eq!(evaluate(black_box(case), black_box(width)), report);
        }
        println!("{report:?}");
    }
    let mut samples = [0.0; 101];
    for batch in 0..111 {
        let start = Instant::now();
        for i in 0..1000 {
            let width = if i % 2 == 0 { 80.0 } else { 100.0 };
            black_box(probe(black_box(0), black_box(width), black_box(9)));
        }
        if batch >= 10 {
            samples[batch - 10] = start.elapsed().as_nanos() as f64 / 1000.0;
        }
    }
    println!("{samples:?}");
}
