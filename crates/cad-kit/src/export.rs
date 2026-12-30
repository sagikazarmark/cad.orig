//! Export retained solids, independently of the preview mesh and visibility.
use crate::{Assembly, Job, Part, Pose, Quality};
use anyhow::{Context, Result, bail, ensure};
use cadrum::{Color, DMat3, DVec3 as V, Mesh, Solid};
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    io::{BufWriter, Cursor, Write},
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

/// Only fixed, non-private labels may be added to archive paths.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ExportMark {
    #[default]
    None,
    Override,
    Unchecked,
}

impl ExportMark {
    pub fn parse(label: &str) -> Result<Self> {
        match label {
            "" => Ok(Self::None),
            "-fit-override" => Ok(Self::Override),
            "-fit-unchecked" => Ok(Self::Unchecked),
            _ => bail!("Unknown prototype mark"),
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Override => "-fit-override",
            Self::Unchecked => "-fit-unchecked",
        }
    }
}

impl Job {
    /// `part` selects one copy of a printable definition by stable ID.
    pub fn export(&self, ext: &str, part: Option<&str>) -> Result<Vec<u8>> {
        self.export_marked(ext, part, ExportMark::None)
    }

    pub fn export_marked(
        &self,
        ext: &str,
        part: Option<&str>,
        mark: ExportMark,
    ) -> Result<Vec<u8>> {
        let selection = Selection::new(&self.assembly, part)?;
        match ext {
            "json" => Ok(serde_json::to_vec_pretty(&self.design)?),
            "step" => selection.step(),
            "stl" | "glb" | "3mf" | "manifest" | "zip" | "prototype" => {
                // cadrum 0.9.3 cleans the triangulation after each successful
                // mesh_shape call. Re-mesh once per definition, even for ZIP.
                let meshes = selection
                    .parts
                    .iter()
                    .map(|p| {
                        p.mesh(Quality::Manufacturing)
                            .with_context(|| format!("tessellating {}", p.id))
                    })
                    .collect::<Result<Vec<_>>>()?;
                match ext {
                    "manifest" => selection.manifest(self, &meshes, mark),
                    "zip" => selection.bundle(self, &meshes, mark),
                    "prototype" => {
                        ensure!(part.is_none(), "Prototype requires the full specimen");
                        selection.prototype(self, &meshes)
                    }
                    _ => selection.geometry(ext, &meshes),
                }
            }
            _ => bail!("unsupported export format: {ext}"),
        }
    }
}

struct Selection<'a> {
    parts: Vec<&'a Part>,
    // Dense indices into the selected definitions, in original occurrence order.
    instances: Vec<(usize, Pose)>,
}

impl<'a> Selection<'a> {
    fn single(part: &'a Part) -> Self {
        Self {
            parts: vec![part],
            instances: vec![(0, Pose::default())],
        }
    }

    fn new(assembly: &'a Assembly, id: Option<&str>) -> Result<Self> {
        if let Some(id) = id {
            let part = assembly
                .parts
                .iter()
                .find(|p| p.id == id)
                .with_context(|| format!("unknown part: {id}"))?;
            ensure!(!part.reference, "reference part cannot be exported: {id}");
            return Ok(Self::single(part));
        }
        let mut parts = Vec::new();
        let mut indices = vec![None; assembly.parts.len()];
        for (i, part) in assembly.parts.iter().enumerate() {
            if !part.reference {
                indices[i] = Some(parts.len());
                parts.push(part);
            }
        }
        let mut instances = Vec::new();
        for item in &assembly.instances {
            if let Some(i) = *indices
                .get(item.part)
                .context("invalid assembly part index")?
            {
                instances.push((i, item.pose));
            }
        }
        ensure!(!instances.is_empty(), "no printable instances");
        Ok(Self { parts, instances })
    }

    fn step(&self) -> Result<Vec<u8>> {
        let solids: Vec<_> = self
            .instances
            .iter()
            .map(|&(i, pose)| pose.apply(self.parts[i].solid.shallow()))
            .collect();
        let mut bytes = vec![];
        Solid::write_step(&solids, &mut bytes, Default::default()).context("writing STEP")?;
        Ok(bytes)
    }

