//! Additional checks on one live, prism-validated stock or through cut.
//! The pin enumerates distinct edges per shape, not individual wire uses.
//! TShape IDs are only useful within this call, paired with located geometry.
use super::{Edge, Solid, V};
use crate::SelectionMap;
use cadrum::{Face, SurfaceKind};
use std::collections::BTreeSet;

// Binary64 model coordinates, in mm. Even the narrowest admitted span
// (0.1 mm) leaves the endpoint neighborhoods disjoint.
const EPS: f64 = 1e-7;
const LIMIT: usize = 64;

fn near(a: V, b: V) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs().max_element() <= EPS
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Support {
    Side(usize),
    Bottom,
    Top,
    Bore,
}
use Support::*;

struct Stock {
    base: [V; 4],
    rise: V,
}

impl Stock {
    fn new(map: &SelectionMap) -> Result<Self, String> {
        let lo = V::from_array(map.lo);
        let hi = V::from_array(map.hi);
        let span = hi - lo;
        if !span.is_finite() || span.min_element() <= 2. * EPS || lo.z != 0. {
            return Err("invalid or ambiguous stock bounds".into());
        }
        Ok(Self {
            base: [
                lo,
                V::new(hi.x, lo.y, lo.z),
                V::new(hi.x, hi.y, lo.z),
                V::new(lo.x, hi.y, lo.z),
            ],
            rise: V::Z * span.z,
        })
    }

    fn support(&self, face: &Face) -> Result<Support, String> {
        let surface = face.surface().ok_or("missing analytic support")?;
        match surface.kind {
            SurfaceKind::Cylinder { .. } => return Ok(Bore),
            SurfaceKind::Plane => {}
            _ => return Err("unexpected curved face".into()),
        }
        let center = face.center();
        let (point, normal) = face.project(center);
        // A cap's centroid may be inside the hole. Its area and the bore
        // geometry were already checked against the tool by prism::build.
        for (role, n, z) in [(Bottom, -V::Z, 0.), (Top, V::Z, self.rise.z)] {
            if near(normal, n) && (surface.origin.z - z).abs() <= EPS {
                return Ok(role);
            }
        }
        for (i, n) in [-V::Y, V::X, V::Y, -V::X].into_iter().enumerate() {
            let a = self.base[i];
            let b = self.base[(i + 1) % 4];
            let mid = (a + b + self.rise) * 0.5;
            if near(normal, n)
                && (surface.origin - a).dot(n).abs() <= EPS
                && near(center, mid)
                && near(point, mid)
                && (face.area() - (b - a).length() * self.rise.z).abs() <= 1e-6
            {
                return Ok(Side(i));
            }
        }
        Err("unexpected planar support, orientation, center or area".into())
    }

    fn boundary(&self) -> Vec<Boundary> {
        let mut edges = Vec::new();
        for (i, &a) in self.base.iter().enumerate() {
            let b = self.base[(i + 1) % 4];
            let up = self.rise;
            edges.push(Boundary::new(a, a + up, [Side((i + 3) % 4), Side(i)]));
            edges.push(Boundary::new(a, b, [Side(i), Bottom]));
            edges.push(Boundary::new(a + up, b + up, [Side(i), Top]));
        }
        edges
    }
}

struct Boundary {
    a: V,
    b: V,
    id: Option<u64>,
    remaining: Vec<Support>,
}

impl Boundary {
    fn new(a: V, b: V, faces: impl Into<Vec<Support>>) -> Self {
        Self {
            a,
            b,
            id: None,
            remaining: faces.into(),
        }
    }

    // The two perpendicular, verified planes constrain their common edge
    // to a line. Check both ends and curve directions on *each* occurrence,
    // independently of the direction in which the curve was constructed.
    fn resolve<'a>(all: &'a mut [Self], edge: &Edge) -> Result<&'a mut Self, String> {
        let (a, b) = (edge.start_point(), edge.end_point());
        let entry = all
            .iter_mut()
            .find(|e| (near(a, e.a) && near(b, e.b)) || (near(a, e.b) && near(b, e.a)))
            .ok_or("unexpected or split boundary edge")?;
        if entry.a == entry.b {
            return Ok(entry); // Closed rim on the already verified cylinder.
        }
        let mut direction = (entry.b - entry.a).normalize();
        if near(a, entry.b) {
            direction = -direction;
        }
        let mid = (entry.a + entry.b) * 0.5;
        let (point, tangent) = edge.project(mid);
        if near(point, mid)
            && near(tangent, direction)
            && near(edge.start_tangent(), direction)
            && near(edge.end_tangent(), direction)
        {
            Ok(entry)
        } else {
            Err("unexpected boundary curve".into())
        }
    }
}

struct Candidates<'a> {
    edges: Vec<&'a Edge>,
    faces: Vec<(&'a Face, Vec<&'a Edge>)>,
}

