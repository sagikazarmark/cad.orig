//! Lower only the checked analytic profiles. Typed constructors avoid
//! extracting the first solid from a potentially multi-body prism.
use super::{Solid, Trace, V};
use crate::extrusion::{Boundary, Plan, Prism};
use cadrum::{Error, SurfaceKind};

const LENGTH: f64 = 0.0001;
const VOLUME: f64 = 0.001;

struct Frame {
    u: V,
    v: V,
    n: V,
}

impl Frame {
    fn at(&self, uv: [f64; 2], z: f64) -> V {
        self.u * uv[0] + self.v * uv[1] + self.n * z
    }

    fn make(&self, p: Prism, trace: &mut Trace) -> Result<Solid, Error> {
        let [a, b] = p.range;
        trace.kernel_calls += 1;
        let body = match p.boundary {
            Boundary::Rectangle { lo, hi } => {
                let x = self.at(lo, a);
                let y = self.at(hi, b);
                Solid::cube(x.min(y), x.max(y))
            }
            Boundary::Circle { center, radius } => {
                trace.kernel_calls += 1;
                Solid::cylinder(radius, self.n * (b - a)).translate(self.at(center, a))
            }
        };
        self.check(&body, p, None, p.volume())?;
        Ok(body)
    }

    // Enumerate the expected faces from the sketch in the local frame.
    // A circular modification changes one or both end caps, contributes
    // one cylindrical face and (unless through) one circular end face.
    fn check(
        &self,
        body: &Solid,
        stock: Prism,
        change: Option<(Prism, bool)>,
        volume: f64,
    ) -> Result<(), Error> {
        body.validate_single_shell()?;
        let measured = body.volume();
        if !measured.is_finite() || (measured - volume).abs() > VOLUME {
            return Err(Error::Validation(format!(
                "expected {volume} mm³, measured {measured}"
            )));
        }
        let [a, b] = stock.range;
        let mut range = [a, b];
        let [lo, hi] = stock.boundary.limits();
        let mut caps = [stock.boundary.area(); 2];
        let mut planes = vec![];
        let mut cylinder = None;
        match stock.boundary {
            Boundary::Rectangle { .. } => {
                for (i, axis) in [self.u, self.v].into_iter().enumerate() {
                    let area = (hi[1 - i] - lo[1 - i]) * (b - a);
                    planes.extend([(-axis, -lo[i], area), (axis, hi[i], area)]);
                }
            }
            Boundary::Circle { center, radius } => cylinder = Some((center, radius, [a, b], 1.)),
        }
        if let Some((tool, add)) = change {
            let Boundary::Circle { center, radius } = tool.boundary else {
                unreachable!()
            };
            let [start, end] = tool.range;
            let area = tool.boundary.area();
            if start < a {
                caps[0] -= area;
            }
            if end > b {
                caps[1] -= area;
            }
            let wall = if add {
                if start < a {
                    range[0] = start;
                    planes.push((-self.n, -start, area));
                    [start, a]
                } else {
                    range[1] = end;
                    planes.push((self.n, end, area));
                    [b, end]
                }
            } else {
                if start > a {
                    planes.push((self.n, start, area));
                }
                if end < b {
                    planes.push((-self.n, -end, area));
                }
                [a.max(start), b.min(end)]
            };
            cylinder = Some((center, radius, wall, if add { 1. } else { -1. }));
        }
        planes.extend([(-self.n, -a, caps[0]), (self.n, b, caps[1])]);
        let x = self.at(lo, range[0]);
        let y = self.at(hi, range[1]);
        let [min, max] = body.bounding_box();
        if !near(min, x.min(y)) || !near(max, x.max(y)) {
            return Err(Error::Validation("unexpected extrusion bounds".into()));
        }
        let bad = || Error::Validation("unexpected face, area, orientation or axis".into());
        for face in body.iter_face() {
            let surface = face.surface().ok_or_else(bad)?;
            let area = face.area();
            let center = face.center();
            if !area.is_finite() || area <= 0. || !center.is_finite() {
                return Err(bad());
            }
            match surface.kind {
                SurfaceKind::Plane => {
                    let (_, normal) = face.project(center);
                    let index = planes
                        .iter()
                        .position(|&(axis, offset, expected)| {
                            near(axis, normal)
                                && (center.dot(axis) - offset).abs() <= LENGTH
                                && (area - expected).abs() <= 0.001
                        })
                        .ok_or_else(bad)?;
                    planes.swap_remove(index);
                }
                SurfaceKind::Cylinder { radius } => {
                    let (uv, r, [start, end], sign) = cylinder.take().ok_or_else(bad)?;
                    let mid = self.at(uv, (start + end) / 2.);
                    let point = mid + self.u * r;
                    let (projected, normal) = face.project(point);
                    let expected = std::f64::consts::TAU * r * (end - start);
                    if !near(center, mid)
                        || !near(projected, point)
                        || !near(normal, self.u * sign)
                        || !(radius - r).abs().le(&LENGTH)
                        || (area - expected).abs() > 0.001
                    {
                        return Err(bad());
                    }
                    for z in [start, end] {
                        let offset = self.at(uv, z) - surface.origin;
                        if !near(offset, surface.axis_z * offset.dot(surface.axis_z)) {
                            return Err(bad());
                        }
                    }
                }
                _ => return Err(bad()),
            }
        }
        if !planes.is_empty() || cylinder.is_some() {
            return Err(bad());
        }
        Ok(())
    }
}

fn near(a: V, b: V) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs().max_element() <= LENGTH
}

pub(super) fn build(
    plan: Plan,
    target: Option<&Solid>,
    add: bool,
    trace: &mut Trace,
) -> Result<Solid, Error> {
    let [u, v, n] = plan.plane.axes().map(V::from_array);
    let frame = Frame { u, v, n };
    let Some(tool) = plan.tool else {
        return frame.make(plan.stock, trace);
    };
    let base = target.ok_or_else(|| Error::Validation("missing extrusion target".into()))?;
    let cutter = frame.make(tool, trace)?;
    trace.kernel_calls += 1;
    // Boolean::build checks the complete result vector for exactly one solid.
    let body = if add { base + &cutter } else { base - &cutter }.build()?;
    frame.check(&body, plan.stock, Some((tool, add)), plan.volume_mm3)?;
    let delta = body.volume() - base.volume();
    if !delta.is_finite()
        || (if add { delta } else { -delta }) <= 0.
        || delta.abs() >= cutter.volume()
    {
        return Err(Error::Validation(
            "expected positive overlap and material change".into(),
        ));
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn binding_rejects_self_crossing_wire_and_enclosed_cavity() {
        let points = [V::ZERO, V::new(80., 50., 0.), V::X * 80., V::Y * 50.];
        let wire = cadrum::Edge::polygon(&points).unwrap();
        let invalid = Solid::extrude(&wire, V::Z * 6.).unwrap();
        assert!(invalid.validate_single_shell().is_err());
        let outer = Solid::cube(V::ZERO, V::splat(10.));
        let inner = Solid::cube(V::splat(2.), V::splat(8.));
        let hollow = (&outer - &inner).build().unwrap();
        assert!(hollow.validate_single_shell().is_err());
        outer.validate_single_shell().unwrap();
    }
}
