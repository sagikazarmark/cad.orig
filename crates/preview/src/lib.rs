//! Right handed, millimetres, Z up. Face and part keys are revision-local.
use glam::{Mat4, Vec3, vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Packet {
    pub revision: u32,
    pub units: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub faces: Vec<u32>,
    pub parts: Option<Vec<u32>>,
    pub bounds: [[f32; 3]; 2],
}
fn bounds(p: &[[f32; 3]]) -> [[f32; 3]; 2] {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = -lo;
    for &v in p {
        lo = lo.min(v.into());
        hi = hi.max(v.into());
    }
    [lo.into(), hi.into()]
}
impl Packet {
    pub fn new(
        revision: u32,
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        triangles: Vec<[u32; 3]>,
        faces: Vec<u32>,
    ) -> Result<Self, String> {
        let p = Self {
            revision,
            units: "mm".into(),
            bounds: bounds(&positions),
            positions,
            normals,
            triangles,
            faces,
            parts: None,
        };
        p.validate()?;
        Ok(p)
    }
    pub fn validate(&self) -> Result<(), String> {
        let n = self.triangles.len();
        if self.units != "mm"
            || n == 0
            || self.faces.len() != n
            || self.parts.as_ref().is_some_and(|p| p.len() != n)
            || self.positions.len() != self.normals.len()
            || self.positions.iter().flatten().any(|v| !v.is_finite())
            || self
                .normals
                .iter()
                .any(|&v| !(0.99..1.01).contains(&Vec3::from(v).length()))
            || self.bounds != bounds(&self.positions)
        {
            return Err("invalid packet dimensions, units, bounds or normals".into());
        }
        for &t in &self.triangles {
            if t.iter().any(|&i| i as usize >= self.positions.len()) {
                return Err("index out of range".into());
            }
            let [a, b, c] = self.vertices(t);
            let normal = (b - a).cross(c - a);
            if !normal.is_finite()
                || t.iter()
                    .any(|&i| normal.dot(self.normals[i as usize].into()) <= 0.)
            {
                return Err("degenerate triangle or reversed winding".into());
            }
        }
        Ok(())
    }
    fn vertices(&self, t: [u32; 3]) -> [Vec3; 3] {
        t.map(|i| self.positions[i as usize].into())
    }
    pub fn encode(&self) -> Vec<u8> {
        bincode::serialize(self).unwrap()
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let m: Self = bincode::deserialize(bytes).map_err(|e| e.to_string())?;
        m.validate()?;
        Ok(m)
    }
    pub fn pick(&self, o: [f32; 3], d: [f32; 3]) -> Option<u32> {
        let d = Vec3::from(d);
        let mut nearest = f32::INFINITY;
        let mut key = None;
        for (&t, &face) in self.triangles.iter().zip(&self.faces) {
            let [a, b, c] = self.vertices(t);
            let e = b - a;
            let f = c - a;
            let h = d.cross(f);
            let det = e.dot(h);
            if det.abs() < 1e-8 {
                continue;
            }
            let s = Vec3::from(o) - a;
            let u = s.dot(h) / det;
            let q = s.cross(e);
            let v = d.dot(q) / det;
            let z = f.dot(q) / det;
            if u >= 0. && v >= 0. && u + v <= 1. && z >= 0. && z < nearest {
                nearest = z;
                key = Some(face)
            }
        }
        key
    }
    // Expand at face boundaries for identical, deterministic vertex lighting and highlight.
    pub fn shaded(&self, selected: Option<u32>) -> Vec<[f32; 6]> {
        let mut out = Vec::with_capacity(3 * self.faces.len());
        let light = vec3(-0.4, -0.5, 0.8).normalize();
        for (&t, &face) in self.triangles.iter().zip(&self.faces) {
            for i in t {
                let [x, y, z] = self.positions[i as usize];
                let k = 0.46 + 0.54 * light.dot(self.normals[i as usize].into()).max(0.);
                let [r, g, b] = if selected == Some(face) {
                    [1., 0.59, 0.14]
                } else {
                    [0.19 * k, 0.78 * k, 0.85 * k]
                };
                out.push([x, y, z, r, g, b]);
            }
        }
        out
    }
    pub fn stress(&self) -> Self {
        let side = (100000. / self.faces.len() as f32).sqrt().ceil() as u32;
        let mut m = self.clone();
        let stride = 1 + self.faces.iter().max().unwrap();
        for i in 1..side * side {
            let offset = m.positions.len() as u32;
            m.positions.extend(self.positions.iter().map(|&[x, y, z]| {
                [
                    x + (i % side) as f32 * 140.,
                    y + (i / side) as f32 * 140.,
                    z,
                ]
            }));
            m.normals.extend(&self.normals);
            m.triangles
                .extend(self.triangles.iter().map(|t| t.map(|j| j + offset)));
            m.faces.extend(self.faces.iter().map(|f| f + i * stride));
        }
        m.parts = None;
        m.bounds = bounds(&m.positions);
        m
    }
    pub fn fixed() -> Self {
        let mut p = vec![];
        let mut n = vec![];
        let mut t = vec![];
        let mut keys = vec![];
        // Tapered block with an asymmetric sloping roof. Bottom, roof, front, right, back, left.
        let corners = [
            [0., 0., 0.],
            [90., 0., 0.],
            [90., 60., 0.],
            [0., 60., 0.],
            [0., 0., 14.],
            [90., 0., 38.],
            [90., 60., 38.],
            [0., 60., 14.],
        ];
        for (k, ids) in [
            [0, 3, 2, 1],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [1, 2, 6, 5],
            [2, 3, 7, 6],
            [3, 0, 4, 7],
        ]
        .into_iter()
        .enumerate()
        {
            let [a, b, c, _] = ids.map(|i| Vec3::from(corners[i]));
            let i = p.len() as u32;
            n.extend([(b - a).cross(c - a).normalize().to_array(); 4]);
            p.extend(ids.map(|i| corners[i]));
            t.extend([[i, i + 1, i + 2], [i, i + 2, i + 3]]);
            keys.extend([k as u32; 2]);
        }
        Self::new(0, p, n, t, keys).unwrap()
    }
    pub fn binary_stl(data: &[u8]) -> Result<Self, String> {
        if data.len() < 84
            || data.len() != 84 + 50 * u32::from_le_bytes(data[80..84].try_into().unwrap()) as usize
        {
            return Err("invalid binary STL".into());
        }
        let mut p = vec![];
        let mut n = vec![];
        let mut t = vec![];
        for f in data[84..].as_chunks::<50>().0 {
            let v: [f32; 12] = std::array::from_fn(|i| {
                f32::from_le_bytes(f[4 * i..4 * i + 4].try_into().unwrap())
            });
            let j = p.len() as u32;
            t.push([j, j + 1, j + 2]);
            for a in v[3..].as_chunks::<3>().0 {
                p.push([a[0], a[1], a[2]]);
                n.push([v[0], v[1], v[2]]);
            }
        }
        let keys = (0..t.len() as u32).collect();
        Self::new(0, p, n, t, keys)
    }
}

pub struct Camera {
    pub eye: [f32; 3],
    pub center: [f32; 3],
    pub height: f32,
    pub far: f32,
    pub matrix: [f32; 16],
    pub axes: [f32; 6],
    right: Vec3,
    up: Vec3,
    dir: Vec3,
    aspect: f32,
}
#[derive(Default)]
pub struct Pose {
    pub yaw: f32,
    pub pitch: f32,
    pub pan: [f32; 2],
    pub zoom: f32,
}
impl Pose {
    pub fn camera(&self, packet: &Packet, aspect: f32) -> Camera {
        let [lo, hi] = packet.bounds.map(Vec3::from);
        let size = lo.distance(hi);
        let height = size * 1.07 / (aspect.min(1.) * self.zoom.exp());
        let (s, c) = (self.yaw + 0.48).sin_cos();
        let (p, q) = (self.pitch + 0.85).clamp(-1.55, 1.55).sin_cos();
        let dir = vec3(-s * q, c * q, -p);
        let right = dir.cross(Vec3::Z).normalize();
        let up = right.cross(dir);
        let center = (lo + hi) * 0.5 + (right * self.pan[0] + up * self.pan[1]) * size;
        let eye = center - dir * size * 2.;
        let far = size * 4.;
        let w = height * aspect * 0.5;
        let h = height * 0.5;
        let matrix =
            Mat4::orthographic_rh(-w, w, -h, h, 0.1, far) * Mat4::look_at_rh(eye, center, Vec3::Z);
        Camera {
            eye: eye.into(),
            center: center.into(),
            height,
            far,
            matrix: matrix.to_cols_array(),
            axes: [right.x, -up.x, right.y, -up.y, right.z, -up.z],
            right,
            up,
            dir,
            aspect,
        }
    }
}
impl Camera {
    pub fn hit(&self, m: &Packet, x: f32, y: f32) -> Option<u32> {
        let o = Vec3::from(self.eye)
            + (self.right * ((x - 0.5) * self.aspect) + self.up * (0.5 - y)) * self.height;
        m.pick(o.into(), self.dir.into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut m = Packet::fixed();
        assert_eq!(Packet::decode(&m.encode()).unwrap(), m);
        m.faces.pop();
        assert!(Packet::decode(&m.encode()).is_err());
    }
    #[test]
    fn malformed() {
        for i in 0..4 {
            let mut m = Packet::fixed();
            match i {
                0 => m.positions[0][0] = f32::NAN,
                1 => m.triangles[0][2] = 999,
                2 => m.triangles[0].swap(1, 2),
                _ => m.normals[1] = [0.; 3],
            };
            assert!(m.validate().is_err())
        }
    }
    #[test]
    fn nearest_and_group() {
        let m = Packet::fixed();
        assert_eq!(m.pick([30., 20., 80.], [0., 0., -1.]), Some(1));
        assert_eq!(m.pick([-1., 20., 80.], [0., 0., -1.]), None);
        assert_eq!(m.shaded(Some(1)).iter().filter(|v| v[3] == 1.).count(), 6);
    }
    #[test]
    fn fit() {
        let m = Packet::fixed();
        for a in [0.4, 1.6] {
            let cam = Pose::default().camera(&m, a);
            for p in &m.positions {
                let v = Mat4::from_cols_array(&cam.matrix).project_point3((*p).into());
                assert!(v.abs().max_element() < 1. && v.z > 0.)
            }
        }
    }
    #[test]
    fn reference_stl() {
        for data in [
            include_bytes!("../../../M0-rust-cad-dioxus/fixtures/nuc-v2/NUC7-v2-gauge.stl")
                .as_slice(),
            include_bytes!("../../../M0-rust-cad-dioxus/fixtures/nuc-v2/NUC8-v2-gauge.stl")
                .as_slice(),
        ] {
            assert!(Packet::binary_stl(data).unwrap().faces.len() > 100)
        }
    }
}
