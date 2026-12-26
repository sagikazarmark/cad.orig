//! Packet evidence for the saved back-right edge after rounding the front
//! left. The caller guards the retained build, scene and original reference.
//! This check deliberately does not produce a pick map.
use super::{
    BAND, BORE, Body, Bore, InstanceId, Loop, Mesh, PartId, Point, Rim, Scene, SelectionMap,
    closed, connected, corners, interior, key, on_bore, rounding, surface, wall_triangle,
};
use std::collections::{BTreeMap, BTreeSet};

const FILLET: usize = 7;

struct Plate {
    bounds: [Point; 2],
    // Front tangent, B, C, D, left tangent, in order on each cap.
    outline: [[Point; 5]; 2],
    fillet: Bore,
    bore: Option<Bore>,
}

pub(crate) fn verify(scene: &Scene, map: &SelectionMap, radius: f64) -> bool {
    let [body] = scene.bodies() else {
        return false;
    };
    let mesh = &body.mesh;
    if !body.visible
        || body.instance != InstanceId(0)
        || body.part != PartId(0)
        || body.translation != [0.; 3]
        || body.rotation != Body::IDENTITY
        || mesh.parts.is_some()
        || mesh.triangles.len() > 16_384
        || mesh.edges.len() > 16_384
        || !(0.1..=1000.).contains(&radius)
        || !map.corner_clearance(Some(radius), None)
        || map.lineage.cut.is_some() != map.bore.is_some()
    {
        return false;
    }
    for names in [&map.lineage.corners, &map.lineage.sides] {
        if names.iter().any(String::is_empty) || names.iter().collect::<BTreeSet<_>>().len() != 4 {
            return false;
        }
    }
    for i in 0..3 {
        let span = map.hi[i] - map.lo[i];
        if span <= 2. * BAND {
            return false;
        }
        for (p, q) in mesh.bounds.iter().zip([map.lo, map.hi]) {
            if !q[i].is_finite()
                || q[i].abs() > 1000.
                || (f64::from(p[i]) - q[i]).abs() > rounding(q[i])
            {
                return false;
            }
        }
    }
    if let Some(bore) = map.bore
        && !(bore.radius > 0.
            && (0..2).all(|i| {
                map.lo[i] < bore.center[i] - bore.radius && bore.center[i] + bore.radius < map.hi[i]
            }))
    {
        return false;
    }
    let bounds = mesh.bounds.map(key);
    let center = [map.lo[0] + radius, map.lo[1] + radius];
    let [x, y, _] = key([center[0] as f32, center[1] as f32, 0.]);
    let outline = bounds.map(|[_, _, z]| {
        let [a, b, c, d] = corners(bounds, z);
        [[x, a[1], z], b, c, d, [a[0], y, z]]
    });
    let plate = Plate {
        bounds,
        outline,
        fillet: Bore { center, radius },
        bore: map.bore,
    };
    plate.segments(mesh) && plate.groups(mesh).is_some()
}

impl Plate {
    fn on_arc(&self, p: Point) -> bool {
        let [front, _, _, _, left] = self.outline[0];
        (left[0]..=front[0]).contains(&p[0])
            && (front[1]..=left[1]).contains(&p[1])
            && on_bore(p, self.fillet)
    }

    // Rim::add directs the chords counterclockwise, here from left to
    // front. Close only for the connectivity test. A single chord would
    // give exactly the same evidence as a chamfer.
    fn arcs_complete(&self, arcs: [Rim; 2]) -> bool {
        arcs.into_iter().zip(self.outline).all(|(mut arc, ring)| {
            arc.lines.len() >= 2
                && arc.lines.insert(ring[0], ring[4]).is_none()
                && closed(arc.lines)
        })
    }

    // Check independent topological polylines, including exactly one
    // full-height C. Their chord counts need not match the triangulation.
    fn segments(&self, mesh: &Mesh) -> bool {
        let [bottom, top] = self.outline;
        let mut straight = BTreeSet::new();
        for ring in self.outline {
            for i in 0..4 {
                let mut line = [ring[i], ring[i + 1]];
                line.sort_unstable();
                straight.insert(line);
            }
        }
        for i in 0..5 {
            straight.insert([bottom[i], top[i]]);
        }
        let mut arcs: [Rim; 2] = Default::default();
        let mut rims: [Rim; 2] = Default::default();
        let mut seam = None;
        for edge in &mesh.edges {
            let mut line = edge.map(key);
            line.sort_unstable();
            if straight.remove(&line) {
                continue;
            }
            let [a, b] = line;
            let on_wall = self.bore.filter(|&bore| {
                line.iter()
                    .all(|&p| interior(self.bounds, p) && on_bore(p, bore))
            });
            if a[2] == b[2] {
                let Some(end) = self.bounds.iter().position(|p| p[2] == a[2]) else {
                    return false;
                };
                let valid = if let Some(bore) = on_wall {
                    rims[end].add(a, b, bore, true)
                } else {
                    self.on_arc(a) && self.on_arc(b) && arcs[end].add(a, b, self.fillet, true)
                };
                if !valid {
                    return false;
                }
            } else if on_wall.is_none()
                || a[..2] != b[..2]
                || a[2] != bottom[0][2]
                || b[2] != top[0][2]
                || seam.replace(line).is_some()
            {
                return false;
            }
        }
        straight.is_empty()
            && self.arcs_complete(arcs)
            && seam.is_none_or(|[a, b]| {
                rims[0].lines.contains_key(&a) && rims[1].lines.contains_key(&b)
            })
            && (self.bore.is_none() || rims.into_iter().all(Rim::complete))
    }