impl<'a> Candidates<'a> {
    fn read(body: &'a Solid) -> Result<Self, String> {
        // Count even the face-local occurrences against the same budget.
        let mut left = LIMIT;
        let mut charge = || -> Result<(), String> {
            left = left.checked_sub(1).ok_or("topology candidate limit")?;
            Ok(())
        };
        let mut edges = Vec::new();
        let mut faces = Vec::new();
        for edge in body.iter_edge() {
            charge()?;
            edges.push(edge);
        }
        for face in body.iter_face() {
            charge()?;
            let mut members = Vec::new();
            for edge in face.iter_edge() {
                charge()?;
                members.push(edge);
            }
            faces.push((face, members));
        }
        Ok(Self { edges, faces })
    }

    fn check(&self, map: &SelectionMap) -> Result<(), String> {
        let stock = Stock::new(map)?;
        let mut expected = stock.boundary();
        let mut ids = BTreeSet::new();
        let mut supports = BTreeSet::new();
        let mut faces = Vec::new();
        for (face, members) in &self.faces {
            let role = stock.support(face)?;
            if !ids.insert(face.id()) || !supports.insert(role) {
                return Err("duplicate or split face".into());
            }
            if role == Bore {
                let circle = map.bore.ok_or("unexpected bore")?;
                let [x, y] = circle.center;
                let surface = face.surface().ok_or("missing bore surface")?;
                let SurfaceKind::Cylinder { radius } = surface.kind else {
                    return Err("bore lost its cylinder".into());
                };
                if !(radius - circle.radius).abs().le(&EPS)
                    || !near(face.center(), V::new(x, y, stock.rise.z / 2.))
                {
                    return Err("bore disagrees with solved circle".into());
                }
                // This pin produces two closed rims meeting a single seam.
                // All their endpoints have the same XY, in any enumeration.
                let p = members.first().ok_or("empty bore")?.start_point();
                let a = V::new(p.x, p.y, 0.);
                let b = a + stock.rise;
                let lo = stock.base[0];
                let hi = stock.base[2];
                let inside = |x, min, max| min + EPS < x && x < max - EPS;
                if !inside(a.x, lo.x, hi.x) || !inside(a.y, lo.y, hi.y) {
                    return Err("bore meets exterior".into());
                }
                expected.push(Boundary::new(a, a, [Bottom, Bore]));
                expected.push(Boundary::new(b, b, [Top, Bore]));
                expected.push(Boundary::new(a, b, [Bore]));
            }
            faces.push((role, members));
        }
        let cut = map.lineage.cut.is_some();
        if map.bore.is_some() != cut
            || supports.contains(&Bore) != cut
            || supports.len() != 6 + usize::from(cut)
        {
            return Err("missing or unexpected support".into());
        }

        ids.clear();
        for edge in &self.edges {
            let entry = Boundary::resolve(&mut expected, edge)?;
            if !ids.insert(edge.id()) || entry.id.replace(edge.id()).is_some() {
                return Err("duplicate or merged solid edge".into());
            }
        }
        // Consume an exact incidence once. This admits at most two distinct
        // contributors per edge, and no leftover edges on any side or cap.
        for (role, members) in faces {
            for edge in members {
                let entry = Boundary::resolve(&mut expected, edge)?;
                if entry.id != Some(edge.id()) {
                    return Err("face edge disagrees with solid".into());
                }
                let index = entry
                    .remaining
                    .iter()
                    .position(|&r| r == role)
                    .ok_or("duplicate or unexpected edge incidence")?;
                entry.remaining.swap_remove(index);
            }
        }
        if expected.iter().any(|e| !e.remaining.is_empty()) {
            return Err("missing boundary edge or face incidence".into());
        }
        Ok(())
    }
}

