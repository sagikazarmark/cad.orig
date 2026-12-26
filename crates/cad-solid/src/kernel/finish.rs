//! Both supported corners are constant through Z. Resolve the entire live
//! boundary against that section before cutting, including C on a rounded
//! plate. The same check applies to tools and results, with no shape repair.
use super::{Edge, Solid, Trace, V};
use crate::finish::Plan;
use cadrum::{Error, Face, SurfaceKind};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, PI, TAU};

const EPS: f64 = 1e-7;
const LENGTH: f64 = 0.0001;
const AREA: f64 = 0.001;
const VOLUME: f64 = 0.001;
const INPUT_LIMIT: usize = 64;
const RESULT_LIMIT: usize = 80;

fn invalid(reason: &str) -> Error {
    Error::Validation(format!("finish: {reason}"))
}

fn near(a: V, b: V) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs().max_element() <= EPS
}

fn volume(measured: f64, expected: f64) -> Result<(), Error> {
    if measured > 0. && expected > 0. && (measured - expected).abs() <= VOLUME {
        Ok(())
    } else {
        Err(invalid(&format!(
            "expected {expected} mm³, measured {measured}"
        )))
    }
}

// Walk each horizontal loop with material on the left. Positive radii
// turn counterclockwise, negative radii clockwise (hole or tool relief).
#[derive(Clone, Copy)]
struct Curve {
    a: V,
    b: V,
    arc: Option<(V, f64)>,
}

impl Curve {
    fn line(a: V, b: V) -> Self {
        Self { a, b, arc: None }
    }

    fn circle(center: V, r: f64) -> Self {
        // The +Z cylinder primitive places its one seam on the +X ray.
        let a = center + V::X * r.abs();
        Self {
            a,
            b: a,
            arc: Some((center, r)),
        }
    }

    fn raised(self, up: V) -> Self {
        Self {
            a: self.a + up,
            b: self.b + up,
            arc: self.arc.map(|(o, r)| (o + up, r)),
        }
    }

    fn mid(self) -> V {
        match self.arc {
            None => (self.a + self.b) / 2.,
            Some((o, _)) if self.a == self.b => o + (o - self.a),
            Some((o, r)) => o + ((self.a - o) + (self.b - o)).normalize() * r.abs(),
        }
    }

    fn tangent(self, p: V) -> V {
        match self.arc {
            None => (self.b - self.a).normalize(),
            Some((o, r)) => V::Z.cross(p - o) / r,
        }
    }

    // Curve parameterization may run either way, including on closed rims.
    // Require one consistent direction at both ends and inside the trim.
    fn matches(self, edge: &Edge, a: V, b: V) -> bool {
        let forward = near(a, self.a) && near(b, self.b);
        let reverse = near(a, self.b) && near(b, self.a);
        if !forward && !reverse {
            return false;
        }
        let mid = self.mid();
        let (p, t) = edge.project(mid);
        let sign = if forward && (!reverse || t.dot(self.tangent(mid)) > 0.) {
            1.
        } else {
            -1.
        };
        near(p, mid)
            && near(t, self.tangent(mid) * sign)
            && near(edge.start_tangent(), self.tangent(a) * sign)
            && near(edge.end_tangent(), self.tangent(b) * sign)
    }

