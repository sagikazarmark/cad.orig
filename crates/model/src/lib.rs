use anyhow::{Result, bail, ensure};
use cadrum::{DVec3 as V, Mesh, Solid, Tessellation};
use preview::Packet;
use serde_json::{Value, json};
use std::collections::HashMap;

pub mod workloads;

const SETTINGS: Tessellation = Tessellation {
    deflection_linear: 0.025,
    deflection_angular: 0.12,
    relative_linear: false,
};
pub struct Inputs {
    name: String,
    gap: f64,
    w: f64,
    d: f64,
    pitch: f64,
}
impl Inputs {
    pub fn parse(name: &str, gap: &str) -> Result<Self> {
        let gap: f64 = gap
            .parse()
            .map_err(|_| anyhow::anyhow!("gap must be a number in 0..=1 mm"))?;
        ensure!((0.0..=1.0).contains(&gap), "gap must be in 0..=1 mm");
        let (width, d, pitch) = match name {
            "nuc7" => (115., 117., 90.80),
            "nuc8" => (117., 118., 90.85),
            _ => bail!("expected nuc7 or nuc8"),
        };
        Ok(Self {
            name: name.into(),
            gap,
            w: width + 2. * gap,
            d,
            pitch,
        })
    }
    pub fn build(&self) -> Result<Solid> {
        let r = self.w / 2.;
        let d = self.d;
        let strip = |y| Solid::cube(V::new(-r - 4., y, 0.), V::new(r + 4., y + 23., 5.));
        let rail = |x| Solid::cube(V::new(x, 0., 0.), V::new(x + 4., d, 10.));
        let stock = [strip(0.), strip(d - 23.), rail(-r - 4.), rail(r)];
        let mut shape = &stock[0] + &stock[1] + &stock[2] + &stock[3];
        let mut cutters = vec![];
        for x in [-47.5, 47.5] {
            for sign in [-1., 1.] {
                let y = (d + sign * self.pitch) / 2.;
                cutters.push(Solid::cylinder(6.85, V::Z * 12.).translate(V::new(x, y, -1.)));
            }
        }
        for cutter in &cutters {
            shape = shape - cutter;
        }
        let s: Solid = shape.build()?;
        Ok(s.clean()?)
    }
}
pub struct Gauge {
    pub solid: Solid,
    pub mesh: Mesh,
    pub packet: Packet,
    pub manifest: Value,
}
pub fn generate(model: &str, gap: &str, rev: u32, now: impl Fn() -> f64) -> Result<Gauge> {
    let t = now();
    let i = Inputs::parse(model, gap)?;
    let validated = now();
    let solid = i.build()?;
    let built = now();
    let mesh = Solid::mesh([&solid], SETTINGS)?;
    let meshed = now();
    let packet = packet(&mesh, rev)?;
    let mut manifest = inspect(&solid);
    manifest["inputs"] = json!({"model":i.name,"gap_mm":i.gap});
    manifest["triangles"] = json!(packet.faces.len());
    manifest["tessellation"] =
        json!({"linear_mm":SETTINGS.deflection_linear,"angular_rad":SETTINGS.deflection_angular});
    manifest["versions"] =
        json!({"model":env!("CARGO_PKG_VERSION"),"cadrum":"0.9.3","OCCT":"8.0.2 rev0"});
    manifest["timings_ms"] = json!({"validation":validated-t,"solid":built-validated,"mesh":meshed-built,"packet":now()-meshed});
    Ok(Gauge {
        solid,
        mesh,
        packet,
        manifest,
    })
}

