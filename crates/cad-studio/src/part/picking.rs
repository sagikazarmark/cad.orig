//! Packet-local evidence for a kernel-attested rectangular extrusion. The
//! caller guards the accepted job and displayed scene for the entire pick.
use cad_solid::{Bore, Member, SelectionMap};
use dioxus_viewport::prelude::{Body, Hit, InstanceId, Mesh, PartId, Pose, Projection, Scene};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
#[cfg_attr(not(target_arch = "wasm32"), path = "picking/fillet.rs")]
pub(crate) mod fillet;

// Axis and bound of the four sides in lineage order, then bottom and top.
const PLANES: [(usize, usize); 6] = [(1, 0), (0, 1), (1, 1), (0, 0), (2, 0), (2, 1)];
const BORE: usize = 6;

// At the sketch limit of 1000 mm a binary32 ulp is at most 2^-14 mm.
// Keep face and cap picks well clear of both mesh and hit rounding.
const BAND: f64 = 0.001;
const EDGE: f64 = 1.;

// OCCT splits shading vertices and can evaluate the same endpoint by
// different paths (including signed zero). Weld only on a 1e-8 mm grid,
// well below the minimum feature size. Do geometry arithmetic in f64.
type Point = [i64; 3];
type Loop = BTreeMap<Point, Point>;

fn key(p: [f32; 3]) -> Point {
    p.map(|x| (f64::from(x) * 1e8).round() as i64)
}

fn corners([lo, hi]: [Point; 2], z: i64) -> [Point; 4] {
    [
        [lo[0], lo[1], z],
        [hi[0], lo[1], z],
        [hi[0], hi[1], z],
        [lo[0], hi[1], z],
    ]
}

fn interior([lo, hi]: [Point; 2], p: Point) -> bool {
    (0..2).all(|i| lo[i] < p[i] && p[i] < hi[i]) && lo[2] <= p[2] && p[2] <= hi[2]
}

fn closed(mut lines: Loop) -> bool {
    let Some((&start, _)) = lines.first_key_value() else {
        return false;
    };
    let mut at = start;
    while let Some(next) = lines.remove(&at) {
        at = next;
    }
    at == start && lines.is_empty()
}

fn cross([a, b]: [f64; 2], [c, d]: [f64; 2]) -> f64 {
    a * d - b * c
}

fn radial(p: Point, bore: Bore) -> [f64; 2] {
    std::array::from_fn(|i| p[i] as f64 / 1e8 - bore.center[i])
}

fn on_bore(p: Point, bore: Bore) -> bool {
    let [x, y] = radial(p, bore);
    // The radius error cannot exceed the XY displacement. Allow for
    // binary32 storage on each axis, plus the weld grid and kernel noise.
    let error = rounding(p[0] as f64 / 1e8).hypot(rounding(p[1] as f64 / 1e8)) + 1e-7;
    (x.hypot(y) - bore.radius).abs() <= error
}

#[derive(Default)]
struct Rim {
    lines: Loop,
    crossings: usize,
}

impl Rim {
    // Orient independent chords counterclockwise. For the cap boundaries
    // the winding is already known. Require one turn about the bore center:
    // a closed star polygon can also visit each vertex exactly once.
    fn add(&mut self, a: Point, b: Point, bore: Bore, unordered: bool) -> bool {
        let (u, v) = (radial(a, bore), radial(b, bore));
        let (a, b, y0, y1) = match cross(u, v) {
            d if d > 0. => (a, b, u[1], v[1]),
            d if unordered && d < 0. => (b, a, v[1], u[1]),
            _ => return false,
        };
        if y0 <= 0. && y1 > 0. {
            self.crossings += 1;
        }
        self.lines.insert(a, b).is_none()
    }

    fn complete(self) -> bool {
        self.crossings == 1 && self.lines.len() >= 3 && closed(self.lines)
    }
}

fn surface(mesh: &Mesh, tri: [u32; 3], points: [Point; 3], bounds: [Point; 2]) -> Option<usize> {
    let normals = tri.map(|i| mesh.normals[i as usize]);
    for (role, &(axis, end)) in PLANES.iter().enumerate() {
        if points.iter().all(|p| p[axis] == bounds[end][axis]) {
            let u = (axis + 1) % 3;
            let v = (axis + 2) % 3;
            let [a, b, c] = points;
            let delta = |p: Point| [(p[u] - a[u]) as f64, (p[v] - a[v]) as f64];
            let sign = if end == 0 { -1. } else { 1. };
            return (sign * cross(delta(b), delta(c)) > 0.
                && normals.iter().all(|n| {
                    (f64::from(n[axis]) - sign).abs() < 1e-6
                        && n[u].abs() < 1e-6
                        && n[v].abs() < 1e-6
                }))
            .then_some(role);
        }
    }
    (points.iter().all(|&p| interior(bounds, p)) && normals.iter().all(|n| n[2].abs() < 1e-6))
        .then_some(BORE)
}