    // Each side must have one rectangular boundary. Allow subdivisions,
    // but require each directed piece to meet the correct neighboring face.
    // In particular, the right side goes up at C and the back goes down.
    fn side_line(&self, side: usize, other: usize, a: Point, b: Point) -> bool {
        let [bottom, top] = self.outline;
        let i = side;
        let j = i + 1;
        let (from, to) = match other {
            4 => (bottom[i], bottom[j]),
            5 => (top[j], top[i]),
            n if n == [FILLET, 0, 1, 2][i] => (top[i], bottom[i]),
            n if n == [1, 2, 3, FILLET][i] => (bottom[j], top[j]),
            _ => return false,
        };
        (0..3).all(|k| {
            if from[k] <= to[k] {
                from[k] <= a[k] && a[k] <= b[k] && b[k] <= to[k]
            } else {
                from[k] >= a[k] && a[k] >= b[k] && b[k] >= to[k]
            }
        })
    }

    fn groups(&self, mesh: &Mesh) -> Option<()> {
        let mut ids = [None; 8];
        let mut uses = BTreeMap::new();
        for (i, (&tri, &id)) in mesh.triangles.iter().zip(&mesh.faces).enumerate() {
            let points = tri.map(|k| key(mesh.positions[k as usize]));
            // Tangent nodes can be shared with a plane or have separate
            // shading vertices. Classify the whole triangle by geometry.
            let role = if tri
                .iter()
                .all(|&k| mesh.normals[k as usize][2].abs() < 1e-6)
                && points.iter().all(|&p| self.on_arc(p))
            {
                FILLET
            } else {
                surface(mesh, tri, points, self.bounds)?
            };
            if role == BORE {
                let bore = self.bore?;
                if !points.iter().all(|&p| on_bore(p, bore)) {
                    return None;
                }
            }
            if *ids[role].get_or_insert(id) != id {
                return None;
            }
            let [a, b, c] = points;
            for (slot, line) in [[a, b], [b, c], [c, a]].into_iter().enumerate() {
                if line[0] == line[1] || uses.insert(line, (role, i, slot)).is_some() {
                    return None;
                }
            }
        }
        if ids.iter().flatten().collect::<BTreeSet<_>>().len()
            != 7 + usize::from(self.bore.is_some())
        {
            return None;
        }

        let mut sides: [Loop; 4] = Default::default();
        let mut arcs: [Rim; 2] = Default::default();
        let mut rims: [Rim; 2] = Default::default();
        let mut neighbors = vec![[0; 3]; mesh.triangles.len()];
        for (&[a, b], &(role, i, slot)) in &uses {
            let &(other, j, _) = uses.get(&[b, a])?;
            neighbors[i][slot] = j;
            if role == other {
                continue;
            }
            if role < 4 {
                if !self.side_line(role, other, a, b) || sides[role].insert(a, b).is_some() {
                    return None;
                }
            } else if role == 4 || role == 5 {
                // Top cap outer boundary runs CCW, inner boundary CW.
                let (u, v) = if role == 5 { (a, b) } else { (b, a) };
                let valid = match other {
                    FILLET => arcs[role - 4].add(u, v, self.fillet, false),
                    BORE => rims[role - 4].add(v, u, self.bore?, false),
                    _ => other < 4,
                };
                if !valid {
                    return None;
                }
            } else if other >= BORE {
                return None;
            }
        }
        if !connected(&mesh.faces, &neighbors) || !sides.into_iter().all(closed) {
            return None;
        }
        for (&tri, &id) in mesh.triangles.iter().zip(&mesh.faces) {
            let (circle, chords, outward) = if Some(id) == ids[FILLET] {
                (self.fillet, &arcs, true)
            } else if Some(id) == ids[BORE] {
                (self.bore?, &rims, false)
            } else {
                continue;
            };
            let mut points = tri.map(|k| key(mesh.positions[k as usize]));
            let mut normals = tri.map(|k| mesh.normals[k as usize]);
            if outward {
                // wall_triangle expects the inward face of a cylinder.
                points.reverse();
                normals.reverse();
                normals = normals.map(|n| n.map(|v| -v));
            }
            if !wall_triangle(points, normals, circle, chords, self.bounds) {
                return None;
            }
        }
        (self.arcs_complete(arcs) && (self.bore.is_none() || rims.into_iter().all(Rim::complete)))
            .then_some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_solid::{Lineage, Normal, ThroughCut};

    fn stock(drilled: bool) -> SelectionMap {
        SelectionMap {
            operand_scale: Default::default(),
            lo: [0.; 3],
            hi: [40., 40., 8.],
            bore: drilled.then_some(Bore {
                center: [20., 20.],
                radius: 5.,
            }),
            lineage: Lineage {
                extrusion: "plate".into(),
                sketch: "outline".into(),
                profile: "rectangle".into(),
                corners: ["a", "b", "c", "d"].map(String::from),
                sides: ["front", "right", "back", "left"].map(String::from),
                cut: drilled.then(|| ThroughCut {
                    feature: "pocket".into(),
                    sketch: "bore".into(),
                    profile: "tool".into(),
                    circle: "circle".into(),
                    center: "origin".into(),
                    direction: Normal::Positive,
                }),
            },
        }
    }

    type Vertex = [f32; 3];

    fn profile(r: f64, n: usize) -> Vec<Vertex> {
        let mut ring = vec![
            [r as f32, 0., 0.],
            [40., 0., 0.],
            [40., 40., 0.],
            [0., 40., 0.],
        ];
        if r > 0. {
            ring.extend((0..n).map(|i| {
                let angle = std::f64::consts::FRAC_PI_2 * i as f64 / n as f64;
                [
                    (r * (1. - angle.cos())) as f32,
                    (r * (1. - angle.sin())) as f32,
                    0.,
                ]
            }));
        }
        ring
    }

    // Independent wire and mesh resolutions. Project each outer point
    // onto the hole to triangulate the annular caps in matching sectors.
    fn packet(r: f64, n: usize, drilled: bool, nodal: bool) -> Mesh {
        let up = |[x, y, _]: Vertex| [x, y, 8.];
        let hole = |[x, y, _]: Vertex| {
            let (x, y) = (f64::from(x) - 20., f64::from(y) - 20.);
            let scale = 5. / x.hypot(y);
            [(20. + x * scale) as f32, (20. + y * scale) as f32, 0.]
        };
        let mut edges = vec![];
        let wire = profile(r, n + 2);
        for (i, &a) in wire.iter().enumerate() {
            let b = wire[(i + 1) % wire.len()];
            if i < 5 {
                edges.push([a, up(a)]);
            }
            edges.extend([[a, b], [up(a), up(b)]]);
            if drilled {
                let (p, q) = (hole(a), hole(b));
                edges.extend([[p, q], [up(p), up(q)]]);
            }
        }
        if drilled {
            let p = hole(wire[0]);
            edges.push([p, up(p)]);
        }

        let mut positions = vec![];
        let mut normals = vec![];
        let mut triangles = vec![];
        let mut faces = vec![];
        let mut emit = |id: usize, points: [Vertex; 3], normal: Vertex| {
            let tri = points.map(|p| {
                let mut normal = normal;
                if nodal && id == FILLET {
                    let r = r as f32;
                    normal = [(p[0] - r) / r, (p[1] - r) / r, 0.];
                }
                if nodal
                    && let Some(i) = positions
                        .iter()
                        .zip(&normals)
                        .position(|(&q, &m)| q == p && m == normal)
                {
                    return i as u32;
                }
                positions.push(p);
                normals.push(normal);
                (positions.len() - 1) as u32
            });
            triangles.push(tri);
            faces.push(id as u32);
        };
        let flat = |a: Vertex, b: Vertex| {
            let (x, y) = (b[1] - a[1], a[0] - b[0]);
            [x / x.hypot(y), y / x.hypot(y), 0.]
        };
        let ring = profile(r, n);
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let side = if i < 4 { i } else { FILLET };
            emit(side, [a, b, up(b)], flat(a, b));
            emit(side, [a, up(b), up(a)], flat(a, b));
            let p = if drilled { hole(a) } else { [20., 20., 0.] };
            emit(4, [b, a, p], [0., 0., -1.]);
            emit(5, [up(a), up(b), up(p)], [0., 0., 1.]);
            if drilled {
                let q = hole(b);
                emit(4, [b, p, q], [0., 0., -1.]);
                emit(5, [up(b), up(q), up(p)], [0., 0., 1.]);
                emit(BORE, [q, p, up(p)], flat(q, p));
                emit(BORE, [q, up(p), up(q)], flat(q, p));
            }
        }
        let mut mesh = Mesh::new(73, positions, normals, triangles, faces).unwrap();
        mesh.edges = edges;
        mesh
    }

