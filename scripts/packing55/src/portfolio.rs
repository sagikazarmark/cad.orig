//! Compile the production planner itself for both targets; no kernel or browser.
use super::{Case, cases, packing::Score, prepare::*};

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn line(p: *const u8, n: usize);
    fn clock() -> f64;
}
fn emit(s: String) {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        line(s.as_ptr(), s.len())
    }
    #[cfg(not(target_arch = "wasm32"))]
    println!("{s}");
}
fn workload(c: &Case) -> (Stock, Plan) {
    let mut parts = vec![];
    let mut dims = c.items.clone();
    if c.name == "pin" {
        dims.push((dims.len(), 8000, 8000, 800))
    }
    for (id, w, h, z) in dims {
        let size = [w * 10, h * 10, z * 10];
        parts.push(Part {
            occurrence: format!("{id:02}"),
            definition: id.to_string(),
            geometry: "1".repeat(64),
            instance: id,
            size,
            low: [0.; 3],
            high: size.map(mm),
            basis: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            restricted: false,
        });
    }
    let s = Stock {
        source: "2".repeat(64),
        parts,
        coupon: false,
    };
    let mut p = Plan::seed(&s, "bench".into(), 1);
    p.profile = Profile::rectangular("Custom", [c.w * 10 + 10000, c.h * 10 + 10000, 256000]);
    p.profile.gap = c.gap * 10;
    if c.locked {
        p.copies[0].allowed = 1
    }
    if c.name == "pin" {
        let pin = p.copies.last_mut().unwrap();
        pin.plate = Some(1);
        pin.locked = true;
        pin.xy = [55000; 2];
    }
    if c.name == "keepout" {
        p.profile.keepouts.push([55000, 55000, 80000, 80000])
    }
    if c.name == "duplicates" {
        p.copies[1].id = 1
    }
    if c.name == "seed" {
        for item in p.copies.iter_mut().step_by(4) {
            item.allowed = 1;
        }
        p.profile.keepouts.push([35000, 25000, 36000, 41000]);
    }
    (s, p)
}

fn trial(s: &Stock, source: &Plan, portfolio: bool) -> Plan {
    let mut p = source.clone();
    if portfolio {
        p.arrange(s, None).unwrap()
    } else {
        p.check().unwrap();
        assert!(p.matches(s, &p.document, p.revision));
        p.pack(s, None, false, false, Score::Area)
    }
    p
}

// Independent of fit(), extent(), violations() and the portfolio rank.
// Check final, uninflated coordinates against the original input inventory.
fn verify(s: &Stock, input: &Plan, output: &Plan) {
    let profile = &input.profile;
    assert_eq!(&output.profile, profile);
    let gap = profile.gap;
    let mut placed = Vec::new();
    for ((part, original), item) in s.parts.iter().zip(&input.copies).zip(&output.copies) {
        let mut restored = item.clone();
        restored.plate = original.plate;
        restored.xy = original.xy;
        restored.turn = original.turn;
        assert_eq!(&restored, original);
        assert_ne!(original.allowed & (1 << item.turn), 0);
        if original.locked {
            assert_eq!(item, original);
        }
        let Some(plate) = item.plate else { continue };
        assert!(output.plates.contains(&plate));
        let [left, bottom] = item.xy;
        let [mut w, mut h, z] = part.size;
        if item.turn % 2 == 1 {
            std::mem::swap(&mut w, &mut h);
        }
        let (right, top) = (left + w, bottom + h);
        assert!(left >= profile.edge && bottom >= profile.edge);
        assert!(right + profile.edge <= profile.bed[0]);
        assert!(top + profile.edge <= profile.bed[1] && z <= profile.bed[2]);
        for &[x, y, a, b] in &profile.keepouts {
            assert!(left >= x + a || bottom >= y + b || right <= x || top <= y);
        }
        for &(other, x, y, r, t) in &placed {
            assert!(
                plate != other
                    || left >= r + gap
                    || bottom >= t + gap
                    || right + gap <= x
                    || top + gap <= y
            );
        }
        placed.push((plate, left, bottom, right, top));
    }
    assert_eq!(s.parts.len(), output.copies.len());
}