    // Put the lowest vertex on the bed. For a single copy keep the requested
    // XY position if possible. Multiple copies go in a row with a 5 mm gap.
    fn plate(&self, meshes: &[Mesh]) -> Vec<(usize, Pose)> {
        let mut x = 0.;
        let mut plate = Vec::new();
        for &(i, _) in &self.instances {
            let mut pose = self.parts[i].print;
            let rotation = pose.rotation();
            let mut min = V::splat(f64::INFINITY);
            let mut max = -min;
            for &v in &meshes[i].vertices {
                let p = rotation * v;
                min = min.min(p);
                max = max.max(p);
            }
            let mut origin = V::new(x, 0., 0.);
            if self.instances.len() == 1 {
                let requested = min + V::from(pose.translation);
                origin.x = requested.x.max(0.);
                origin.y = requested.y.max(0.);
            }
            pose.translation = (origin - min).to_array();
            plate.push((i, pose));
            x += max.x - min.x + 5.;
        }
        plate
    }

    fn geometry(&self, ext: &str, meshes: &[Mesh]) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        match ext {
            "step" => return self.step(),
            "3mf" => return self.three_mf(meshes),
            "stl" => self
                .combined(meshes, &self.plate(meshes), false)
                .write_stl(&mut bytes)?,
            "glb" => self
                .combined(meshes, &self.instances, true)
                .write_gltf_binary(&mut bytes)?,
            _ => bail!("unsupported geometry format: {ext}"),
        }
        Ok(bytes)
    }

    fn combined(&self, meshes: &[Mesh], instances: &[(usize, Pose)], glb: bool) -> Mesh {
        let mut out = Mesh {
            vertices: vec![],
            normals: vec![],
            indices: vec![],
            face_ids: vec![],
            edges: vec![],
            colormap: HashMap::new(),
        };
        for &(i, pose) in instances {
            let mesh = &meshes[i];
            let offset = out.vertices.len();
            let mut r = pose.rotation();
            let mut t = V::from(pose.translation);
            if glb {
                // Z-up mm -> Y-up metres, preserving handedness.
                let y_up = DMat3::from_cols(V::X, -V::Z, V::Y);
                r = y_up * r;
                out.normals.extend(mesh.normals.iter().map(|&n| r * n));
                r *= 0.001;
                t = y_up * t * 0.001;
                let [r, g, b] = self.parts[i].color;
                out.colormap.insert(i as u64, Color { r, g, b });
            }
            out.vertices
                .extend(mesh.vertices.iter().map(|&v| r * v + t));
            out.indices.extend(mesh.indices.iter().map(|&j| offset + j));
            out.face_ids
                .extend(std::iter::repeat_n(i as u64, mesh.indices.len() / 3));
        }
        out
    }

    fn manifest(&self, job: &Job, meshes: &[Mesh], mark: ExportMark) -> Result<Vec<u8>> {
        let mut manifest = job.manifest.clone();
        let mut min = V::splat(f64::INFINITY);
        let mut max = -min;
        let items: Vec<_> = self.plate(meshes).into_iter().map(|(i, pose)| {
            let rotation = pose.rotation();
            for v in &meshes[i].vertices {
                let p = rotation * *v + V::from(pose.translation);
                min = min.min(p);
                max = max.max(p);
            }
            json!({"part":self.parts[i].id, "objectid":i+1, "triangles":meshes[i].indices.len()/3,
                   "transform":matrix(pose)})
        }).collect();
        manifest["export"] = json!({
            "units":{"step":"mm","stl":"mm","3mf":"mm","glb":"m"},
            "glb_axes":["x","z","-y"], "build":items,
            "layout":if items.len()>1 {"unarranged_row"} else {"single"},
            "print_size_mm":(max-min).to_array()
        });
        if mark != ExportMark::None {
            manifest["export"]["prototype"] = mark.suffix()[1..].into();
        }
        Ok(serde_json::to_vec_pretty(&manifest)?)
    }

    // Independent allowlist. No source ZIP copying, STEP headers, manifests,
    // free-form labels or user-defined component IDs in the print package.
    fn prototype(&self, job: &Job, meshes: &[Mesh]) -> Result<Vec<u8>> {
        let ids = self
            .parts
            .iter()
            .map(|p| safe_id(p))
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            job.prototype_parts() == Some(ids.as_slice())
                && job.manifest["prototype_parts"] == json!(ids)
                && self.instances.len() == ids.len()
                && self
                    .instances
                    .iter()
                    .enumerate()
                    .all(|(i, (part, _))| *part == i),
            "No approved prototype plate for this job"
        );
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        entry(&mut zip, "plate.3mf", &self.three_mf(meshes)?)?;
        for ((part, mesh), id) in self.parts.iter().zip(meshes).zip(ids) {
            let data = Self::single(part).geometry("stl", std::slice::from_ref(mesh))?;
            entry(&mut zip, &format!("{id}.stl"), &data)?;
        }
        Ok(zip.finish()?.into_inner())
    }

    fn bundle(&self, job: &Job, meshes: &[Mesh], mark: ExportMark) -> Result<Vec<u8>> {
        let suffix = mark.suffix();
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        entry(
            &mut zip,
            "config.json",
            &serde_json::to_vec_pretty(&job.design)?,
        )?;
        entry(
            &mut zip,
            "manifest.json",
            &self.manifest(job, meshes, mark)?,
        )?;
        if let Some(key) = job.report_key {
            let text = job.manifest["bom_text"]
                .as_str()
                .context("missing quantities")?;
            entry(&mut zip, "bom.txt", text.as_bytes())?;
            entry(
                &mut zip,
                "bom.json",
                &serde_json::to_vec_pretty(&job.manifest[key])?,
            )?;
        }
        for ext in ["step", "glb", "3mf"] {
            entry(
                &mut zip,
                &format!("assembly{suffix}.{ext}"),
                &self.geometry(ext, meshes)?,
            )?;
        }
        for (&part, mesh) in self.parts.iter().zip(meshes) {
            let single = Self::single(part);
            for ext in ["step", "stl", "glb", "3mf"] {
                let path = format!("parts/{}{suffix}.{ext}", safe_id(part)?);
                entry(
                    &mut zip,
                    &path,
                    &single.geometry(ext, std::slice::from_ref(mesh))?,
                )?;
            }
        }
        Ok(zip.finish()?.into_inner())
    }

    fn three_mf(&self, meshes: &[Mesh]) -> Result<Vec<u8>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        entry(&mut zip, "[Content_Types].xml", TYPES)?;
        entry(&mut zip, "_rels/.rels", RELS)?;
        zip.start_file("3D/3dmodel.model", options())?;
        let mut xml = BufWriter::new(&mut zip);
        writeln!(
            xml,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
<resources>"#
        )?;
        for (i, mesh) in meshes.iter().enumerate() {
            let id = safe_id(self.parts[i])?;
            writeln!(xml, r#"<object id="{}" name="{id}" type="model">"#, i + 1)?;
            write_mesh(&mut xml, mesh).with_context(|| format!("3MF mesh: {id}"))?;
            writeln!(xml, "</object>")?;
        }
        writeln!(xml, "</resources><build>")?;
        for (i, pose) in self.plate(meshes) {
            let transform = matrix(pose).map(|x| x.to_string()).join(" ");
            writeln!(
                xml,
                r#"<item objectid="{}" transform="{transform}"/>"#,
                i + 1
            )?;
        }
        writeln!(xml, "</build></model>")?;
        xml.flush()?;
        drop(xml);
        Ok(zip.finish()?.into_inner())
    }
}