// The dedicated polylines are independent of the triangulation. Straight
// box edges have one segment each; the bore rims can use a different chord
// count from the mesh and the cylinder can have a vertical seam.
fn segments(mesh: &Mesh, bounds: [Point; 2], bore: Option<Bore>) -> bool {
    let [bottom, top] = bounds.map(|p| corners(bounds, p[2]));
    let mut expected = BTreeSet::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        for mut line in [
            [bottom[i], top[i]],
            [bottom[i], bottom[j]],
            [top[i], top[j]],
        ] {
            line.sort_unstable();
            expected.insert(line);
        }
    }
    let mut rims: [Rim; 2] = Default::default();
    let mut seam = None;
    for edge in &mesh.edges {
        let mut line = edge.map(key);
        line.sort_unstable();
        if expected.remove(&line) {
            continue;
        }
        let Some(bore) = bore else { return false };
        if !line
            .iter()
            .all(|&p| interior(bounds, p) && on_bore(p, bore))
        {
            return false;
        }
        let [a, b] = line;
        if a[2] == b[2] {
            let Some(end) = bounds.iter().position(|p| p[2] == a[2]) else {
                return false;
            };
            if !rims[end].add(a, b, bore, true) {
                return false;
            }
        } else if a[..2] != b[..2]
            || a[2] != bounds[0][2]
            || b[2] != bounds[1][2]
            || seam.replace(line).is_some()
        {
            return false;
        }
    }
    let anchored =
        seam.is_none_or(|[a, b]| rims[0].lines.contains_key(&a) && rims[1].lines.contains_key(&b));
    expected.is_empty() && anchored && (bore.is_none() || rims.into_iter().all(Rim::complete))
}