    fn wall(self, face: &Face, up: V) -> bool {
        let Some(s) = face.surface() else {
            return false;
        };
        if !s.origin.is_finite() || !s.axis_x.is_finite() {
            return false;
        }
        let center = face.center();
        let section = self.raised(up / 2.);
        let mid = section.mid();
        let normal = |p| section.tangent(p).cross(V::Z);
        let on_wall = |p| {
            let (q, n) = face.project(p);
            near(p, q) && near(n, normal(p))
        };
        let length = match (s.kind, section.arc) {
            (SurfaceKind::Plane, None) => {
                let n = normal(mid);
                if !near(center, mid)
                    || !(near(s.axis_z, n) || near(s.axis_z, -n))
                    || !(s.origin - mid).dot(n).abs().le(&EPS)
                {
                    return false;
                }
                (self.b - self.a).length()
            }
            (SurfaceKind::Cylinder { radius }, Some((o, r))) => {
                let closed = self.a == self.b;
                let mean = if closed {
                    o
                } else {
                    o + (mid - o) * (FRAC_1_SQRT_2 / FRAC_PI_4)
                };
                if !(radius - r.abs()).abs().le(&EPS)
                    || !near(center, mean)
                    || !near(s.axis_z.abs(), V::Z)
                    || !near(s.origin, V::new(o.x, o.y, s.origin.z))
                    // The A wall must meet both planes tangentially at the
                    // two full-height transition lines.
                    || !(closed || on_wall(section.a) && on_wall(section.b))
                {
                    return false;
                }
                r.abs() * if closed { TAU } else { FRAC_PI_2 }
            }
            _ => return false,
        };
        let area = face.area();
        area > 0. && (area - length * up.z).abs() <= AREA && on_wall(mid)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    Bottom,
    Top,
    Wall(usize),
}
use Role::*;

struct Boundary {
    curve: Curve,
    remaining: Vec<Role>,
}

struct Section {
    lo: V,
    hi: V,
    area: f64,
    walls: Vec<Curve>,
}

impl Section {
    fn plate(plan: &Plan, r: f64, d: f64) -> Self {
        let a = V::from_array(plan.map.lo);
        let hi = V::from_array(plan.map.hi);
        let size = hi - a;
        let b = a + V::X * size.x;
        let c = V::new(hi.x, hi.y, a.z);
        let back_left = a + V::Y * size.y;
        let mut walls = vec![Curve::line(a + V::X * r, b), Curve::line(b, c - V::Y * d)];
        if d > 0. {
            walls.push(Curve::line(c - V::Y * d, c - V::X * d));
        }
        walls.push(Curve::line(c - V::X * d, back_left));
        walls.push(Curve::line(back_left, a + V::Y * r));
        if r > 0. {
            walls.push(Curve {
                a: a + V::Y * r,
                b: a + V::X * r,
                arc: Some((a + (V::X + V::Y) * r, r)),
            });
        }
        let mut area = size.x * size.y - r * r * (1. - FRAC_PI_4) - d * d / 2.;
        if let Some(bore) = plan.map.bore {
            let [x, y] = bore.center;
            walls.push(Curve::circle(V::new(x, y, a.z), -bore.radius));
            area -= PI * bore.radius * bore.radius;
        }
        Self {
            lo: a,
            hi,
            area,
            walls,
        }
    }

    fn rectangle(corners: [V; 4], h: f64) -> Self {
        let [a, b, c, d] = corners;
        Self {
            lo: a.min(b).min(c).min(d),
            hi: a.max(b).max(c).max(d) + V::Z * h,
            area: (b - a).length() * (d - a).length(),
            walls: vec![
                Curve::line(a, b),
                Curve::line(b, c),
                Curve::line(c, d),
                Curve::line(d, a),
            ],
        }
    }

    fn cylinder(o: V, r: f64, h: f64) -> Self {
        let span = (V::X + V::Y) * r;
        Self {
            lo: o - span,
            hi: o + span + V::Z * h,
            area: PI * r * r,
            walls: vec![Curve::circle(o, r)],
        }
    }

    fn support(&self, face: &Face, role: Role, up: V) -> bool {
        let (z, normal) = match role {
            Wall(i) => return self.walls[i].wall(face, up),
            Bottom => (self.lo.z, -V::Z),
            Top => (self.hi.z, V::Z),
        };
        let Some(s) = face.surface() else {
            return false;
        };
        let area = face.area();
        let center = face.center();
        if !matches!(s.kind, SurfaceKind::Plane) || !center.is_finite() {
            return false;
        }
        // A cap centroid can fall in the bore.
        let (point, n) = face.project(center);
        near(n, normal)
            && near(s.axis_z.abs(), V::Z)
            && s.axis_x.is_finite()
            && s.origin.is_finite()
            && point.is_finite()
            && (s.origin.z - z).abs() <= EPS
            && (center.z - z).abs() <= EPS
            && (point.z - z).abs() <= EPS
            && area > 0.
            && (area - self.area).abs() <= AREA
    }

    fn boundary(&self, up: V) -> Vec<Boundary> {
        let mut edges = Vec::new();
        for (i, &curve) in self.walls.iter().enumerate() {
            edges.push(Boundary {
                curve,
                remaining: vec![Wall(i), Bottom],
            });
            edges.push(Boundary {
                curve: curve.raised(up),
                remaining: vec![Wall(i), Top],
            });
            // The pin reports distinct edges per face. A periodic seam has
            // just one contributor; ordinary verticals must have two.
            let remaining = self
                .walls
                .iter()
                .enumerate()
                .filter_map(|(j, w)| (j == i || w.b == curve.a).then_some(Wall(j)))
                .collect();
            edges.push(Boundary {
                curve: Curve::line(curve.a, curve.a + up),
                remaining,
            });
        }
        edges
    }