pub(super) fn verify(body: &Solid, map: &SelectionMap) -> Result<(), String> {
    Candidates::read(body)?.check(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lineage, Normal, ThroughCut};

    fn map(lo: V, hi: V) -> SelectionMap {
        SelectionMap {
            operand_scale: Default::default(),
            bore: None,
            lo: lo.to_array(),
            hi: hi.to_array(),
            lineage: Lineage {
                extrusion: "stock".into(),
                sketch: "outline".into(),
                profile: "rectangle".into(),
                corners: ["a", "b", "c", "d"].map(String::from),
                sides: ["ab", "bc", "cd", "da"].map(String::from),
                cut: None,
            },
        }
    }

    fn check_both_orders(body: &Solid, map: &SelectionMap) {
        body.validate_single_shell().unwrap();
        verify(body, map).unwrap();
        let mut c = Candidates::read(body).unwrap();
        c.edges.reverse();
        c.faces.reverse();
        for (_, members) in &mut c.faces {
            members.reverse();
        }
        c.check(map).unwrap();
    }

    #[test]
    fn translated_narrow_square_and_through_cut_in_either_order() {
        let lo = V::new(1899.9, -1920., 0.);
        let hi = lo + V::splat(0.1);
        check_both_orders(&Solid::cube(lo, hi), &map(lo, hi));

        let lo = V::new(-20., 15., 0.);
        let hi = lo + V::new(80., 50., 6.);
        let mut m = map(lo, hi);
        let stock = Solid::cube(lo, hi);
        check_both_orders(&stock, &m);
        let tool = Solid::cylinder(5., V::Z * 8.).translate(V::new(20., 40., -1.));
        let cut = (&stock - &tool).build().unwrap();
        assert!(verify(&cut, &m).is_err());
        m.bore = Some(crate::Bore {
            center: [20., 40.],
            radius: 5.,
        });
        m.lineage.cut = Some(ThroughCut {
            feature: "cut".into(),
            sketch: "drill".into(),
            profile: "hole".into(),
            circle: "circle".into(),
            center: "center".into(),
            direction: Normal::Positive,
        });
        check_both_orders(&cut, &m);
        m.bore.as_mut().unwrap().center[0] += 1.;
        assert!(verify(&cut, &m).is_err());
        m.bore.as_mut().unwrap().center[0] -= 1.;
        m.bore.as_mut().unwrap().radius += 0.5;
        assert!(verify(&cut, &m).is_err());
        assert!(verify(&stock, &m).is_err());
    }

    #[test]
    fn actual_split_vertical_edge_merged_side_and_notch_are_rejected() {
        let m = map(V::ZERO, V::splat(10.));
        // Extruding this XZ profile preserves a collinear vertex at z=4.
        let profile = [
            V::ZERO,
            V::Z * 4.,
            V::Z * 10.,
            V::new(10., 0., 10.),
            V::X * 10.,
        ];
        let wire = Edge::polygon(&profile).unwrap();
        let split = Solid::extrude(&wire, V::Y * 10.).unwrap();
        split.validate_single_shell().unwrap();
        assert!((split.volume() - 1000.).abs() < EPS);
        let fragment = split
            .iter_edge()
            .find(|e| {
                let a = e.start_point();
                let b = e.end_point();
                near(a.min(b), V::ZERO) && near(a.max(b), V::Z * 4.)
            })
            .unwrap();
        let mut boundary = Stock::new(&m).unwrap().boundary();
        assert!(Boundary::resolve(&mut boundary, fragment).is_err());
        let arc = Edge::arc_3pts(V::ZERO, V::new(1., 0., 5.), V::Z * 10.).unwrap();
        assert!(Boundary::resolve(&mut boundary, &arc).is_err());
        assert!(verify(&split, &m).is_err());

        let stock = Solid::cube(V::ZERO, V::splat(10.));
        let extension = Solid::cube(V::X * 10., V::new(15., 10., 10.));
        let merged = (&stock + &extension).build().unwrap().clean().unwrap();
        merged.validate_single_shell().unwrap();
        assert_eq!(merged.iter_face().count(), 6);
        assert!(verify(&merged, &m).is_err());

        let tool = Solid::cube(V::new(-1., 2., 3.), V::new(1., 4., 7.));
        let notch = (&stock - &tool).build().unwrap();
        notch.validate_single_shell().unwrap();
        assert!(verify(&notch, &m).is_err());
    }

    #[test]
    fn duplicate_missing_wrong_or_relocated_contributors_are_rejected() {
        let m = map(V::ZERO, V::splat(10.));
        let stock = Solid::cube(V::ZERO, V::splat(10.));
        let mut c = Candidates::read(&stock).unwrap();
        c.check(&m).unwrap();
        let stock_shape = Stock::new(&m).unwrap();
        let index = |role| {
            c.faces
                .iter()
                .position(|(face, _)| stock_shape.support(face).unwrap() == role)
                .unwrap()
        };
        let side = index(Side(0));
        let wrong_side = index(Side(2));
        let vertical = c.faces[side]
            .1
            .iter()
            .position(|e| (e.start_point().z - e.end_point().z).abs() > 9.)
            .unwrap();
        let edge = c.faces[side].1[vertical];
        let duplicate = edge.clone();
        c.edges.push(&duplicate);
        assert!(c.check(&m).is_err());
        c.edges.pop();
        c.faces.push(c.faces[0].clone());
        assert!(c.check(&m).is_err());
        c.faces.pop();

        c.faces[side].1.remove(vertical);
        assert!(c.check(&m).is_err());
        c.faces[wrong_side].1.push(edge);
        assert!(c.check(&m).is_err());
        c.faces[wrong_side].1.pop();
        c.faces[side].1.push(&duplicate);
        assert!(c.check(&m).is_err());
        let moved = edge.shallow().translate(V::X);
        assert_eq!(edge.id(), moved.id());
        c.faces[side].1[3] = &moved;
        assert!(c.check(&m).is_err());
        c.faces[side].1[3] = edge;
        c.check(&m).unwrap();
        c.faces[side].1.push(edge);
        assert!(c.check(&m).is_err());
    }

    #[test]
    fn candidate_budget_counts_face_membership() {
        let points: Vec<_> = (0..10)
            .map(|i| {
                let angle = std::f64::consts::TAU * f64::from(i) / 10.;
                V::new(angle.cos(), angle.sin(), 0.)
            })
            .collect();
        let body = Solid::extrude(&Edge::polygon(&points).unwrap(), V::Z).unwrap();
        assert!(body.iter_edge().count() + body.iter_face().count() < LIMIT);
        assert!(Candidates::read(&body).is_err());
    }
}
