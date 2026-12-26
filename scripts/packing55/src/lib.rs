// The historical four-way comparison exercises only the original Area score.
#[cfg_attr(not(feature = "portfolio"), allow(dead_code))]
#[path = "../../../crates/cad-prepare/src/packing.rs"]
mod packing;
#[cfg(feature = "portfolio")]
pub mod portfolio;
#[cfg(feature = "portfolio")]
#[allow(dead_code, unexpected_cfgs)]
// Formatted in its own crate, with its own submodule search paths.
#[rustfmt::skip]
#[path = "../../../crates/cad-prepare/src/prepare.rs"]
mod prepare;
use packing::{Rect, fit};
use std::cmp::Reverse;

#[derive(Clone, Copy, Debug)]
pub enum Method {
    Shelf,
    Edge,
    #[cfg(feature = "max")]
    Max,
    #[cfg(feature = "atlas")]
    Atlas,
}
#[derive(Clone)]
pub struct Case {
    pub name: &'static str,
    w: i64,
    h: i64,
    gap: i64,
    items: Vec<(usize, i64, i64, i64)>,
    obstacle: Option<Rect>,
    locked: bool,
}
// Hundredths of a millimetre to stay within wasm32 atlas area scores.
pub fn cases() -> Vec<Case> {
    let mut seed = 55u32;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        300 + (seed % 8000) as i64
    };
    let mix: Vec<_> = (0..32).map(|_| (rand(), rand())).collect();
    let mut cases = Vec::new();
    for (name, dims) in [
        (
            "ps1",
            vec![
                (12600, 8400),
                (8350, 4150),
                (4150, 8350),
                (4150, 4150),
                (4150, 4150),
            ],
        ),
        (
            "coupon",
            vec![(2000, 6000), (2000, 3200), (6000, 1000), (1000, 370)],
        ),
        ("squares", vec![(4150, 4150); 32]),
        ("mix", mix.clone()),
        ("rails", vec![(22000, 200); 32]),
        ("key", vec![(1800, 1200); 3]),
        ("duplicates", vec![(500, 500); 2]),
        ("rotate", vec![(8000, 4000)]),
        ("locked", vec![(8000, 4000)]),
        ("pin", mix.clone()),
        ("keepout", mix.clone()),
        ("exact", vec![(24600, 24600)]),
        ("over", vec![(24601, 24600)]),
        ("rail420", vec![(42000, 200)]),
        ("height", vec![(300, 300)]),
        ("two", vec![(13000, 13000); 2]),
        ("alternating", [(24000, 300), (300, 24000)].repeat(16)),
    ] {
        let narrow = matches!(name, "rotate" | "locked");
        cases.push(Case {
            name,
            w: if narrow { 4000 } else { 24600 },
            h: if narrow { 8000 } else { 24600 },
            gap: 500,
            items: dims
                .into_iter()
                .enumerate()
                .map(|(i, (w, h))| {
                    (
                        if name == "duplicates" { 0 } else { i },
                        w,
                        h,
                        if name == "height" { 25601 } else { 800 },
                    )
                })
                .collect(),
            obstacle: matches!(name, "pin" | "keepout").then_some(Rect {
                x: 5000,
                y: 5000,
                w: 8000,
                h: 8000,
            }),
            locked: name == "locked",
        });
    }
    cases
}
type ResultSet = Vec<(usize, usize, Rect)>;
pub fn run(c: &Case, m: Method, reverse: bool) -> Option<ResultSet> {
    let mut items = c.items.clone();
    if reverse {
        items.reverse();
    }
    items.sort_by_key(|i| i.0);
    if items.windows(2).any(|p| p[0].0 == p[1].0) {
        return None;
    }
    items.retain(|i| i.3 <= 25600);
    items.sort_by_key(|&(_, w, h, _)| Reverse((w * h, w.max(h))));
    let g = c.gap;
    let bed = Rect {
        x: 0,
        y: 0,
        w: c.w + g,
        h: c.h + g,
    };
    let mut out = vec![];
    for plate in 1..=33 {
        if items.is_empty() {
            break;
        }
        let mut used: Vec<_> = c
            .obstacle
            .filter(|_| c.name == "keepout" || plate == 1)
            .into_iter()
            .collect();
        let before = out.len();
        let (mut x, mut y, mut top) = (0, 0, 0);
        #[cfg(feature = "max")]
        let mut bin = binpack2d::bin_new(binpack2d::BinType::MaxRects, bed.w as i32, bed.h as i32);
        // Pin/keepout: no insertion API. Explicit adapter fallback for both libraries.
        let mode = if !used.is_empty() { Method::Edge } else { m };
        #[cfg(feature = "atlas")]
        if matches!(mode, Method::Atlas) {
            use crunch::{Item, Rotation, pack};
            let batch = items.iter().map(|&(i, w, h, _)| {
                Item::new(
                    i,
                    (w + g) as usize,
                    (h + g) as usize,
                    if c.locked {
                        Rotation::None
                    } else {
                        Rotation::Allowed
                    },
                )
            });
            for a in pack(crunch::Rect::of_size(bed.w as usize, bed.h as usize), batch)
                .unwrap_or_else(|v| v)
            {
                let r = a.rect;
                out.push((
                    a.data,
                    plate,
                    Rect {
                        x: r.x as i64,
                        y: r.y as i64,
                        w: r.w as i64 - g,
                        h: r.h as i64 - g,
                    },
                ));
            }
        }
        for &(i, w, h, _) in &items {
            let mut sizes = vec![(0, w + g, h + g)];
            if !c.locked && w != h {
                sizes.push((1, h + g, w + g))
            }
            let placed = match mode {
                Method::Edge => fit(bed, &used, &sizes).map(|a| a.1),
                Method::Shelf => {
                    let mut r = None;
                    for row in 0..2 {
                        if let Some(&(_, w, h)) = sizes
                            .iter()
                            .find(|&&(_, w, h)| x + w <= bed.w && y + h <= bed.h)
                        {
                            r = Some(Rect { x, y, w, h });
                            x += w;
                            top = top.max(y + h);
                            break;
                        }
                        if row == 0 {
                            x = 0;
                            y = top;
                        }
                    }
                    r
                }
                #[cfg(feature = "max")]
                Method::Max => sizes.iter().find_map(|&(_, w, h)| {
                    bin.insert(&binpack2d::Dimension::with_id(
                        i as isize + 1,
                        w as i32,
                        h as i32,
                        0,
                    ))
                    .map(|r| Rect {
                        x: r.x() as i64,
                        y: r.y() as i64,
                        w,
                        h,
                    })
                }),
                #[cfg(feature = "atlas")]
                Method::Atlas => None,
            };
            if let Some(r) = placed {
                used.push(r);
                used.sort_by_key(|r| r.y);
                out.push((
                    i,
                    plate,
                    Rect {
                        w: r.w - g,
                        h: r.h - g,
                        ..r
                    },
                ));
            }
        }
        items.retain(|i| !out.iter().any(|a| a.0 == i.0));
        if before == out.len() && !(c.name == "pin" && plate == 1) {
            break;
        }
    }
    // Independent check in uninflated coordinates.
    for (n, &(id, p, r)) in out.iter().enumerate() {
        let (_, w, h, z) = c.items[id];
        assert!(z <= 25600 && ((w, h) == (r.w, r.h) || !c.locked && (w, h) == (r.h, r.w)));
        assert!(r.x >= 0 && r.y >= 0 && r.x + r.w <= c.w && r.y + r.h <= c.h);
        if c.name == "keepout" || (c.name == "pin" && p == 1) {
            assert!(r.x >= 13000 || r.y >= 13000 || r.x + r.w + g <= 5000 || r.y + r.h + g <= 5000);
        }
        for &(j, q, s) in &out[..n] {
            assert!(
                id != j
                    && (p != q
                        || r.x + r.w + g <= s.x
                        || s.x + s.w + g <= r.x
                        || r.y + r.h + g <= s.y
                        || s.y + s.h + g <= r.y)
            );
        }
    }
    Some(out)
}
pub fn describe(c: &Case, result: &Option<ResultSet>) -> String {
    let Some(out) = result else {
        return "duplicate_rejected\t-\t-\t-".into();
    };
    let n = out.iter().map(|a| a.1).max().unwrap_or(0);
    let missing = c
        .items
        .iter()
        .filter(|i| !out.iter().any(|a| a.0 == i.0))
        .map(|i| i.0)
        .collect::<Vec<_>>();
    let area = out.iter().map(|a| a.2.w * a.2.h).sum::<i64>() as f64 / 10000.;
    let bounds = (1..=n)
        .map(|p| {
            let rs = out.iter().filter(|a| a.1 == p).map(|a| a.2);
            format!(
                "{}x{}",
                rs.clone().map(|r| r.right()).max().unwrap_or(0) as f64 / 100.,
                rs.map(|r| r.top()).max().unwrap_or(0) as f64 / 100.
            )
        })
        .collect::<Vec<_>>()
        .join("+");
    let bounds = if bounds.is_empty() { "-" } else { &bounds };
    format!("{n}\t{missing:?}\t{area}\t{bounds}")
}
pub fn methods() -> Vec<Method> {
    vec![
        Method::Shelf,
        Method::Edge,
        #[cfg(feature = "max")]
        Method::Max,
        #[cfg(feature = "atlas")]
        Method::Atlas,
    ]
}
// Separate instrumented replay so the size comparison excludes tracing.
#[cfg(all(feature = "trace", target_arch = "wasm32"))]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn emit(case: i32, id: i32, plate: i32, x: i32, y: i32, w: i32, h: i32);
}

#[cfg(feature = "trace")]
fn record(case: u32, result: &Option<ResultSet>) {
    let row = |id, plate, x, y, w, h| {
        #[cfg(target_arch = "wasm32")]
        unsafe {
            emit(case as i32, id, plate, x, y, w, h);
        }
        #[cfg(not(target_arch = "wasm32"))]
        println!("{case} {id} {plate} {x} {y} {w} {h}");
    };
    row(-1, if result.is_some() { 0 } else { -1 }, 0, 0, 0, 0);
    for &(id, plate, r) in result.iter().flatten() {
        row(
            id as i32,
            plate as i32,
            r.x as i32,
            r.y as i32,
            r.w as i32,
            r.h as i32,
        );
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn replay() -> u32 {
    let mut count = 0;
    for c in cases() {
        for m in methods() {
            let a = run(&c, m, false);
            assert_eq!(a, run(&c, m, true));
            #[cfg(feature = "trace")]
            record(count, &a);
            count += 1;
        }
    }
    count
}