    fn check(&self, body: &Solid, chosen: Option<V>) -> Result<f64, Error> {
        body.validate_single_shell()?;
        let up = V::Z * (self.hi.z - self.lo.z);
        let measured = body.volume();
        volume(measured, self.area * up.z)?;
        for (p, q) in body.bounding_box().into_iter().zip([self.lo, self.hi]) {
            if !p.is_finite() || !q.is_finite() || (p - q).abs().max_element() > LENGTH {
                return Err(invalid("unexpected bounds"));
            }
        }

        // Include face-local occurrences: at most 18 + 8 + 35 on input,
        // 21 + 9 + 41 on output. Never persist or compare IDs across solids.
        let mut left = if chosen.is_some() {
            INPUT_LIMIT
        } else {
            RESULT_LIMIT
        };
        let mut charge = || {
            left = left
                .checked_sub(1)
                .ok_or_else(|| invalid("topology limit"))?;
            Ok::<_, Error>(())
        };
        let mut expected = self.boundary(up);
        let mut found = BTreeMap::new();
        let mut selected = 0;
        for edge in body.iter_edge() {
            charge()?;
            let (a, b) = (edge.start_point(), edge.end_point());
            let mut matches = expected
                .iter()
                .enumerate()
                .filter(|(_, e)| e.curve.matches(edge, a, b));
            let (i, entry) = matches
                .next()
                .ok_or_else(|| invalid("split or changed edge"))?;
            if matches.next().is_some() {
                return Err(invalid("ambiguous edge"));
            }
            if chosen.is_some_and(|p| near(entry.curve.a, p) && near(entry.curve.b, p + up))
                && entry.remaining.len() == 2
            {
                selected += 1;
            }
            if found.insert(edge.id(), expected.swap_remove(i)).is_some() {
                return Err(invalid("duplicate edge"));
            }
        }
        if !expected.is_empty() || selected != usize::from(chosen.is_some()) {
            return Err(invalid("missing boundary or selected corner"));
        }

        let mut face_ids = BTreeSet::new();
        let mut roles = BTreeSet::new();
        for face in body.iter_face() {
            charge()?;
            let mut possible = vec![Bottom, Top];
            possible.extend((0..self.walls.len()).map(Wall));
            let mut members = Vec::new();
            for edge in face.iter_edge() {
                charge()?;
                let entry = found
                    .get(&edge.id())
                    .ok_or_else(|| invalid("unknown face edge"))?;
                if !entry
                    .curve
                    .matches(edge, edge.start_point(), edge.end_point())
                {
                    return Err(invalid("relocated face edge"));
                }
                possible.retain(|role| entry.remaining.contains(role));
                members.push(edge.id());
            }
            // A cylinder's end disk has just one rim; distinguish it
            // from the wall by support even if the disk is visited first.
            possible.retain(|&role| self.support(face, role, up));
            let &[role] = possible.as_slice() else {
                return Err(invalid(
                    "unexpected or ambiguous support, area or incidence",
                ));
            };
            if !face_ids.insert(face.id()) || !roles.insert(role) {
                return Err(invalid("duplicate or split face"));
            }
            for id in members {
                let remaining = &mut found.get_mut(&id).unwrap().remaining;
                let i = remaining
                    .iter()
                    .position(|&r| r == role)
                    .ok_or_else(|| invalid("duplicate face edge"))?;
                remaining.swap_remove(i);
            }
        }
        if roles.len() != self.walls.len() + 2 || found.values().any(|e| !e.remaining.is_empty()) {
            return Err(invalid("incomplete shell incidence"));
        }
        Ok(measured)
    }
}

fn removal(before: f64, after: f64, tool: f64, delta: f64) -> Result<(), Error> {
    let removed = before - after;
    volume(removed, delta)?;
    if !tool.is_finite() || removed >= tool {
        return Err(invalid("expected partial tool overlap"));
    }
    Ok(())
}

fn fillet_tool(a: V, h: f64, r: f64, trace: &mut Trace) -> Result<Solid, Error> {
    let lo = a - V::ONE;
    let o = a + (V::X + V::Y) * r - V::Z;
    let b = lo + V::X * (1. + r);
    let d = lo + V::Y * (1. + r);
    let mut section = Section::rectangle([lo, b, o, d], h + 2.);
    trace.kernel_calls += 1;
    let block = Solid::cube(lo, section.hi);
    let before = section.check(&block, None)?;

    trace.kernel_calls += 1;
    let keep = Solid::cylinder(r, V::Z * (h + 4.));
    Section::cylinder(V::ZERO, r, h + 4.).check(&keep, None)?;
    trace.kernel_calls += 1;
    let keep = keep.translate(o - V::Z);
    let cylinder = Section::cylinder(o - V::Z, r, h + 4.).check(&keep, None)?;

    // The relieved block has a concave quarter cylinder. Build checks
    // cardinality over the complete Boolean result, including this tool.
    trace.kernel_calls += 1;
    let tool = (&block - &keep).build()?;
    let x = o - V::Y * r;
    let y = o - V::X * r;
    section.walls = vec![
        Curve::line(lo, b),
        Curve::line(b, x),
        Curve {
            a: x,
            b: y,
            arc: Some((o, -r)),
        },
        Curve::line(y, d),
        Curve::line(d, lo),
    ];
    let quarter = FRAC_PI_4 * r * r;
    section.area -= quarter;
    let after = section.check(&tool, None)?;
    removal(before, after, cylinder, quarter * (h + 2.))?;
    Ok(tool)
}

fn chamfer_tool(c: V, h: f64, d: f64, trace: &mut Trace) -> Result<Solid, Error> {
    let x = -d * FRAC_1_SQRT_2;
    let y = d + 1.;
    let corners = [
        V::new(x, -y, -1.),
        V::new(1., -y, -1.),
        V::new(1., y, -1.),
        V::new(x, y, -1.),
    ];
    let section = Section::rectangle(corners, h + 2.);
    trace.kernel_calls += 1;
    let block = Solid::cube(section.lo, section.hi);
    section.check(&block, None)?;
    trace.kernel_calls += 1;
    let rotated = block.rotate_z(FRAC_PI_4);
    let corners = corners.map(|p| {
        V::new(
            (p.x - p.y) * FRAC_1_SQRT_2,
            (p.x + p.y) * FRAC_1_SQRT_2,
            p.z,
        )
    });
    Section::rectangle(corners, h + 2.).check(&rotated, None)?;
    trace.kernel_calls += 1;
    let tool = rotated.translate(c);
    Section::rectangle(corners.map(|p| p + c), h + 2.).check(&tool, None)?;
    Ok(tool)
}

pub(super) fn build(plan: &Plan, target: &Solid, trace: &mut Trace) -> Result<Solid, Error> {
    let r = plan.radius.unwrap_or_default();
    let d = plan.setback.unwrap_or_default();
    let a = V::from_array(plan.map.lo);
    let hi = V::from_array(plan.map.hi);
    let size = hi - a;
    let c = V::new(hi.x, hi.y, a.z);
    if !size.is_finite()
        || size.min_element() <= EPS
        || a.z != 0.
        || plan.map.bore.is_some() != plan.map.lineage.cut.is_some()
        || plan.map.bore.is_some_and(|b| {
            !b.radius.is_finite() || b.radius <= EPS || !b.center.into_iter().all(f64::is_finite)
        })
        || [plan.radius, plan.setback]
            .into_iter()
            .flatten()
            .any(|x| !(0.1..=1000.).contains(&x) || x >= size.x.min(size.y))
        || (plan.radius.is_none() && plan.setback.is_none())
    {
        return Err(invalid("invalid plate or finish dimensions"));
    }
    let result = Section::plate(plan, r, d);
    volume(plan.volume_mm3, result.area * size.z)?;
    let (before, tool, delta) = if plan.setback.is_some() {
        let before = Section::plate(plan, r, 0.).check(target, Some(c))?;
        (
            before,
            chamfer_tool(c, size.z, d, trace)?,
            size.z * d * d / 2.,
        )
    } else {
        let before = Section::plate(plan, 0., 0.).check(target, Some(a))?;
        (
            before,
            fillet_tool(a, size.z, r, trace)?,
            size.z * r * r * (1. - FRAC_PI_4),
        )
    };
    trace.kernel_calls += 1;
    let finished = (target - &tool).build()?;
    let after = result.check(&finished, None)?;
    volume(after, plan.volume_mm3)?;
    removal(before, after, tool.volume(), delta)?;
    Ok(finished)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bore, Lineage, Normal, SelectionMap, ThroughCut};