fn packet(mesh: &Mesh, rev: u32) -> Result<Packet> {
    let mut local = HashMap::new();
    let keys = mesh
        .face_ids
        .iter()
        .map(|&f| {
            let k = local.len() as u32;
            *local.entry(f).or_insert(k)
        })
        .collect();
    ensure!(
        mesh.vertices.len() <= u32::MAX as usize
            && mesh.indices.len().is_multiple_of(3)
            && mesh.indices.iter().all(|&x| x < mesh.vertices.len()),
        "invalid kernel indices"
    );
    let vertices = |v: &[V]| v.iter().map(|p| p.as_vec3().to_array()).collect();
    let mut packet = Packet::new(
        rev,
        vertices(&mesh.vertices),
        vertices(&mesh.normals),
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| [p[0] as u32, p[1] as u32, p[2] as u32])
            .collect(),
        keys,
    )
    .map_err(anyhow::Error::msg)?;
    // cadrum 0.9.3 Mesh::edges is a sequence of NaN-separated polylines.
    for line in mesh.edges.split(|p| p.is_nan()) {
        for pair in line.windows(2) {
            let a = pair[0].as_vec3();
            let b = pair[1].as_vec3();
            ensure!(a.is_finite() && b.is_finite(), "invalid kernel edge");
            if a != b {
                packet.edges.push([a.to_array(), b.to_array()]);
            }
        }
    }
    Ok(packet)
}
fn inspect(s: &Solid) -> Value {
    let [a, b] = s.bounding_box();
    json!({"bounds":[a.to_array(),b.to_array()],"dimensions":(b-a).to_array(),"units":"mm","volume_mm3":s.volume(),"faces":s.iter_face().count()})
}
pub fn read(data: &[u8]) -> Result<Solid> {
    let mut shapes = Solid::read_step(&mut &data[..], Default::default())?;
    ensure!(
        shapes.len() == 1,
        "expected one STEP solid, got {}",
        shapes.len()
    );
    Ok(shapes.pop().unwrap())
}
pub fn inspect_step(data: &[u8]) -> Result<Value> {
    let mut info = inspect(&read(data)?);
    info["solids"] = json!(1);
    Ok(info)
}
fn step(s: &Solid) -> Result<Vec<u8>> {
    let mut b = vec![];
    Solid::write_step([s], &mut b, Default::default())?;
    Ok(b)
}
impl Gauge {
    pub fn export(&self, format: &str) -> Result<Vec<u8>> {
        if format == "step" {
            return step(&self.solid);
        }
        export_mesh(&self.mesh, format)
    }
}
fn export_mesh(mesh: &Mesh, format: &str) -> Result<Vec<u8>> {
    let mut b = vec![];
    match format {
        "stl" => mesh.write_stl(&mut b)?,
        "glb" => {
            // glTF uses metres and Y up. Rotate around X without changing handedness.
            let mut glb = mesh.clone();
            let rotate = |p: V| V::new(p.x, p.z, -p.y);
            for p in glb.vertices.iter_mut().chain(&mut glb.edges) {
                *p = rotate(*p) * 0.001;
            }
            for p in &mut glb.normals {
                *p = rotate(*p);
            }
            glb.write_gltf_binary(&mut b)?
        }
        _ => bail!("unsupported format"),
    };
    Ok(b)
}
pub fn coupon() -> Result<Vec<u8>> {
    step(&coupon_solid()?)
}
fn coupon_solid() -> Result<Solid> {
    let block = Solid::cube(V::ZERO, V::new(30., 20., 6.));
    let hole = Solid::cylinder(3., V::Z * 8.).translate(V::new(15., 10., -1.));
    let part: Solid = (&block - &hole).build()?;
    fn edge(s: &Solid, x: f64) -> Result<&cadrum::Edge> {
        s.iter_edge()
            .find(|e| {
                [e.start_point(), e.end_point()]
                    .iter()
                    .all(|p| (p.x - x).abs() < 1e-6 && (p.z - 6.).abs() < 1e-6)
            })
            .ok_or_else(|| anyhow::anyhow!("no coupon edge at x={x}"))
    }
    let c = part.chamfer_edges(1., [edge(&part, 0.)?])?;
    let f = c.fillet_edges(2., [edge(&c, 30.)?])?;
    ensure!(
        f.volume() < c.volume() && c.volume() < part.volume() && !f.contains(V::new(15., 10., 3.)),
        "coupon failed"
    );
    Ok(f)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid() {
        for g in [
            "", "-0.01", "1.001", "nan", "NaN", "-inf", "Infinity", "2mm",
        ] {
            assert!(Inputs::parse("nuc7", g).is_err())
        }
        assert!(Inputs::parse("nuc9", "0").is_err());
    }
    #[test]
    fn roundtrip() {
        for (name, w, d, pitch) in [("nuc7", 115., 117., 90.8), ("nuc8", 117., 118., 90.85)] {
            for gap in [0., 0.15, 0.3, 0.4, 0.6, 1.] {
                let g = generate(name, &gap.to_string(), 1, || 0.).unwrap();
                let expected = g
                    .mesh
                    .edges
                    .windows(2)
                    .filter(|pair| pair.iter().all(|p| p.is_finite()))
                    .count();
                assert!(expected > 100);
                assert_eq!(g.packet.edges.len(), expected);
                assert_eq!(Packet::decode(&g.packet.encode()).unwrap(), g.packet);
                let s = read(&g.export("step").unwrap()).unwrap();
                let inner = w + 2. * gap;
                let [lo, hi] = s.bounding_box();
                assert!((hi - lo).abs_diff_eq(V::new(inner + 8., d, 10.), 0.01));
                let volume = 230. * (inner + 8.) + 8. * (10. * d - 230.)
                    - 20. * std::f64::consts::PI * 6.85 * 6.85;
                assert!((s.volume() - volume).abs() < 0.01);
                assert!(!s.contains(V::new(0., d / 2., 2.)));
                for sign in [-1., 1.] {
                    let inside = |dx| s.contains(V::new(sign * (inner / 2. + dx), d / 2., 8.));
                    assert!(inside(0.003) && !inside(-0.003));
                    for y in [(d - pitch) / 2., (d + pitch) / 2.] {
                        let p = V::new(47.5 * sign, y, 2.);
                        assert!(!s.contains(p));
                        for v in [V::X, -V::X, V::Y, -V::Y] {
                            assert!(!s.contains(p + v * 6.847) && s.contains(p + v * 6.853))
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn features() {
        let s = read(&coupon().unwrap()).unwrap();
        assert!(!s.contains(V::new(15., 10., 3.)));
        assert!(s.volume() > 3300.);
    }
}
