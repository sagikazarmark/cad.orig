//! One frozen M9 drawing per call. The caller owns isolation and STEP readback.
use anyhow::{Context, Result, bail, ensure};
use cadrum::{DVec3 as V, Edge, Solid};
use std::f64::consts::PI;

const MM: f64 = 0.0001;
const MM3: f64 = 0.001;

fn rectangle(w: f64) -> [V; 4] {
    [V::ZERO, V::X * w, V::new(w, 50., 0.), V::Y * 50.]
}

fn extrude(points: &[V], open: bool) -> Result<Solid> {
    // Edge::polygon closes the wire itself. Omit DA only for the open control.
    let mut edges = Edge::polygon(points).context("kernel.polygon")?;
    ensure!(edges.len() == points.len(), "check.polygon: lost edge");
    if open {
        edges.pop();
    }
    Solid::extrude(&edges, V::Z * 6.).context("kernel.extrude")
}

fn cut(w: f64, x: f64) -> Result<Solid> {
    let blank = extrude(&rectangle(w), false)?;
    let circle = Edge::circle(4., V::Z)
        .context("kernel.circle")?
        .translate(V::new(x, 15., -1.));
    let tool = Solid::extrude([&circle], V::Z * 8.).context("kernel.tool")?;
    let body = (&blank - &tool).build().context("kernel.cut")?;
    let removed = blank.volume() - body.volume();
    ensure!(removed.is_finite(), "check.cut: nonfinite removal");
    ensure!(removed > MM3, "check.no-op: cut removed {removed} mm³");
    Ok(body)
}

// Fixture-only selector: these corners have straight vertical edges. Never
// select by enumeration order or carry an edge handle across a rebuild.
fn verticals(body: &Solid, corner: V) -> Vec<(&Edge, f64, f64)> {
    body.iter_edge()
        .filter_map(|edge| {
            let a = edge.start_point();
            let b = edge.end_point();
            let on_corner = |p: V| p.is_finite() && p.with_z(0.).abs_diff_eq(corner, MM);
            (on_corner(a) && on_corner(b) && (a.z - b.z).abs() > MM).then_some((
                edge,
                a.z.min(b.z),
                a.z.max(b.z),
            ))
        })
        .collect()
}

fn whole_edge(body: &Solid, corner: V) -> Result<&Edge> {
    let matches = verticals(body, corner);
    if let &[(edge, lo, hi)] = matches.as_slice()
        && lo.abs() <= MM
        && (hi - 6.).abs() <= MM
    {
        return Ok(edge);
    }
    bail!(
        "selection: expected one full edge at {corner:?}, found {} candidates",
        matches.len()
    )
}

fn fillet(w: f64, radius: f64) -> Result<Solid> {
    let body = cut(w, w - 12.)?;
    let a = whole_edge(&body, V::ZERO)?;
    body.fillet_edges(radius, [a]).context("kernel.fillet")
}

fn chamfer(w: f64, setback: f64) -> Result<Solid> {
    let body = fillet(w, 3.)?;
    let c = whole_edge(&body, V::new(w, 50., 0.))?;
    body.chamfer_edges(setback, [c]).context("kernel.chamfer")
}

fn split() -> Result<Solid> {
    let blank = extrude(&rectangle(80.), false)?;
    let notch = Solid::cube(V::new(-1., -1., 2.), V::new(2., 2., 4.));
    let body = (&blank - &notch).build().context("kernel.notch")?;
    let mut fragments = verticals(&body, V::ZERO);
    fragments.sort_by(|a, b| a.1.total_cmp(&b.1));
    ensure!(fragments.len() == 2, "check.split: expected two fragments");
    for ((_, lo, hi), z) in fragments.into_iter().zip([0., 4.]) {
        ensure!(
            (lo - z).abs() <= MM && (hi - z - 2.).abs() <= MM,
            "check.split: unexpected A fragment {lo}..{hi}"
        );
    }
    ensure!(
        whole_edge(&body, V::ZERO).is_err(),
        "check.split: selector silently retargeted A"
    );
    Ok(body)
}