// Each packet face must form one edge-connected component. Follow only
// reverse uses on the same face, marking at enqueue time to bound the stack
// and total visits by the triangle budget, even on a malformed wall.
fn connected(faces: &[u32], neighbors: &[[usize; 3]]) -> bool {
    let mut seen = vec![false; faces.len()];
    let mut components = BTreeSet::new();
    let mut stack = Vec::new();
    for (i, &id) in faces.iter().enumerate() {
        if seen[i] {
            continue;
        }
        if !components.insert(id) {
            return false;
        }
        seen[i] = true;
        stack.push(i);
        while let Some(t) = stack.pop() {
            for j in neighbors[t] {
                if faces[j] == id && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
    }
    true
}

// A cylinder in this packet is tessellated as vertical strips. Each
// triangle must span exactly one chord shared by both cap rims. Merely
// testing the radii of the vertices would also admit a twisted tube.
fn wall_triangle(
    mut points: [Point; 3],
    mut normals: [[f32; 3]; 3],
    bore: Bore,
    rims: &[Rim; 2],
    bounds: [Point; 2],
) -> bool {
    for _ in 0..3 {
        let [a, b, c] = points;
        if a[..2] == b[..2] {
            if a[2] == b[2] || a[..2] == c[..2] {
                return false;
            }
            // Going up the first generator, then counterclockwise, gives
            // an inward normal. Reverse both directions for the other half.
            let (start, end) = if a[2] < b[2] { (a, c) } else { (c, a) };
            // A shift of just one vertex can produce the other diagonal,
            // with shading normals that still belong to a different chord.
            // Accept either flat strip normals or analytic nodal normals.
            let dx = (end[0] - start[0]) as f64;
            let dy = (end[1] - start[1]) as f64;
            let length = dx.hypot(dy);
            let flat = normals.iter().all(|&[x, y, _]| {
                (f64::from(x) + dy / length).hypot(f64::from(y) - dx / length) < 1e-5
            });
            if !flat
                && !points.into_iter().zip(normals).all(|(p, [nx, ny, _])| {
                    let [x, y] = radial(p, bore);
                    let error = rounding(p[0] as f64 / 1e8).hypot(rounding(p[1] as f64 / 1e8));
                    (x + f64::from(nx) * bore.radius).hypot(y + f64::from(ny) * bore.radius)
                        <= error + 1e-7 + 1e-6 * bore.radius
                })
            {
                return false;
            }
            return rims.iter().zip(bounds).all(|(rim, [_, _, z])| {
                rim.lines.get(&[start[0], start[1], z]) == Some(&[end[0], end[1], z])
            });
        }
        points.rotate_left(1);
        normals.rotate_left(1);
    }
    false
}

// Every directed triangle edge must occur once, with exactly one reverse.
// Within a planar group these cancel. With uniform outward winding and
// just the rectangular boundary left, triangles cover the side once,
// regardless of diagonal, subdivision, or vertex and face enumeration.
fn groups(mesh: &Mesh, bounds: [Point; 2], bore: Option<Bore>) -> Option<[u32; 4]> {
    let mut ids = [None; 7];
    let mut uses = BTreeMap::new();
    for (i, (&tri, &id)) in mesh.triangles.iter().zip(&mesh.faces).enumerate() {
        let points = tri.map(|i| key(mesh.positions[i as usize]));
        let role = surface(mesh, tri, points, bounds)?;
        if role == BORE {
            let circle = bore?;
            if !points.iter().all(|&p| on_bore(p, circle)) {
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
    if ids.iter().flatten().collect::<BTreeSet<_>>().len() != 6 + usize::from(bore.is_some()) {
        return None;
    }

    // One exterior loop per side, and one inner loop per cap for a cut.
    // The reverse uses prove incidence across both copies of a shared edge.
    let mut loops: [Loop; 4] = Default::default();
    let mut rims: [Rim; 2] = Default::default();
    let mut neighbors = vec![[0; 3]; mesh.triangles.len()];
    for (&[a, b], &(role, i, slot)) in &uses {
        let &(other, j, _) = uses.get(&[b, a])?;
        neighbors[i][slot] = j;
        if role == other {
            continue;
        }
        if role < 4 {
            if loops[role].insert(a, b).is_some() {
                return None;
            }
        } else if other == BORE {
            let (a, b) = if role == 4 { (a, b) } else { (b, a) };
            if !rims[role - 4].add(a, b, bore?, false) {
                return None;
            }
        }
    }
    if !connected(&mesh.faces, &neighbors) {
        return None;
    }
    if let Some(wall) = ids[BORE] {
        for (&tri, &id) in mesh.triangles.iter().zip(&mesh.faces) {
            if id == wall
                && !wall_triangle(
                    tri.map(|i| key(mesh.positions[i as usize])),
                    tri.map(|i| mesh.normals[i as usize]),
                    bore?,
                    &rims,
                    bounds,
                )
            {
                return None;
            }
        }
        if !rims.into_iter().all(Rim::complete) {
            return None;
        }
    }
    for end in bounds {
        let ring = corners(bounds, end[2]);
        for i in 0..4 {
            if !loops[i].contains_key(&ring[i]) || !loops[i].contains_key(&ring[(i + 1) % 4]) {
                return None;
            }
        }
    }
    loops
        .into_iter()
        .all(closed)
        .then_some([ids[0]?, ids[1]?, ids[2]?, ids[3]?])
}

#[derive(Clone)]
pub(super) struct Picks {
    mesh: Arc<Mesh>,
    faces: [u32; 4],
    map: SelectionMap,
}

impl Picks {
    pub(super) fn verify(scene: &Scene, map: &SelectionMap) -> Option<Self> {
        let [body] = scene.bodies() else {
            return None;
        };
        // Scene construction already validates packet lengths, indices,
        // finite positions, bounds and winding relative to vertex normals.
        let mesh = &body.mesh;
        if !body.visible
            || body.instance != InstanceId(0)
            || body.part != PartId(0)
            || body.translation != [0.; 3]
            || body.rotation != Body::IDENTITY
            || mesh.parts.is_some()
            || mesh.triangles.len() > 16_384
            || mesh.edges.len() > 16_384
        {
            return None;
        }
        for names in [&map.lineage.corners, &map.lineage.sides] {
            if names.iter().any(String::is_empty)
                || names.iter().collect::<BTreeSet<_>>().len() != 4
            {
                return None;
            }
        }
        for i in 0..3 {
            if map.hi[i] - map.lo[i] <= 2. * BAND {
                return None;
            }
            for (p, q) in mesh.bounds.iter().zip([map.lo, map.hi]) {
                if !q[i].is_finite()
                    || q[i].abs() > 1000.
                    || (f64::from(p[i]) - q[i]).abs() > rounding(q[i])
                {
                    return None;
                }
            }
        }
        let bounds = mesh.bounds.map(key);
        if map.lineage.cut.is_some() != map.bore.is_some() {
            return None;
        }
        if let Some(bore) = map.bore
            && !(bore.radius > 0.
                && (0..2).all(|i| {
                    map.lo[i] < bore.center[i] - bore.radius
                        && bore.center[i] + bore.radius < map.hi[i]
                }))
        {
            return None;
        }
        if !segments(mesh, bounds, map.bore) {
            return None;
        }
        Some(Self {
            mesh: mesh.clone(),
            faces: groups(mesh, bounds, map.bore)?,
            map: map.clone(),
        })
    }

    pub(super) fn resolve_visible(
        &self,
        hit: &Hit,
        edge: bool,
        (pose, projection): (Pose, Projection),
    ) -> Option<Member> {
        let member = self.resolve(hit, edge)?;
        let side = self.faces.iter().position(|&id| id == hit.face.0)?;
        let (axis, end) = PLANES[side];
        // Each selectable side supports the entire solid. It is an entry
        // surface iff the orthographic ray points in, or the perspective
        // eye lies outside its half-space. A missed diagonal on the near
        // side must never let a far-side hit create a reference. Neither
        // the eye nor the orthographic direction depends on aspect ratio.
        let camera = pose.frame(self.mesh.bounds, 1., projection);
        let outward = if end == 0 { -1. } else { 1. };
        let facing = match projection {
            Projection::Orthographic => camera.light_vector([0., 0., 1.])[axis],
            Projection::Perspective => camera.eye[axis] - self.mesh.bounds[end][axis],
        };
        if !facing.is_finite() || outward * facing <= 0. {
            return None;
        }
        if edge {
            // Even the farthest point that could round to this hit must
            // be within the band of the chosen edge in both frames.
            let u = 1 - axis;
            let x = f64::from(hit.position[u]);
            let [lo, hi] = self.mesh.bounds.map(|p| f64::from(p[u]));
            let distance = (x - lo.min(self.map.lo[u])).min(hi.max(self.map.hi[u]) - x);
            if distance + rounding(x) > EDGE {
                return None;
            }
        }
        Some(member)
    }

    fn resolve(&self, hit: &Hit, edge: bool) -> Option<Member> {
        let t = hit.triangle as usize;
        if hit.revision != self.mesh.revision
            || hit.part != PartId(0)
            || hit.instance != InstanceId(0)
            || !hit.distance.is_finite()
            || hit.distance <= 0.
            || !hit.position.iter().all(|x| x.is_finite())
            || self.mesh.faces.get(t) != Some(&hit.face.0)
        {
            return None;
        }
        let side = self.faces.iter().position(|&id| id == hit.face.0)?;
        let (axis, end) = PLANES[side];
        let u = 1 - axis;
        let p = hit.position.map(f64::from);
        let [lo, hi] = self.mesh.bounds;
        // A rounded hit and a rounded endpoint can move in opposite
        // directions. Require clearance in both coordinate systems, with
        // room for both errors even across a change in binary32 spacing.
        let clearance = |i: usize| {
            let (low, high) = (f64::from(lo[i]), f64::from(hi[i]));
            [
                p[i] - low.max(self.map.lo[i]) - rounding(p[i]) - rounding(low),
                high.min(self.map.hi[i]) - p[i] - rounding(p[i]) - rounding(high),
            ]
        };
        if (p[axis] - f64::from(self.mesh.bounds[end][axis])).abs() > 1e-8
            || !(lo[u]..=hi[u]).contains(&hit.position[u])
            || clearance(2).into_iter().any(|d| d <= BAND)
        {
            return None;
        }
        let tri = self.mesh.triangles[t].map(|i| self.mesh.positions[i as usize].map(f64::from));
        if !contains(tri, p, u) {
            return None;
        }
        let [left, right] = clearance(u);
        if !edge {
            return (left > BAND && right > BAND)
                .then(|| Member::Face(self.map.lineage.sides[side].clone()));
        }
        // The chosen edge includes the 1 mm limit in both systems. The
        // competing edge must be unambiguously beyond that limit.
        let mut near = [
            p[u] - f64::from(lo[u]).min(self.map.lo[u]) <= EDGE && right > EDGE,
            f64::from(hi[u]).max(self.map.hi[u]) - p[u] <= EDGE && left > EDGE,
        ];
        // Sides 2 and 3 run from high to low.
        if side >= 2 {
            near.reverse();
        }
        let corner = match near {
            [true, false] => side,
            [false, true] => (side + 1) % 4,
            _ => return None,
        };
        Some(Member::Edge(self.map.lineage.corners[corner].clone()))
    }
}

// The viewport intersects in f64, then rounds the position once to f32.
// Include a small absolute allowance for cancellation near the origin.
fn rounding(x: f64) -> f64 {
    x.abs() * f64::from(f32::EPSILON) * 0.5 + 1e-9
}

fn contains([a, b, c]: [[f64; 3]; 3], p: [f64; 3], u: usize) -> bool {
    let winding = cross([b[u] - a[u], b[2] - a[2]], [c[u] - a[u], c[2] - a[2]]);
    if winding == 0. {
        return false;
    }
    for [x, y] in [[a, b], [b, c], [c, a]] {
        let du = y[u] - x[u];
        let dz = y[2] - x[2];
        let area = cross([du, dz], [p[u] - x[u], p[2] - x[2]]);
        let error = du.abs() * rounding(p[2]) + dz.abs() * rounding(p[u]);
        if area * winding.signum() < -error {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_solid::{Bore, Lineage, Normal, ThroughCut};
    use dioxus_viewport::prelude::{FaceId, Orientation};

    fn stock(width: f64) -> SelectionMap {
        SelectionMap {
            operand_scale: Default::default(),
            lo: [0.; 3],
            hi: [width, 40., 8.],
            bore: None,
            lineage: Lineage {
                extrusion: "plate".into(),
                sketch: "outline".into(),
                profile: "rectangle".into(),
                sides: ["south", "east", "north", "west"].map(String::from),
                corners: ["a", "b", "c", "d"].map(String::from),
                cut: None,
            },
        }
    }

    // Independent triangles with split shading vertices, as at hard edges
    // in the worker packet. With a bore, subdivide even the flat sides.
    fn packet(map: &SelectionMap, divisions: usize) -> Mesh {
        let [x, y, z] = map.lo.map(|v| v as f32);
        let [w, h, top] = map.hi.map(|v| v as f32);
        let base = [[x, y, z], [w, y, z], [w, h, z], [x, h, z]];
        let up = |[a, b, _]: [f32; 3]| [a, b, top];
        let mut edges = vec![];
        let mut triangles = vec![];
        let mut quad = |id: u32, [a, b, c, d]: [[f32; 3]; 4]| {
            triangles.extend([(id, [a, b, c]), (id, [a, c, d])]);
        };
        let ring = |i: usize, n: usize| {
            let t = (i % (4 * n)) as f32 / (4 * n) as f32 - 0.375;
            let (sin, cos) = (t * std::f32::consts::TAU).sin_cos();
            [20. + 5. * cos, 20. + 5. * sin, z]
        };
        for i in 0..4 {
            let a = base[i];
            let b = base[(i + 1) % 4];
            edges.extend([[a, b], [up(a), up(b)], [a, up(a)]]);
            let at = |j: usize| {
                let f = j as f32 / divisions as f32;
                std::array::from_fn(|k| a[k] + f * (b[k] - a[k]))
            };
            for j in 0..divisions {
                let (p, q) = (at(j), at(j + 1));
                quad(i as u32, [p, q, up(q), up(p)]);
                if map.lineage.cut.is_some() {
                    let k = i * divisions + j;
                    let (r, s) = (ring(k, divisions), ring(k + 1, divisions));
                    quad(4, [q, p, r, s]);
                    quad(5, [up(p), up(q), up(s), up(r)]);
                    quad(6, [s, r, up(r), up(s)]);
                }
            }
        }
        if map.lineage.cut.is_some() {
            for i in 0..12 {
                let (a, b) = (ring(i, 3), ring(i + 1, 3));
                edges.extend([[a, b], [up(a), up(b)]]);
            }
            edges.push([ring(0, 3), up(ring(0, 3))]);
        } else {
            quad(4, [base[0], base[3], base[2], base[1]]);
            quad(5, base.map(up));
        }
        let mut positions = vec![];
        let mut normals = vec![];
        let mut indices = vec![];
        let mut faces = vec![];
        for (face, [a, b, c]) in triangles {
            let n = [0usize, 1, 2].map(|i| {
                let j = (i + 1) % 3;
                let k = (i + 2) % 3;
                (b[j] - a[j]) * (c[k] - a[k]) - (c[j] - a[j]) * (b[k] - a[k])
            });
            let len = n.iter().map(|x| x * x).sum::<f32>().sqrt();
            let i = positions.len() as u32;
            positions.extend([a, b, c]);
            normals.extend([n.map(|x| x / len); 3]);
            indices.push([i, i + 1, i + 2]);
            faces.push(face);
        }
        let mut mesh = Mesh::new(73, positions, normals, indices, faces).unwrap();
        mesh.edges = edges;
        mesh
    }

    fn hit(mesh: &Mesh, t: usize, position: [f32; 3]) -> Hit {
        Hit {
            revision: mesh.revision,
            instance: InstanceId(0),
            part: PartId(0),
            triangle: t as u32,
            face: FaceId(mesh.faces[t]),
            distance: 100.,
            position,
        }
    }

    #[test]
    fn shared_edges_and_diagonal_ties_survive_reordering_and_resize() {
        for width in [40., 80., 100.] {
            let map = stock(width);
            let w = width as f32;
            let corners = [[0., 0., 4.], [w, 0., 4.], [w, 40., 4.], [0., 40., 4.]];
            for reverse in [false, true] {
                let mut m = packet(&map, 1);
                if reverse {
                    m.edges.reverse();
                    for line in &mut m.edges {
                        line.reverse();
                    }
                    m.positions.reverse();
                    m.normals.reverse();
                    m.faces.reverse();
                    for f in &mut m.faces {
                        *f = 200 - *f;
                    }
                    m.triangles.reverse();
                    for tri in &mut m.triangles {
                        tri.rotate_left(1);
                        for k in tri {
                            *k = m.positions.len() as u32 - 1 - *k;
                        }
                    }
                }
                let picks = Picks::verify(&Scene::single(m.clone()), &map).unwrap();
                let at = |i: usize, p| hit(&m, if reverse { 11 - i } else { i }, p);
                for i in 0..4 {
                    let j = (i + 1) % 4;
                    let mid = std::array::from_fn(|k| (corners[i][k] + corners[j][k]) / 2.);
                    for (t, corner) in [(2 * i, j), (2 * i + 1, i)] {
                        let end = at(t, corners[corner]);
                        assert_eq!(
                            picks.resolve(&end, true),
                            Some(Member::Edge(map.lineage.corners[corner].clone()))
                        );
                        assert_eq!(picks.resolve(&end, false), None);
                        assert_eq!(
                            picks.resolve(&at(t, mid), false),
                            Some(Member::Face(map.lineage.sides[i].clone()))
                        );
                        assert_eq!(picks.resolve(&at(t, mid), true), None);
                    }
                }
            }
        }
    }

    fn drilled() -> SelectionMap {
        let mut map = stock(40.);
        map.bore = Some(Bore {
            center: [20., 20.],
            radius: 5.,
        });
        map.lineage.cut = Some(ThroughCut {
            feature: "pocket".into(),
            sketch: "bore".into(),
            profile: "tool".into(),
            circle: "circle".into(),
            center: "origin".into(),
            direction: Normal::Positive,
        });
        map
    }

    #[test]
    fn coarse_and_fine_through_cut_never_offer_caps_or_wall() {
        let map = drilled();
        for n in [2, 32] {
            let m = packet(&map, n);
            let scene = Scene::single(m.clone());
            assert!(Picks::verify(&scene, &stock(40.)).is_none());
            let picks = Picks::verify(&scene, &map).unwrap();
            for projection in [Projection::Orthographic, Projection::Perspective] {
                let camera = Pose::oriented(Orientation::Front).view(&scene, 1., projection);
                let center = scene.pick(&camera, 0.5, 0.5).unwrap();
                assert_eq!(
                    picks.resolve(&center, false),
                    Some(Member::Face("south".into()))
                );
            }
            for (i, &id) in m.faces.iter().enumerate() {
                let [a, b, c] = m.triangles[i].map(|k| m.positions[k as usize]);
                let pos = std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.);
                let h = hit(&m, i, pos);
                assert_eq!(picks.resolve(&h, false).is_some(), id < 4);
                if id >= 4 {
                    assert_eq!(picks.resolve(&h, true), None);
                }
            }
        }
        assert!(Picks::verify(&Scene::single(packet(&stock(40.), 1)), &map).is_none());
    }

    #[test]
    fn identical_stock_cannot_hide_a_stale_or_missing_bore() {
        let map = drilled();
        let scene = Scene::single(packet(&map, 2));
        for change in 0..4 {
            let mut stale = map.clone();
            match change {
                0 => stale.bore.as_mut().unwrap().center[1] += 0.1,
                1 => stale.bore.as_mut().unwrap().radius -= 0.1,
                2 => stale.bore = None,
                _ => stale.bore.as_mut().unwrap().radius = f64::NAN,
            }
            assert!(Picks::verify(&scene, &stale).is_none(), "{change}");
        }
        let mut plain = stock(40.);
        plain.bore = map.bore;
        assert!(Picks::verify(&Scene::single(packet(&plain, 1)), &plain).is_none());
    }

    #[test]
    fn shifted_mesh_rims_cannot_borrow_valid_polylines() {
        let map = drilled();
        let mut m = packet(&map, 2);
        for p in &mut m.positions {
            if (14.0..26.0).contains(&p[0]) && (14.0..26.0).contains(&p[1]) {
                p[0] += 0.25;
            }
        }
        assert!(Picks::verify(&Scene::single(m), &map).is_none());
    }

    #[test]
    fn translated_bore_allows_binary32_rounding_of_mesh_and_polylines() {
        let mut map = drilled();
        let mut m = packet(&map, 2);
        for p in m
            .positions
            .iter_mut()
            .chain(m.edges.iter_mut().flatten())
            .chain(&mut m.bounds)
        {
            p[0] += 900.;
            p[1] -= 900.;
        }
        map.lo = [900., -900., 0.];
        map.hi = [940., -860., 8.];
        map.bore.as_mut().unwrap().center = [920., -880.];
        assert!(Picks::verify(&Scene::single(m), &map).is_some());
    }

    #[test]
    fn twisted_wall_cannot_borrow_intact_rims() {
        let map = drilled();
        let m = packet(&map, 32);
        let wall: Vec<_> = m
            .triangles
            .iter()
            .zip(&m.faces)
            .filter_map(|(&tri, &id)| (id == 6).then_some(tri))
            .collect();
        let (pairs, remainder) = wall.as_chunks::<2>();
        assert!(remainder.is_empty());
        let ring: Vec<_> = pairs
            .iter()
            .map(|pair| m.positions[pair[0][2] as usize])
            .collect();
        assert_eq!(ring.len(), 128);
        for offset in [24, 1] {
            let mut twisted = m.clone();
            for (i, pair) in pairs.iter().enumerate() {
                for j in [pair[0][2], pair[1][1]] {
                    twisted.positions[j as usize] = ring[(i + offset) % ring.len()];
                }
                twisted.positions[pair[1][2] as usize] = ring[(i + offset + 1) % ring.len()];
            }
            // Still valid as a viewport mesh, with the original normals.
            Mesh::new(
                73,
                twisted.positions.clone(),
                twisted.normals.clone(),
                twisted.triangles.clone(),
                twisted.faces.clone(),
            )
            .unwrap();
            assert!(
                Picks::verify(&Scene::single(twisted), &map).is_none(),
                "{offset}"
            );
        }
    }

    #[test]
    fn disconnected_double_sided_triangle_is_not_part_of_the_bore() {
        let map = drilled();
        let mut m = packet(&map, 2);
        // Even all three endpoints lie on the expected cylinder.
        let [a, b, c] = [[20., 15., 2.], [20., 25., 2.], [20., 15., 6.]];
        for (points, normal) in [([a, b, c], 1.), ([a, c, b], -1.)] {
            let i = m.positions.len() as u32;
            m.positions.extend(points);
            m.normals.extend([[normal, 0., 0.]; 3]);
            m.triangles.push([i, i + 1, i + 2]);
            m.faces.push(6);
        }
        assert!(Picks::verify(&Scene::single(m), &map).is_none());
    }

    #[test]
    fn cut_requires_two_intact_rims_with_an_optional_seam() {
        let map = drilled();
        let mut m = packet(&map, 2);
        let seam = m.edges.pop().unwrap();
        m.edges.reverse();
        for line in m.edges.iter_mut().step_by(2) {
            line.reverse();
        }
        assert!(Picks::verify(&Scene::single(m.clone()), &map).is_some());
        // The fixture now starts with 24 alternating top/bottom chords.
        for change in 0..8 {
            let mut bad = m.clone();
            match change {
                0 => {
                    bad.edges.drain(..24);
                }
                1 => {
                    bad.edges.remove(0);
                }
                2 => bad.edges.push(bad.edges[1]),
                3 => bad.edges.push([[19., 20., 2.], [21., 20., 5.]]),
                4 => bad.edges.extend([seam, seam]),
                5 => bad.edges.push([[20., 20., 0.], [20., 20., 8.]]),
                6 => {
                    // Closed and connected, but displaced from the mesh.
                    for p in bad.edges[..24].iter_mut().flatten() {
                        p[0] += 1.;
                    }
                }
                _ => {
                    // Reconnect two nonadjacent chords across the hole.
                    let (first, rest) = bad.edges.split_at_mut(4);
                    std::mem::swap(&mut first[0][0], &mut rest[0][1]);
                }
            }
            assert!(
                Picks::verify(&Scene::single(bad), &map).is_none(),
                "{change}"
            );
        }
    }

    #[test]
    fn missed_diagonal_must_not_select_opposite_side() {
        let mut map = stock(8.);
        map.hi[1] = 7.;
        let mut m = packet(&map, 1);
        m.triangles[0].rotate_left(1);
        m.triangles[1].rotate_left(2);
        let scene = Scene::single(m);
        let picks = Picks::verify(&scene, &map).unwrap();
        let view = (
            Pose::oriented(Orientation::Isometric),
            Projection::Orthographic,
        );
        let camera = view.0.view(&scene, 1., view.1);
        // Both strict barycentric sums at the front diagonal can exceed
        // one by a single ulp. Never substitute the opposite edge or face.
        let hit = scene.pick(&camera, 0.5, 0.5).unwrap();
        assert_eq!(hit.face, FaceId(2));
        assert_eq!(picks.resolve(&hit, true), Some(Member::Edge("d".into())));
        assert_eq!(
            picks.resolve(&hit, false),
            Some(Member::Face("north".into()))
        );
        for edge in [true, false] {
            assert_eq!(picks.resolve_visible(&hit, edge, view), None);
        }
    }

    #[test]
    fn perspective_hit_rounding_toward_capture_band_is_ambiguous() {
        let mut map = stock(908.);
        map.lo[0] = 900.;
        map.hi[1] = 7.;
        map.hi[2] = 7.4221;
        let scene = Scene::single(packet(&map, 1));
        let picks = Picks::verify(&scene, &map).unwrap();
        let view = (Pose::oriented(Orientation::Front), Projection::Perspective);
        let camera = view.0.view(&scene, 1., view.1);
        let hit = scene.pick(&camera, 0.25, 0.5).unwrap();
        assert_eq!(hit.position[0], 901.);
        assert_eq!(picks.resolve_visible(&hit, true, view), None);
        assert_eq!(
            picks.resolve_visible(&hit, false, view),
            Some(Member::Face("south".into()))
        );
        let closer = scene.pick(&camera, 0.24, 0.5).unwrap();
        assert_eq!(
            picks.resolve_visible(&closer, true, view),
            Some(Member::Edge("a".into()))
        );
        let rear = Pose::from_direction([0, 1, 0]).unwrap();
        assert_eq!(picks.resolve_visible(&closer, true, (rear, view.1)), None);
        // A panned perspective eye can see the right side even with
        // the front orientation. Parallel rays are tangent to that side.
        let mut panned = view.0;
        panned.pan[0] = 0.5;
        let camera = panned.view(&scene, 1., view.1);
        let east = scene.pick(&camera, 0.32, 0.5).unwrap();
        assert_eq!(east.face, FaceId(1));
        assert_eq!(
            picks.resolve_visible(&east, false, (panned, view.1)),
            Some(Member::Face("east".into()))
        );
        assert_eq!(
            picks.resolve_visible(&east, false, (panned, Projection::Orthographic)),
            None
        );
    }

    #[test]
    fn front_center_across_a_binary32_spacing_change_is_ambiguous() {
        let mut map = stock(513.02);
        map.lo[0] = 511.02;
        let scene = Scene::single(packet(&map, 1));
        let picks = Picks::verify(&scene, &map).unwrap();
        for projection in [Projection::Orthographic, Projection::Perspective] {
            let camera = Pose::oriented(Orientation::Front).view(&scene, 1., projection);
            let h = scene.pick(&camera, 0.5, 0.5).unwrap();
            assert_eq!(h.position[0], 512.02_f32);
            assert_eq!(picks.resolve(&h, false), Some(Member::Face("south".into())));
            assert_eq!(picks.resolve(&h, true), None);
        }
    }

    #[test]
    fn competing_edge_must_be_clear_of_both_rounding_errors() {
        let mut map = stock(901.75);
        map.lo[0] = 900.25;
        let m = packet(&map, 1);
        let picks = Picks::verify(&Scene::single(m.clone()), &map).unwrap();
        let at = |x| hit(&m, 1, [x, 0., 4.]);
        assert_eq!(picks.resolve(&at(900.75_f32.next_down()), true), None);
        assert_eq!(
            picks.resolve(&at(900.74), true),
            Some(Member::Edge("a".into()))
        );
    }

    #[test]
    fn displayed_cap_band_excludes_both_pick_modes() {
        let mut map = stock(40.);
        map.hi[2] = 100.002;
        let m = packet(&map, 1);
        let picks = Picks::verify(&Scene::single(m.clone()), &map).unwrap();
        let at = |z| hit(&m, 1, [0.5, 0., z]);
        let h = at(100.001);
        let z = f64::from(h.position[2]);
        assert!(map.hi[2] - z > BAND && f64::from(m.bounds[1][2]) - z <= BAND);
        for edge in [false, true] {
            assert!(picks.resolve(&at(100.), edge).is_some());
            assert_eq!(picks.resolve(&h, edge), None);
        }
    }

    #[test]
    fn translated_narrow_and_overlapping_bands() {
        let mut map = stock(1.5);
        map.lo = [-999.1, 900.3, 0.];
        map.hi = [-997.6, 940.3, 8.];
        let m = packet(&map, 1);
        let picks = Picks::verify(&Scene::single(m.clone()), &map).unwrap();
        let at = |dx: f32, z| hit(&m, 1, [-999.1 + dx, 900.3, z]);
        assert_eq!(
            picks.resolve(&at(0.25, 4.), true),
            Some(Member::Edge("a".into()))
        );
        for dx in [0.6, 0.75, 0.85] {
            assert_eq!(picks.resolve(&at(dx, 6.), true), None);
            assert_eq!(
                picks.resolve(&at(dx, 6.), false),
                Some(Member::Face("south".into()))
            );
        }
        assert_eq!(picks.resolve(&at(0.0005, 4.), false), None);
        for z in [0., 0.0005, 7.9995, 8.] {
            for edge in [false, true] {
                assert_eq!(picks.resolve(&at(0., z), edge), None);
            }
        }
        map.hi[0] = -997.1;
        let m = packet(&map, 1);
        let picks = Picks::verify(&Scene::single(m.clone()), &map).unwrap();
        assert_eq!(picks.resolve(&hit(&m, 1, [-998.1, 900.3, 4.]), true), None);

        map.hi[0] = -999.;
        let m = packet(&map, 1);
        let picks = Picks::verify(&Scene::single(m.clone()), &map).unwrap();
        let h = hit(&m, 1, [-999.06, 900.3, 4.]);
        assert_eq!(picks.resolve(&h, true), None);
        assert_eq!(picks.resolve(&h, false), Some(Member::Face("south".into())));
    }

    #[test]
    fn stale_malformed_and_wrong_triangle_hits() {
        let map = stock(80.);
        let m = packet(&map, 1);
        let picks = Picks::verify(&Scene::single(m.clone()), &map).unwrap();
        let h = hit(&m, 1, [1., 0., 4.]);
        assert_eq!(picks.resolve(&h, true), Some(Member::Edge("a".into())));
        assert_eq!(picks.resolve(&hit(&m, 1, [1.01, 0., 4.]), true), None);
        for bad in [
            Hit { revision: 72, ..h },
            Hit {
                face: FaceId(1),
                ..h
            },
            Hit { triangle: 0, ..h },
            Hit {
                triangle: u32::MAX,
                ..h
            },
            Hit {
                instance: InstanceId(1),
                ..h
            },
            Hit {
                part: PartId(1),
                ..h
            },
            Hit { distance: -1., ..h },
            Hit {
                distance: f32::NAN,
                ..h
            },
            Hit {
                distance: f32::INFINITY,
                ..h
            },
            hit(&m, 1, [f32::NAN, 0., 4.]),
            hit(&m, 1, [1., f32::INFINITY, 4.]),
            hit(&m, 1, [1., 0., f32::NAN]),
            hit(&m, 1, [1., 0.01, 4.]),
            hit(&m, 1, [-0.01, 0., 4.]),
            hit(&m, 1, [1., 0., 8.01]),
            hit(&m, 0, [1., 0., 0.0005]),
            hit(&m, 1, [1., 0., 7.9995]),
        ] {
            assert_eq!(picks.resolve(&bad, true), None, "{bad:?}");
            assert_eq!(picks.resolve(&bad, false), None, "{bad:?}");
        }
    }

    #[test]
    fn damaged_groups_boundaries_and_edges_disable_the_whole_map() {
        let map = stock(80.);
        for change in 0..11 {
            let mut m = packet(&map, 1);
            match change {
                0 => m.faces[1] = 81,
                1 => m.faces[2..4].fill(0),
                2 => m.faces[8..10].fill(0),
                3 => m.triangles[0] = m.triangles[1],
                4 => {
                    m.triangles.remove(1);
                    m.faces.remove(1);
                }
                5 => {
                    m.triangles[0].reverse();
                    m.normals[..3].fill([0., 1., 0.]);
                }
                6 => m.edges.push(m.edges[2]),
                7 => m.edges[2][1][2] = 7.,
                8 => m.positions[2][2] = 7.,
                9 => m.normals[1] = [0.6, -0.8, 0.],
                _ => m.edges.clear(),
            }
            assert!(Picks::verify(&Scene::single(m), &map).is_none(), "{change}");
        }
        let scene = Scene::single(packet(&map, 1));
        assert!(Picks::verify(&scene, &stock(100.)).is_none());
        for change in 0..6 {
            let mut b = scene.bodies()[0].clone();
            let mut bodies = vec![];
            match change {
                0 => b.instance = InstanceId(1),
                1 => b.part = PartId(1),
                2 => b.translation = [1., 0., 0.],
                3 => b.rotation = [[0., 1., 0.], [-1., 0., 0.], [0., 0., 1.]],
                4 => b.visible = false,
                _ => {
                    bodies.push(b.clone());
                    b.instance = InstanceId(1);
                }
            }
            bodies.push(b);
            if let Ok(other) = Scene::new(bodies) {
                assert!(Picks::verify(&other, &map).is_none());
            }
        }
    }
}
