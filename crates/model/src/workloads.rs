//! Bounded experiments shared by the native runner and the standalone WASM harness.
use super::{Inputs, SETTINGS, coupon_solid, export_mesh, packet, read};
use anyhow::{Context, Result, bail, ensure};
use cadrum::{Boolean, DVec3 as V, Edge, Solid, Tessellation};
use serde_json::{Value, json};

mod parts;
pub use parts::{Bracket, Enclosure, enclosure, mounting_bracket};

pub struct Output {
    pub report: Value,
    pub step: Vec<u8>,
    pub stl: Vec<u8>,
    pub glb: Vec<u8>,
}

fn cut(mut stock: Solid, tools: &[Solid], sequential: bool) -> Result<Solid> {
    if sequential {
        for tool in tools {
            stock = (&stock - tool).build()?;
        }
    } else {
        stock = tools
            .iter()
            .fold(Boolean::from(&stock), |b, t| b - t)
            .build()?;
    }
    Ok(stock.clean()?)
}

fn drill(x: f64, y: f64, radius: f64, z: f64) -> Solid {
    Solid::cylinder(radius, V::Z * 10.).translate(V::new(x, y, z))
}

// Original L-section test piece: front plate, shelf, two triangular webs,
// horizontal fastener holes, floor holes and ventilation slots. Z up.
fn rack(sequential: bool) -> Result<Solid> {
    let panel = Solid::cube(V::ZERO, V::new(200., 4., 44.));
    let shelf = Solid::cube(V::new(30., 4., 0.), V::new(170., 124., 4.));
    let web = |x| -> Result<_> {
        let a = V::new(x, 4., 4.);
        let profile = Edge::polygon(&[a, a + 60. * V::Y, a + 30. * V::Z, a])?;
        Ok(Solid::extrude(&profile, 4. * V::X)?)
    };
    let blank = (&panel + &shelf + &web(30.)? + &web(166.)?).build()?;
    let mut tools = vec![Solid::cube(V::new(40., -1., 8.), V::new(160., 5., 45.))];
    for x in [10., 190.] {
        for z in [8., 36.] {
            tools.push(Solid::cylinder(3., V::Y * 6.).translate(V::new(x, -1., z)));
        }
    }
    for x in [50., 150.] {
        for y in [20., 108.] {
            tools.push(drill(x, y, 6., -1.));
        }
    }
    for i in 0..8 {
        let x = 62. + 10. * i as f64;
        tools.push(Solid::cube(V::new(x, 24., -1.), V::new(x + 6., 104., 5.)));
    }
    cut(blank, &tools, sequential)
}

fn vents(columns: u32, rows: u32, sequential: bool) -> Result<Solid> {
    let blank = Solid::cube(V::ZERO, V::new(120., 120., 3.));
    let mut tools = vec![];
    for i in 0..columns {
        for j in 0..rows {
            tools.push(drill(6. + i as f64 * 12., 6. + j as f64 * 12., 4., -1.));
        }
    }
    cut(blank, &tools, sequential)
}

// 42 mm pitch experiments only; no claim of compatibility with any product.
fn cells(bin: bool, sequential: bool) -> Result<Solid> {
    let height = if bin { 35. } else { 6. };
    let blank = Solid::cube(V::ZERO, V::new(126., 84., height));
    let mut tools = vec![];
    for x in [21., 63., 105.] {
        for y in [21., 63.] {
            if bin {
                tools.push(Solid::cube(
                    V::new(x - 20., y - 20., 2.),
                    V::new(x + 20., y + 20., 36.),
                ));
            } else {
                // Central through-window plus four blind magnet pockets.
                tools.push(Solid::cube(
                    V::new(x - 12., y - 12., -1.),
                    V::new(x + 12., y + 12., 7.),
                ));
                for dx in [-16., 16.] {
                    for dy in [-16., 16.] {
                        tools.push(drill(x + dx, y + dy, 3., 3.));
                    }
                }
            }
        }
    }
    cut(blank, &tools, sequential)
}

fn build(name: &str, sequential: bool, input: &[u8]) -> Result<Vec<Solid>> {
    let solid = match name {
        "nuc7" | "nuc8" => Inputs::parse(name, "0.30")?.build()?,
        "coupon" => coupon_solid()?,
        "enclosure-small" => enclosure(parts::SMALL)?,
        "enclosure-large" => enclosure(parts::LARGE)?,
        "bracket-m4" => mounting_bracket(parts::M4)?,
        "bracket-m6" => mounting_bracket(parts::M6)?,
        "bad-wall" => enclosure(Enclosure {
            wall: 5.,
            ..parts::SMALL
        })?,
        "bad-travel" => mounting_bracket(Bracket {
            travel: 25.,
            ..parts::M4
        })?,
        "bad-pitch" => mounting_bracket(Bracket {
            pitch: 95.,
            ..parts::M6
        })?,
        "rack" => rack(sequential)?,
        "vents12" => vents(4, 3, sequential)?,
        "vents48" => vents(8, 6, sequential)?,
        "vents100" => vents(10, 10, sequential)?,
        "bin" | "grid" => cells(name == "bin", sequential)?,
        "assembly" => {
            let part = coupon_solid()?;
            return Ok((0..12)
                .map(|i| {
                    part.shallow()
                        .translate(V::new((i % 4) as f64 * 35., (i / 4) as f64 * 25., 0.))
                })
                .collect());
        }
        "modify" => {
            ensure!(
                !input.is_empty() && input.len() <= 2_000_000,
                "expected rack STEP up to 2 MB"
            );
            let blank = read(input)?;
            let volume = blank.volume();
            let modified = cut(blank, &[drill(100., 114., 3., -1.)], sequential)?;
            ensure!(modified.volume() < volume, "drill missed stock");
            modified
        }
        "bad-gap" => Inputs::parse("nuc7", "NaN")?.build()?,
        "split" => {
            // Exercise a real kernel error: a through-slot produces two solids.
            let block = Solid::cube(V::ZERO, V::splat(10.));
            let tool = Solid::cube(V::new(4., -1., -1.), V::new(6., 11., 11.));
            (&block - &tool).build()?
        }
        _ => bail!("unknown workload: {name}"),
    };
    Ok(vec![solid])
}