    #[test]
    fn flat_strips_and_shared_tangent_nodes_preserve_only_saved_c() {
        for drilled in [false, true] {
            let map = stock(drilled);
            for (r, n, nodal) in [(0.1, 2, false), (3., 12, true), (4.25, 4, false)] {
                let mut mesh = packet(r, n, drilled, nodal);
                mesh.edges.reverse();
                for line in mesh.edges.iter_mut().step_by(2) {
                    line.reverse();
                }
                mesh.faces.reverse();
                mesh.triangles.reverse();
                for id in &mut mesh.faces {
                    *id = 90 - *id;
                }
                let scene = Scene::single(mesh);
                assert!(verify(&scene, &map, r));
                assert!(super::super::Picks::verify(&scene, &map).is_none());
            }
        }
    }

    #[test]
    fn minimum_radius_at_large_coordinates_keeps_analytic_normals() {
        let mut map = stock(false);
        map.lo = [900., -900., 0.];
        map.hi = [940., -860., 8.];
        let mut mesh = packet(0.1, 6, false, true);
        for p in mesh
            .positions
            .iter_mut()
            .chain(mesh.edges.iter_mut().flatten())
            .chain(&mut mesh.bounds)
        {
            p[0] += 900.;
            p[1] -= 900.;
        }
        assert!(verify(&Scene::single(mesh), &map, 0.1));
    }