    fn plate(lo: V, w: f64, drilled: bool) -> (SelectionMap, Solid) {
        let hi = lo + V::new(w, 50., 6.);
        let mut stock = Solid::cube(lo, hi);
        let bore = drilled.then_some(Bore {
            center: [hi.x - 12., lo.y + 15.],
            radius: 4.,
        });
        if let Some(b) = bore {
            let [x, y] = b.center;
            let drill = Solid::cylinder(b.radius, V::Z * 8.).translate(V::new(x, y, -1.));
            stock = (&stock - &drill).build().unwrap();
        }
        let map = SelectionMap {
            operand_scale: Default::default(),
            lo: lo.to_array(),
            hi: hi.to_array(),
            bore,
            lineage: Lineage {
                extrusion: "stock".into(),
                sketch: "outline".into(),
                profile: "rectangle".into(),
                corners: ["a", "b", "c", "d"].map(String::from),
                sides: ["ab", "bc", "cd", "da"].map(String::from),
                cut: drilled.then(|| ThroughCut {
                    feature: "cut".into(),
                    sketch: "drill".into(),
                    profile: "hole".into(),
                    circle: "circle".into(),
                    center: "center".into(),
                    direction: Normal::Positive,
                }),
            },
        };
        (map, stock)
    }

    fn plan(map: &SelectionMap, radius: Option<f64>, setback: Option<f64>) -> Plan {
        let w = map.hi[0] - map.lo[0];
        let bore = map.bore.map_or(0., |b| b.radius.powi(2) * PI);
        Plan {
            target: "plate".into(),
            selection: "saved".into(),
            map: map.clone(),
            radius,
            setback,
            volume_mm3: 6. * (50. * w - bore)
                - 6. * radius.unwrap_or_default().powi(2) * (1. - FRAC_PI_4)
                - 3. * setback.unwrap_or_default().powi(2),
        }
    }