/// Prepared geometry exchange: unique resource per physical object. Never serialize
/// a design label, source filename, manifest, or reusable definition ID.
pub fn prepared_plate(objects: &[(&Mesh, [f64; 12])]) -> Result<Vec<u8>> {
    ensure!(!objects.is_empty(), "Empty plate");
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    entry(&mut zip, "[Content_Types].xml", TYPES)?;
    entry(&mut zip, "_rels/.rels", RELS)?;
    zip.start_file("3D/3dmodel.model", options())?;
    let mut xml = BufWriter::new(&mut zip);
    writeln!(
        xml,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>"#
    )?;
    for (i, (mesh, m)) in objects.iter().enumerate() {
        let r = DMat3::from_cols_array(m[..9].try_into().unwrap());
        ensure!(
            m.iter().all(|x| x.is_finite())
                && (r.determinant() - 1.).abs() < 1e-9
                && (r.transpose() * r).abs_diff_eq(DMat3::IDENTITY, 1e-9),
            "Invalid print pose"
        );
        let mut volume = 0.;
        ensure!(
            mesh.indices.len().is_multiple_of(3)
                && mesh.indices.iter().all(|&j| j < mesh.vertices.len()),
            "Invalid mesh indices"
        );
        for tri in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|j| mesh.vertices[j]);
            ensure!(
                (b - a).cross(c - a).length_squared() > 0.,
                "Degenerate triangle"
            );
            volume += a.dot(b.cross(c));
        }
        ensure!(volume.is_finite() && volume > 0., "Nonpositive volume");
        let id = i + 1;
        writeln!(
            xml,
            r#"<object id="{id}" name="part-{id:03}" type="model">"#
        )?;
        write_mesh(&mut xml, mesh)?;
        writeln!(xml, "</object>")?;
    }
    writeln!(xml, "</resources><build>")?;
    for (i, (_, m)) in objects.iter().enumerate() {
        let transform = m.map(|x| x.to_string()).join(" ");
        writeln!(
            xml,
            r#"<item objectid="{}" transform="{transform}"/>"#,
            i + 1
        )?;
    }
    writeln!(xml, "</build></model>")?;
    xml.flush()?;
    drop(xml);
    Ok(zip.finish()?.into_inner())
}