    #[test]
    fn stale_radius_stock_and_bore_fail_even_with_unchanged_c() {
        let map = stock(true);
        let scene = Scene::single(packet(3., 6, true, true));
        assert!(verify(&scene, &map, 3.));
        for r in [0., 0.099, 2.9, 3.1, 1001., f64::NAN] {
            assert!(!verify(&scene, &map, r));
        }
        for change in 0..6 {
            let mut stale = map.clone();
            match change {
                0 => stale.hi[0] += 1.,
                1 => stale.bore.as_mut().unwrap().center[0] -= 0.25,
                2 => stale.bore.as_mut().unwrap().radius += 0.25,
                3 => stale.lineage.cut = None,
                4 => stale.lineage.corners[2] = "a".into(),
                _ => stale = stock(false),
            }
            assert!(!verify(&scene, &stale, 3.), "{change}");
        }
        assert!(!verify(
            &Scene::single(packet(3., 6, false, false)),
            &map,
            3.
        ));
        let mut body = scene.bodies()[0].clone();
        body.translation[1] = 1.;
        assert!(!verify(&Scene::new(vec![body]).unwrap(), &map, 3.));
    }

    #[test]
    fn correct_wires_cannot_authorize_square_beveled_or_stale_meshes() {
        let map = stock(false);
        let good = packet(3., 4, false, false);
        for (r, n) in [(0., 4), (3., 1), (2., 4)] {
            let mut wrong = packet(r, n, false, false);
            assert!(!verify(&Scene::single(wrong.clone()), &map, 3.));
            wrong.edges.clone_from(&good.edges);
            assert!(!verify(&Scene::single(wrong), &map, 3.));
        }
    }

    #[test]
    fn complete_incidence_and_outward_fillet_are_required() {
        let map = stock(true);
        let packet = packet(3., 6, true, false);
        let c = packet
            .edges
            .iter()
            .position(|line| *line == [[40., 40., 0.], [40., 40., 8.]])
            .unwrap();
        let face = |id| packet.faces.iter().position(|&f| f == id).unwrap();
        let arc = face(FILLET as u32);
        for change in 0..10 {
            let mut m = packet.clone();
            match change {
                0 => m.edges.push(m.edges[c]),
                1 => m.edges[c][1][2] = 7.,
                2 => {
                    m.edges.remove(c);
                }
                3 => m.faces[face(1)] = 2,
                4 => m.faces[arc] = 99,
                5 => {
                    m.triangles.remove(face(2));
                    m.faces.remove(face(2));
                }
                6 => m.normals[m.triangles[arc][0] as usize] = [-0.8, -0.6, 0.],
                7 => {
                    m.edges.remove(m.edges.len() - 2); // top bore chord
                }
                8 => {
                    m.edges.remove(m.edges.len() - 4); // top fillet chord
                }
                _ => {
                    for p in &mut m.positions {
                        if (0.01..3.).contains(&p[0]) && (0.01..3.).contains(&p[1]) {
                            p[0] += 0.01;
                        }
                    }
                }
            }
            assert!(!verify(&Scene::single(m), &map, 3.), "{change}");
        }
    }
}
