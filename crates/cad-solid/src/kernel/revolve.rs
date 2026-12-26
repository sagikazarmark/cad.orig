//! Lower a checked, stepped annulus using single-solid primitives. Each
//! Boolean is built separately so its entire result must be one solid.
use super::{Solid, Trace, V};
use crate::revolve::Plan;
use cadrum::{Error, Surface, SurfaceKind};

const LENGTH: f64 = 0.0001;
const AREA: f64 = 0.001;
const VOLUME: f64 = 0.001;

fn near(a: V, b: V) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs().max_element() <= LENGTH
}

fn volume(body: &Solid, expected: f64) -> Result<(), Error> {
    let measured = body.volume();
    if measured > 0. && expected > 0. && (measured - expected).abs() <= VOLUME {
        Ok(())
    } else {
        Err(Error::Validation(format!(
            "expected revolve volume {expected} mm³, measured {measured}"
        )))
    }
}

// The centroid can lie outside the trim (e.g. in the bore). Use a separate
// interior point for checking the trimmed face and its outward normal.
struct Boundary {
    area: f64,
    center: V,
    point: V,
    normal: V,
    cylinder: Option<(f64, [f64; 2])>,
}

impl Boundary {
    fn matches(&self, surface: Surface, center: V, area: f64) -> bool {
        let support = match (surface.kind, self.cylinder) {
            (SurfaceKind::Plane, None) => true,
            (SurfaceKind::Cylinder { radius }, Some((r, ends))) => {
                (radius - r).abs() <= LENGTH
                    && ends.into_iter().all(|z| {
                        let offset = V::Z * z - surface.origin;
                        near(offset, surface.axis_z * offset.dot(surface.axis_z))
                    })
            }
            _ => false,
        };
        support && near(center, self.center) && (area - self.area).abs() <= AREA
    }
}

fn check(body: &Solid, bounds: [V; 2], mm3: f64, expected: &[Boundary]) -> Result<(), Error> {
    body.validate_single_shell()?;
    volume(body, mm3)?;
    let [lo, hi] = body.bounding_box();
    if !near(lo, bounds[0]) || !near(hi, bounds[1]) {
        return Err(Error::Validation(format!(
            "expected revolve bounds {bounds:?}, measured {lo:?} to {hi:?}"
        )));
    }
    let mut seen = vec![false; expected.len()];
    for face in body.iter_face() {
        let area = face.area();
        let center = face.center();
        let bad = || {
            Error::Validation(format!(
                "unexpected or ambiguous revolve face at {center:?}, area {area} mm²"
            ))
        };
        let surface = face.surface().ok_or_else(bad)?;
        if !area.is_finite() || area <= 0. {
            return Err(bad());
        }
        let mut matches = expected
            .iter()
            .enumerate()
            .filter(|(_, b)| b.matches(surface, center, area));
        let (i, b) = matches.next().ok_or_else(bad)?;
        if seen[i] || matches.next().is_some() {
            return Err(bad());
        }
        seen[i] = true;
        let (point, normal) = face.project(b.point);
        if !near(point, b.point) || !near(normal, b.normal) {
            return Err(Error::Validation(format!(
                "unexpected revolve trim or normal at {:?}: got {point:?}, {normal:?}",
                b.point
            )));
        }
    }
    if seen.contains(&false) {
        return Err(Error::Validation("missing revolve face".into()));
    }
    Ok(())
}

struct Sweep {
    radians: f64,
    mid: V,
    mean: V,
}

impl Sweep {
    fn new(angle: f64) -> Self {
        let half = angle.to_radians() / 2.;
        let mid = V::new(half.cos(), half.sin(), 0.);
        // Average unit radial vector over the signed arc.
        let mean = mid * (half.sin() / half);
        Self {
            radians: 2. * half.abs(),
            mid,
            mean,
        }
    }

    fn wall(&self, r: f64, a: f64, b: f64, sign: f64) -> Boundary {
        let mid = V::Z * ((a + b) / 2.);
        Boundary {
            area: self.radians * r * (b - a),
            center: mid + self.mean * r,
            point: mid + self.mid * r,
            normal: self.mid * sign,
            cylinder: Some((r, [a, b])),
        }
    }

    fn cap(&self, inner: f64, outer: f64, z: f64, normal: V) -> Boundary {
        // Area-weighted mean radius of the annular sector, cancelling
        // (outer - inner) from the ratio of cubic and quadratic differences.
        let sum = outer + inner;
        let radius = (2. / 3.) * (sum - outer * inner / sum);
        Boundary {
            area: self.radians * (outer - inner) * sum / 2.,
            center: V::Z * z + self.mean * radius,
            point: V::Z * z + self.mid * (sum / 2.),
            normal,
            cylinder: None,
        }
    }
}

fn bounds(r: f64, a: f64, b: f64, angle: f64) -> [V; 2] {
    let mut lo = V::new(-r, -r, a);
    let mut hi = V::new(r, r, b);
    if angle.abs() == 90. {
        lo.x = 0.;
    }
    if angle.abs() <= 180. {
        if angle > 0. {
            lo.y = 0.;
        } else {
            hi.y = 0.;
        }
    }
    [lo, hi]
}