pub fn prepared_zip(files: &[(u32, Vec<u8>)]) -> Result<Vec<u8>> {
    prepared_zip_marked(files, ExportMark::None)
}

pub fn prepared_zip_marked(files: &[(u32, Vec<u8>)], mark: ExportMark) -> Result<Vec<u8>> {
    ensure!(!files.is_empty(), "Empty plan");
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (id, bytes) in files {
        entry(
            &mut zip,
            &format!("plate-{id:03}{}.3mf", mark.suffix()),
            bytes,
        )?
    }
    Ok(zip.finish()?.into_inner())
}

// Job fields are public; check again at the XML and archive path boundary.
fn safe_id(part: &Part) -> Result<&str> {
    ensure!(
        !part.id.is_empty()
            && part
                .id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'),
        "unsafe part ID: {}",
        part.id
    );
    Ok(&part.id)
}

// 3MF §3.3: row vectors, with translation in row four.
fn matrix(pose: Pose) -> [f64; 12] {
    let mut m = [0.; 12];
    m[..9].copy_from_slice(&pose.rotation().to_cols_array());
    m[9..].copy_from_slice(&pose.translation);
    m
}

/// Apply the same weld and edge checks even when exporting STL alone.
pub(super) fn check_print_mesh(mesh: &Mesh, exact: f64) -> Result<()> {
    write_mesh(&mut std::io::sink(), mesh)?;
    let origin = mesh.vertices[0];
    let volume: f64 = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|tri| {
            let [a, b, c] = tri.map(|i| mesh.vertices[i] - origin);
            a.dot(b.cross(c)) / 6.
        })
        .sum();
    ensure!(
        (volume / exact - 1.).abs() <= 0.002,
        "Mesh volume {volume} differs from solid {exact} by more than 0.2%; simplify the geometry"
    );
    Ok(())
}

// OCCT splits vertices at face boundaries for shading. 3MF requires
// manifold edges by *index*, so weld coincident positions on a 1 nm grid.
fn write_mesh(xml: &mut impl Write, mesh: &Mesh) -> Result<()> {
    let mut vertices = HashMap::new();
    let mut remap = Vec::with_capacity(mesh.vertices.len());
    writeln!(xml, "<mesh><vertices>")?;
    for &v in &mesh.vertices {
        let key = v.to_array().map(|x| (x * 1e6).round() as i64);
        let next = vertices.len();
        let index = *vertices.entry(key).or_insert(next);
        if index == next {
            writeln!(xml, r#"<vertex x="{}" y="{}" z="{}"/>"#, v.x, v.y, v.z)?;
        }
        remap.push(index);
    }
    writeln!(xml, "</vertices><triangles>")?;
    let mut edges = HashSet::with_capacity(mesh.indices.len());
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|i| remap[i]);
        ensure!(a != b && b != c && c != a, "collapsed triangle");
        for edge in [(a, b), (b, c), (c, a)] {
            ensure!(edges.insert(edge), "duplicate directed edge");
        }
        writeln!(xml, r#"<triangle v1="{a}" v2="{b}" v3="{c}"/>"#)?;
    }
    ensure!(
        !edges.is_empty() && edges.iter().all(|&(a, b)| edges.contains(&(b, a))),
        "open mesh"
    );
    writeln!(xml, "</triangles></mesh>")?;
    Ok(())
}