/// Times exclude harness I/O. Each sample starts from fresh geometry, avoiding
/// OCCT's ability to reuse a previous fine triangulation for a coarse request.
pub fn run(
    name: &str,
    quality: &str,
    strategy: &str,
    input: &[u8],
    now: impl Fn() -> f64,
) -> Result<Output> {
    let start = now();
    let settings = match quality {
        "draft" => Tessellation {
            deflection_linear: 0.2,
            deflection_angular: 0.5,
            ..SETTINGS
        },
        "normal" => SETTINGS,
        "fine" => Tessellation {
            deflection_linear: 0.005,
            deflection_angular: 0.05,
            ..SETTINGS
        },
        _ => bail!("unknown tessellation: {quality}"),
    };
    ensure!(
        matches!(strategy, "batch" | "sequential"),
        "invalid strategy"
    );
    let solids = build(name, strategy == "sequential", input).context("solid")?;
    let built = now();
    let mesh = Solid::mesh(&solids, settings).context("tessellate")?;
    let meshed = now();
    let preview = packet(&mesh, 1).context("preview")?;
    let wire = preview.encode();
    let encoded = now();
    let mut step = vec![];
    Solid::write_step(&solids, &mut step, Default::default()).context("STEP")?;
    let stepped = now();
    let stl = export_mesh(&mesh, "stl")?;
    let printed = now();
    let glb = export_mesh(&mesh, "glb")?;
    let end = now();
    // Keep the actual readings so both targets' phase accounting is auditable.
    // A reduced-resolution worker clock may return the same value twice.
    let stamps = [start, built, meshed, encoded, stepped, printed, end];
    ensure!(
        stamps.iter().all(|t| t.is_finite()) && stamps.is_sorted() && (end - start).is_finite(),
        "invalid workload clock readings: {stamps:?}"
    );
    let report = json!({
        "name": name, "strategy": strategy, "quality":quality,
        "linear_mm": settings.deflection_linear, "angular_rad":settings.deflection_angular,
        "solids":solids.len(), "volume_mm3":solids.iter().map(Solid::volume).sum::<f64>(),
        "faces":solids.iter().map(|s|s.iter_face().count()).sum::<usize>(),
        "bounds_mm":preview.bounds, "triangles":preview.faces.len(),
        "vertices":preview.positions.len(),"segments":preview.edges.len(),
        "bytes":{"packet":wire.len(),"step":step.len(),"stl":stl.len(),"glb":glb.len()},
        "stamps_ms":stamps,
        "ms":{"solid":built-start,"mesh":meshed-built,"packet":encoded-meshed,
        "step":stepped-encoded,"stl":printed-stepped,"glb":end-printed,"total":end-start}
    });
    Ok(Output {
        report,
        step,
        stl,
        glb,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_clock() {
        let run_with = |times: [f64; 7]| {
            let clock = std::cell::Cell::new(0);
            run("coupon", "draft", "batch", &[], || {
                times[clock.replace(clock.get() + 1)]
            })
        };
        let times = [10., 14., 16., 16., 17., 17.5, 18.];
        let row = run_with(times).unwrap().report;
        assert_eq!(row["stamps_ms"], json!(times));
        assert_eq!(
            row["ms"],
            json!({"solid":4., "mesh":2., "packet":0., "step":1.,
                   "stl":0.5, "glb":0.5, "total":8.})
        );
        for bad in [15., f64::NAN, f64::INFINITY] {
            let mut broken = times;
            broken[3] = bad;
            assert!(run_with(broken).is_err());
        }
    }

    #[test]
    fn errors_then_recover() {
        for name in ["bad-gap", "split", "modify", "unknown"] {
            assert!(run(name, "normal", "batch", &[], || 0.).is_err(), "{name}");
        }
        assert!(run("bin", "huge", "batch", &[], || 0.).is_err());
        assert!(run("bin", "draft", "invalid", &[], || 0.).is_err());
        let result = run("bin", "draft", "batch", &[], || 0.).unwrap();
        let bin = read(&result.step).unwrap();
        assert!(bin.contains(V::new(21., 21., 1.)));
        assert!(!bin.contains(V::new(21., 21., 3.)));
        assert!(bin.contains(V::new(42., 21., 3.)));
    }

    #[test]
    fn batch_matches_sequential() {
        for sequential in [true, false] {
            let part = vents(4, 3, sequential).unwrap();
            let expected = 43200. - 576. * std::f64::consts::PI;
            assert!((part.volume() - expected).abs() < 0.001);
        }
    }
}