    fn reject_before_tool(p: &Plan, body: &Solid) {
        body.validate_single_shell().unwrap();
        let mut trace = Trace::default();
        assert!(build(p, body, &mut trace).is_err());
        assert_eq!(trace.kernel_calls, 0);
    }

    #[test]
    fn full_boundary_and_area_are_required_independently_of_volume() {
        let (map, base) = plate(V::ZERO, 80., true);
        let p = plan(&map, Some(3.), None);
        let first = build(&p, &base, &mut Trace::default()).unwrap();
        let both = plan(&map, Some(3.), Some(2.));
        let second = build(&both, &first, &mut Trace::default()).unwrap();
        let count = |s: &Solid| {
            s.iter_edge().count()
                + s.iter_face()
                    .map(|f| 1 + f.iter_edge().count())
                    .sum::<usize>()
        };
        assert_eq!((count(&first), count(&second)), (61, 71));
        let section = Section::plate(&both, 3., 2.);
        section.check(&second, None).unwrap();
        assert!(
            section
                .check(&second, Some(V::new(80., 0., 0.)))
                .unwrap_err()
                .to_string()
                .contains("topology limit")
        );

        let corners = [V::ZERO, V::X * 80., V::new(80., 50., 0.), V::Y * 50.];
        let mut thin = Section::rectangle(corners, 0.1);
        let body = Solid::cube(thin.lo, thin.hi);
        thin.check(&body, None).unwrap();
        thin.area += 0.002;
        volume(body.volume(), thin.area * 0.1).unwrap();
        assert!(
            thin.check(&body, None)
                .unwrap_err()
                .to_string()
                .contains("area")
        );
        let slice = Solid::cube(V::new(10., -1., -1.), V::new(20., 51., 1.));
        assert!(matches!((&body - &slice).build(), Err(Error::NotOne(2))));
        let cover = Solid::cube(-V::ONE, thin.hi + V::ONE);
        assert!(matches!((&body - &cover).build(), Err(Error::NotOne(0))));
        // A duplicate argument is rejected by CellsBuilder before counting.
        assert!(matches!((&body - &body).build(), Err(Error::Boolean(_))));
    }