#[unsafe(no_mangle)]
pub extern "C" fn campaign() {
    let mut suite = cases();
    let mut seed = 20261222u32;
    for n in 0..8 {
        let mut c = suite[3].clone();
        c.name = "seed";
        c.gap = 100 + 100 * n;
        c.items = (0..48)
            .map(|id| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let a = 100 + (seed % 16500) as i64;
                let b = 100 + ((seed >> 16) % 2900) as i64;
                let (w, h) = if id % 2 == 0 { (a, b) } else { (b, a) };
                (id, w, h, 800)
            })
            .collect();
        suite.push(c);
    }
    for (i, c) in suite.iter().enumerate() {
        let (s, p) = workload(c);
        let mut reversed = p.clone();
        reversed.copies.reverse();
        if c.name == "duplicates" {
            assert!(reversed.arrange(&s, None).is_err() && p.check().is_err());
            emit(format!("{i}\tduplicates\trejected"));
            continue;
        }
        let mut previous = None;
        for portfolio in [false, true] {
            let mut reference = trial(&s, &reversed, portfolio);
            reference.copies.reverse();
            verify(&s, &p, &reference);
            let mut samples = [0.; 50];
            for sample in &mut samples {
                #[cfg(not(target_arch = "wasm32"))]
                let start = std::time::Instant::now();
                #[cfg(target_arch = "wasm32")]
                let start = unsafe { clock() };
                let output = trial(&s, &p, portfolio);
                #[cfg(not(target_arch = "wasm32"))]
                let elapsed = start.elapsed().as_secs_f64() * 1e6;
                #[cfg(target_arch = "wasm32")]
                let elapsed = unsafe { clock() } - start;
                *sample = elapsed;
                assert_eq!(output, reference);
            }
            samples.sort_by(f64::total_cmp);
            let mut boxes = vec![];
            let mut area = 0;
            let mut missing = vec![];
            for (a, b) in p.copies.iter().zip(&reference.copies) {
                if a.locked {
                    assert_eq!(a, b)
                }
                if b.plate.is_none() {
                    missing.push(b.id)
                }
            }
            for &plate in &reference.plates {
                let mut bounds = [i64::MAX, i64::MAX, 0, 0];
                for item in reference.copies.iter().filter(|v| v.plate == Some(plate)) {
                    let [x, y] = item.xy;
                    let [w, h] = s.part(item).unwrap().extent(item.turn);
                    bounds = [
                        bounds[0].min(x),
                        bounds[1].min(y),
                        bounds[2].max(x + w),
                        bounds[3].max(y + h),
                    ];
                }
                if bounds[2] > 0 {
                    assert!(reference.errors(&s, Some(plate)).is_empty());
                    let w = bounds[2] - bounds[0];
                    let h = bounds[3] - bounds[1];
                    boxes.push(format!("{}x{}", mm(w), mm(h)));
                    area += w * h;
                }
            }
            let prediction = reference.import_check(&s, None);
            assert_eq!(prediction.source_errors.is_empty(), missing.is_empty());
            if let Some((m, n, a)) = previous {
                assert!(missing.len() <= m && boxes.len() <= n);
                if boxes.len() == n && missing.len() == m {
                    assert!(area <= a)
                }
            }
            previous = Some((missing.len(), boxes.len(), area));
            let label = if portfolio { "portfolio" } else { "edge" };
            emit(format!(
                "{i}\t{}\t{label}\t{}\t{missing:?}\t{}\t{}\t{}\t{:.2}\t{:.2}",
                c.name,
                boxes.len(),
                boxes.join("+"),
                area as f64 / 1e6,
                prediction.hazardous(None),
                (samples[24] + samples[25]) / 2.,
                samples[47]
            ));
            for item in &reference.copies {
                emit(format!(
                    "pose\t{i}\t{label}\t{}\t{}\t{}\t{}\t{}",
                    item.id,
                    item.plate.unwrap_or(0),
                    item.turn,
                    item.xy[0],
                    item.xy[1]
                ));
            }
        }
    }
}