const TYPES: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>"#;

const RELS: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>"#;

fn options() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

fn entry(zip: &mut ZipWriter<Cursor<Vec<u8>>>, path: &str, bytes: &[u8]) -> Result<()> {
    zip.start_file(path, options())?;
    zip.write_all(bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use parameters::Design;
    use serde_json::Value;
    use std::io::Read;
    use zip::ZipArchive;

    fn sample() -> Result<Job> {
        let mut assembly = Assembly::default();
        let block = || Solid::cube(V::ZERO, V::new(2., 3., 4.));
        let guide = assembly.add(Part::new("guide", "Guide", block(), [0.; 3]).reference());
        let bar = assembly.add(Part::new("bar", "Bar", block(), [1.; 3]).print(Pose {
            rotation: [90., 0., 0.],
            translation: [1., 5., 0.],
        }));
        let pin = assembly.add(Part::new(
            "pin",
            "Pin",
            Solid::cylinder(3., V::Z * 5.),
            [0.5; 3],
        ));
        assembly.place(guide, Pose::at(1000., 0., 0.));
        assembly.place(
            bar,
            Pose {
                rotation: [0., 0., 90.],
                translation: [20., 10., 30.],
            },
        );
        assembly.place(bar, Pose::at(50., 0., 0.));
        assembly.place(pin, Pose::default());
        assembly.validate()?;
        let coarse = Solid::mesh(
            [&assembly.parts[pin].solid],
            Quality::Interactive.tessellation(),
        )?;
        Ok(Job {
            manufacturing: None,
            prototype_parts: None,
            retained: crate::Retained {
                assembly,
                design: Design {
                    format_version: 1,
                    model: "sample".into(),
                    model_version: 1,
                    parameters: json!({}),
                },
            },
            scene: preview::Scene::single(crate::packet(&coarse, 1)?),
            manifest: json!({"revision":1}),
            report_key: None,
        })
    }

    fn member(bytes: &[u8], path: &str) -> Result<Vec<u8>> {
        let mut archive = ZipArchive::new(Cursor::new(bytes))?;
        let mut out = vec![];
        archive.by_name(path)?.read_to_end(&mut out)?;
        Ok(out)
    }

    fn triangle_count(stl: &[u8]) -> usize {
        let count = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
        assert_eq!(stl.len(), 84 + 50 * count);
        count
    }

    #[test]
    fn manufacturing_after_interactive() -> Result<()> {
        let job = sample()?;
        let stl = job.export("stl", Some("pin"))?;
        let fresh = Solid::mesh(
            [&Solid::cylinder(3., V::Z * 5.)],
            Quality::Manufacturing.tessellation(),
        )?;
        assert!(triangle_count(&stl) > job.scene.bodies()[0].mesh.triangles.len());
        assert_eq!(triangle_count(&stl), fresh.indices.len() / 3);
        assert_eq!(
            triangle_count(&job.export("stl", None)?),
            24 + triangle_count(&stl)
        );
        Ok(())
    }

    #[test]
    fn assembled_and_local_coordinates() -> Result<()> {
        let job = sample()?;
        let step = job.export("step", None)?;
        let solids = Solid::read_step(&mut step.as_slice(), Default::default())?;
        assert_eq!(solids.len(), 3);
        for center in [
            V::new(18.5, 11., 32.),
            V::new(51., 1.5, 2.),
            V::new(0., 0., 2.5),
        ] {
            assert!(solids.iter().any(|s| s.center().distance(center) < 1e-6));
        }
        let step = job.export("step", Some("bar"))?;
        let solids = Solid::read_step(&mut step.as_slice(), Default::default())?;
        assert_eq!(solids.len(), 1);
        assert!(solids[0].center().distance(V::new(1., 1.5, 2.)) < 1e-6);
        let glb = job.export("glb", None)?;
        assert_eq!(&glb[..4], b"glTF");
        let len = u32::from_le_bytes(glb[12..16].try_into()?) as usize;
        let doc: Value = serde_json::from_slice(&glb[20..20 + len])?;
        let pos = &doc["accessors"][0];
        assert_eq!(pos["max"][0], 0.052);
        assert_eq!(pos["max"][1], 0.034);
        assert_eq!(pos["min"][2], -0.012);
        Ok(())
    }

    #[test]
    fn packed_build_and_bundle() -> Result<()> {
        let job = sample()?;
        let zip = job.export("zip", None)?;
        assert_eq!(member(&zip, "config.json")?, job.export("json", None)?);
        assert!(!member(&zip, "assembly.step")?.is_empty());
        assert!(!member(&zip, "assembly.glb")?.is_empty());
        let manifest: Value = serde_json::from_slice(&member(&zip, "manifest.json")?)?;
        assert_eq!(manifest["revision"], 1);
        let build = &manifest["export"]["build"];
        assert_eq!(build.as_array().unwrap().len(), 3);
        assert_eq!(build[0]["part"], "bar");
        assert_eq!(build[1]["transform"][9], 7.);
        assert_eq!(build[2]["part"], "pin");
        let package = member(&zip, "assembly.3mf")?;
        member(&package, "[Content_Types].xml")?;
        member(&package, "_rels/.rels")?;
        let xml = String::from_utf8(member(&package, "3D/3dmodel.model")?)?;
        assert_eq!(xml.matches("<object ").count(), 2);
        assert_eq!(xml.matches("<item objectid=\"1\"").count(), 2);
        assert_eq!(xml.matches("<item objectid=\"2\"").count(), 1);
        assert_eq!(
            xml.split("</object>")
                .next()
                .unwrap()
                .matches("<vertex ")
                .count(),
            8
        );
        assert!(!xml.contains("guide"));
        let transform = xml
            .split("transform=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap()
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<Vec<f64>, _>>()?;
        // (2,3,4) becomes (2,0,3) after +90° about X and a 4 mm Y offset.
        for j in 0..3 {
            let x = 2. * transform[j]
                + 3. * transform[3 + j]
                + 4. * transform[6 + j]
                + transform[9 + j];
            assert!((x - [2., 0., 3.][j]).abs() < 1e-9);
        }
        for ext in ["step", "glb", "3mf", "stl"] {
            for id in ["bar", "pin"] {
                assert!(!member(&zip, &format!("parts/{id}.{ext}"))?.is_empty());
            }
            assert!(member(&zip, &format!("parts/guide.{ext}")).is_err());
        }
        let stl = member(&zip, "parts/bar.stl")?;
        assert_eq!(triangle_count(&stl), 12);
        let mut min = V::splat(f64::INFINITY);
        let mut max = -min;
        for tri in stl[84..].as_chunks::<50>().0 {
            for xyz in tri[12..48].as_chunks::<12>().0 {
                let p = V::from(
                    xyz.as_chunks::<4>()
                        .0
                        .first_chunk::<3>()
                        .unwrap()
                        .map(|x| f32::from_le_bytes(x) as f64),
                );
                min = min.min(p);
                max = max.max(p);
            }
        }
        assert_eq!(min, V::new(1., 1., 0.));
        assert_eq!(max, V::new(3., 5., 3.));
        Ok(())
    }

    #[test]
    fn prototype_bundle_identifies_each_geometry_file() -> Result<()> {
        let job = sample()?;
        let zip = job.export_marked("zip", None, ExportMark::Unchecked)?;
        let manifest: serde_json::Value = serde_json::from_slice(&member(&zip, "manifest.json")?)?;
        let info = &manifest["export"];
        assert_eq!(info["layout"], "unarranged_row");
        assert_eq!(info["prototype"], "fit-unchecked");
        assert!(info["print_size_mm"][0].as_f64().unwrap() > 7.);
        for id in ["assembly", "parts/bar", "parts/pin"] {
            for ext in ["step", "glb", "3mf"] {
                assert!(member(&zip, &format!("{id}.{ext}")).is_err());
                assert!(!member(&zip, &format!("{id}-fit-unchecked.{ext}"))?.is_empty());
            }
        }
        Ok(())
    }

    #[test]
    fn invalid_requests() -> Result<()> {
        let mut job = sample()?;
        assert!(job.export("stl", Some("guide")).is_err());
        assert!(job.export("step", Some("unknown")).is_err());
        assert!(job.export("unsupported", None).is_err());
        job.retained.assembly.parts[1].id = "../bar".into();
        assert!(job.export("zip", None).is_err());
        Ok(())
    }
}