    #[test]
    fn both_corners_and_chamfer_alone_on_live_stock() {
        for (lo, w, drilled, r, d) in [
            (V::ZERO, 80., true, 3., 2.),
            (V::new(-35., 7., 0.), 100., true, 4., 4.125),
            (V::new(1090., -1170., 0.), 80., false, 0.1, 0.1),
        ] {
            let (map, base) = plate(lo, w, drilled);
            let mut trace = Trace::default();
            let rounded = build(&plan(&map, Some(r), None), &base, &mut trace).unwrap();
            assert_eq!(trace.kernel_calls, 5);
            for (target, radius) in [(&rounded, Some(r)), (&base, None)] {
                let p = plan(&map, radius, Some(d));
                let mut trace = Trace::default();
                let result = build(&p, target, &mut trace).unwrap();
                assert_eq!(trace.kernel_calls, 4);
                assert!((result.volume() - p.volume_mm3).abs() <= VOLUME);
                let c = lo + V::new(w, 50., 3.);
                let diag = V::X + V::Y;
                assert!(!result.contains(c - diag * (0.25 * d)));
                assert!(result.contains(c - diag * (0.75 * d)));
                let a = lo + V::Z * 3.;
                assert_eq!(result.contains(a + diag * (0.2 * r)), radius.is_none());
                assert!(result.contains(a + diag * (0.4 * r)));
                if drilled {
                    assert!(!result.contains(lo + V::new(w - 12., 15., 3.)));
                }
            }
        }
    }

    #[test]
    fn substituted_plate_changed_corner_and_stale_radius_fail_before_cut() {
        let (map, base) = plate(V::ZERO, 80., false);
        let fillet = plan(&map, Some(3.), None);
        let rounded = build(&fillet, &base, &mut Trace::default()).unwrap();
        let chamfer = plan(&map, Some(3.), Some(2.));
        reject_before_tool(&chamfer, &base);
        reject_before_tool(&fillet, &rounded);
        reject_before_tool(&plan(&map, None, Some(2.)), &rounded);
        // Same bounds and mass. In one case C survives but A is wrong;
        // in the other the round has actually replaced C.
        let wrong_b = rounded.mirror(V::X * 40., V::X);
        let wrong_c = wrong_b.mirror(V::Y * 25., V::Y);
        for body in [&wrong_b, &wrong_c] {
            assert!((body.volume() - rounded.volume()).abs() < VOLUME);
            reject_before_tool(&chamfer, body);
        }
        // Within the volume tolerance, outside corner resolution tolerance.
        let stale = plan(&map, Some(3.00001), Some(2.));
        assert!((stale.volume_mm3 - chamfer.volume_mm3).abs() < VOLUME);
        reject_before_tool(&stale, &rounded);
    }

    #[test]
    fn actual_split_c_on_rounded_plate_with_same_mass_is_rejected() {
        // Extruding this XZ section preserves a vertex halfway up C.
        let (map, _) = plate(V::ZERO, 80., false);
        let x = V::X * 80.;
        let mid = V::Z * 3.;
        let up = V::Z * 6.;
        let wire = Edge::polygon(&[V::ZERO, x, x + mid, x + up, up]).unwrap();
        let stock = Solid::extrude(&wire, V::Y * 50.).unwrap();
        let tool = fillet_tool(V::ZERO, 6., 3., &mut Trace::default()).unwrap();
        let split = (&stock - &tool).build().unwrap();
        let c = x + V::Y * 50.;
        assert!(split.iter_edge().any(|e| {
            let (a, b) = (e.start_point(), e.end_point());
            near(a.min(b), c) && near(a.max(b), c + mid)
        }));
        assert!((split.volume() - plan(&map, Some(3.), None).volume_mm3).abs() < VOLUME);
        reject_before_tool(&plan(&map, Some(3.), Some(2.)), &split);
    }

    #[test]
    fn wrong_bore_and_nonfinite_plan_are_rejected() {
        let (mut map, base) = plate(V::new(-20., 15., 0.), 80., true);
        let rounded = build(&plan(&map, Some(4.), None), &base, &mut Trace::default()).unwrap();
        map.bore.as_mut().unwrap().center[0] += 1.;
        reject_before_tool(&plan(&map, Some(4.), None), &base);
        reject_before_tool(&plan(&map, Some(4.), Some(1.)), &rounded);
        map.bore.as_mut().unwrap().center[0] -= 1.;
        map.bore.as_mut().unwrap().radius += 0.25;
        reject_before_tool(&plan(&map, Some(4.), Some(1.)), &rounded);
        map.bore.as_mut().unwrap().radius = 4.;
        reject_before_tool(&plan(&map, Some(f64::NAN), None), &base);
        reject_before_tool(&plan(&map, Some(4.), Some(f64::INFINITY)), &rounded);
        let mut bad = plan(&map, Some(4.), Some(1.));
        bad.volume_mm3 = f64::NAN;
        reject_before_tool(&bad, &rounded);
    }
}