fn cylinder(r: f64, a: f64, b: f64, trace: &mut Trace) -> Result<Solid, Error> {
    let s = Sweep::new(360.);
    let h = b - a;
    let verify = |body: &Solid, z| {
        let bottom = s.cap(0., r, z, -V::Z);
        check(
            body,
            bounds(r, z, z + h, 360.),
            bottom.area * h,
            &[bottom, s.cap(0., r, z + h, V::Z), s.wall(r, z, z + h, 1.)],
        )
    };
    trace.kernel_calls += 1;
    let body = Solid::cylinder(r, V::Z * h);
    verify(&body, 0.)?;
    trace.kernel_calls += 1;
    let placed = body.translate(V::Z * a);
    verify(&placed, a)?;
    Ok(placed)
}

fn radial(p: Plan, ray: V, normal: V) -> Boundary {
    let lower = (p.flange - p.bore) * (p.shoulder - p.bottom);
    let upper = (p.upper - p.bore) * (p.top - p.shoulder);
    let a = (ray * (p.flange + p.bore) + V::Z * (p.bottom + p.shoulder)) / 2.;
    let b = (ray * (p.upper + p.bore) + V::Z * (p.shoulder + p.top)) / 2.;
    Boundary {
        area: lower + upper,
        center: (a * lower + b * upper) / (lower + upper),
        point: a,
        normal,
        cylinder: None,
    }
}

fn stepped(body: &Solid, p: Plan, bore: f64, angle: f64) -> Result<(), Error> {
    let s = Sweep::new(angle);
    let bottom = s.cap(bore, p.flange, p.bottom, -V::Z);
    let top = s.cap(bore, p.upper, p.top, V::Z);
    let mm3 = bottom.area * (p.shoulder - p.bottom) + top.area * (p.top - p.shoulder);
    let mut faces = vec![
        bottom,
        top,
        s.cap(p.upper, p.flange, p.shoulder, V::Z),
        s.wall(p.flange, p.bottom, p.shoulder, 1.),
        s.wall(p.upper, p.shoulder, p.top, 1.),
    ];
    if bore > 0. {
        faces.push(s.wall(bore, p.bottom, p.top, -1.));
    }
    if angle.abs() < 360. {
        let sign = angle.signum();
        let end = V::new(angle.to_radians().cos(), angle.to_radians().sin(), 0.);
        faces.push(radial(p, V::X, -V::Y * sign));
        faces.push(radial(p, end, V::Z.cross(end) * sign));
    }
    check(body, bounds(p.flange, p.bottom, p.top, angle), mm3, &faces)
}

fn trim_tool(p: Plan, trace: &mut Trace) -> Result<Solid, Error> {
    // At 270° the box covers the omitted quadrant on the opposite side.
    let angle = if p.angle.abs() == 270. {
        -p.angle.signum() * 90.
    } else {
        p.angle
    };
    let [lo, hi] = bounds(p.flange + 1., p.bottom - 1., p.top + 1., angle);
    let size = hi - lo;
    let mut faces = vec![];
    for (i, axis) in [V::X, V::Y, V::Z].into_iter().enumerate() {
        for normal in [-axis, axis] {
            let center = (lo + hi + normal * size[i]) / 2.;
            faces.push(Boundary {
                area: size[(i + 1) % 3] * size[(i + 2) % 3],
                center,
                point: center,
                normal,
                cylinder: None,
            });
        }
    }
    trace.kernel_calls += 1;
    let tool = Solid::cube(lo, hi);
    check(&tool, [lo, hi], size.x * size.y * size.z, &faces)?;
    Ok(tool)
}

pub(super) fn build(p: Plan, trace: &mut Trace) -> Result<Solid, Error> {
    if ![90., 180., 270., 360.].contains(&p.angle.abs()) {
        return Err(Error::Validation("unsupported revolve angle".into()));
    }
    let a = cylinder(p.flange, p.bottom, p.shoulder, trace)?;
    let b = cylinder(p.upper, (p.bottom + p.shoulder) / 2., p.top, trace)?;
    trace.kernel_calls += 1;
    let stock = (&a + &b).build()?;
    stepped(&stock, p, 0., 360.)?;

    let c = cylinder(p.bore, p.bottom - 1., p.top + 1., trace)?;
    trace.kernel_calls += 1;
    let full = (&stock - &c).build()?;
    stepped(&full, p, p.bore, 360.)?;

    let body = if p.angle.abs() == 360. {
        full
    } else {
        let tool = trim_tool(p, trace)?;
        trace.kernel_calls += 1;
        let part = if p.angle.abs() == 270. {
            &full - &tool
        } else {
            &full * &tool
        }
        .build()?;
        stepped(&part, p, p.bore, p.angle)?;
        part
    };
    volume(&body, p.volume_mm3)?;
    Ok(body)
}