fn bushing(inner: f64, upper: f64, degrees: f64) -> Result<Solid> {
    let points = [
        (inner, 0.),
        (10., 0.),
        (10., 5.),
        (upper, 5.),
        (upper, 20.),
        (inner, 20.),
    ]
    .map(|(r, z)| V::new(r, 0., z));
    let edges = Edge::polygon(&points).context("kernel.bushing-profile")?;
    Solid::revolve(&edges, V::ZERO, V::Z, degrees.to_radians()).context("kernel.revolve")
}

fn plate(w: f64, stage: &str) -> Result<(Solid, f64)> {
    let drilled = 6. * (50. * w - 16. * PI);
    let rounded = drilled - 6. * 9. * (1. - PI / 4.);
    let (body, expected) = match stage {
        "extrude" => return Ok((extrude(&rectangle(w), false)?, 6. * 50. * w)),
        "cut" => (cut(w, w - 12.)?, drilled),
        "fillet" => (fillet(w, 3.)?, rounded),
        "chamfer" => (chamfer(w, 2.)?, rounded - 12.),
        _ => bail!("unknown plate stage: {stage}"),
    };
    let material = |x| body.contains(V::new(x, 15., 3.));
    ensure!(
        !material(w - 12.) && material(w - 7.) && material(12.) && (w == 80. || material(68.)),
        "check.bore: material mismatch"
    );
    Ok((body, expected))
}

// Exercise the actual kernel even for invalid inputs. If it returns a solid,
// distinguish that from an operation error and refuse to publish the result.
fn control(case: &str) -> Result<(Solid, f64)> {
    let [a, b, c, d] = rectangle(80.);
    let body = match case {
        "open-profile" => extrude(&[a, b, c, d], true)?,
        "self-intersection" => extrude(&[a, c, b, d], false)?,
        "disjoint-cut" => cut(80., 92.)?,
        "tangent-cut" => cut(80., 84.)?,
        "full-removal" | "split-body" => {
            let blank = extrude(&rectangle(80.), false)?;
            let (left, right) = if case == "full-removal" {
                (-1., 81.)
            } else {
                (39., 41.)
            };
            let tool = Solid::cube(V::new(left, -1., -1.), V::new(right, 51., 7.));
            match (&blank - &tool).build() {
                Err(cadrum::Error::NotOne(count)) => bail!("kernel.count: {count}"),
                other => other.context("kernel.cut")?,
            }
        }
        "excessive-fillet" => fillet(80., 100.)?,
        "excessive-chamfer" => chamfer(80., 100.)?,
        "zero-sweep" => bushing(4., 7., 0.)?,
        "axis-crossing" => bushing(-4., 7., 360.)?,
        _ => bail!("unknown case: {case}"),
    };
    bail!(
        "control.accepted: kernel returned a solid for {case}, volume={} mm³",
        body.volume()
    )
}

pub fn run(case: &str) -> Result<Vec<u8>> {
    let (body, expected) = match case.rsplit_once('-') {
        Some((stage, "80")) => plate(80., stage)?,
        Some((stage, "100")) => plate(100., stage)?,
        Some((sweep @ ("revolve-360" | "revolve-90"), radius @ ("7" | "8"))) => {
            let r = if radius == "7" { 7. } else { 8. };
            let degrees = if sweep == "revolve-360" { 360. } else { 90. };
            let volume = PI * (5. * (100. - 16.) + 15. * (r * r - 16.));
            (bushing(4., r, degrees)?, volume * degrees / 360.)
        }
        _ if case == "split" => (split()?, 23992.),
        _ => control(case)?,
    };
    let volume = body.volume();
    ensure!(
        (volume - expected).abs() <= MM3,
        "check.volume: got {volume}, expected {expected} mm³"
    );
    // BRepBndLib::Add is conservative. Read tight bounds and check solid
    // validity independently on the exported STEP.
    ensure!(
        body.bounding_box().iter().all(|p| p.is_finite()),
        "check.bounds: nonfinite result"
    );
    let mut step = Vec::new();
    Solid::write_step([&body], &mut step, Default::default()).context("kernel.step")?;
    ensure!(!step.is_empty(), "check.step: empty output");
    Ok(step)
}
