use super::*;
use generators::primitives::components;
use parameters::{Parameters, Spec};
use serde_json::{Value, json};
use std::collections::HashSet;

#[test]
fn sample_and_registry_round_trip() {
    let spec = Spec::of::<Document>();
    let sample: Design =
        serde_json::from_str(include_str!("../../../../examples/mount.json")).unwrap();
    assert_eq!(spec.defaults, sample);
    assert_eq!(spec.validate(&sample), vec![]);
    let doc = parameters::decode::<Document>(&sample.parameters).unwrap();
    assert_eq!(doc, Document::default());
    let approved = components();
    let mut ids = HashSet::new();
    for recipe in &approved {
        assert!(ids.insert(recipe.id));
        assert_ne!(recipe.id, Document::ID);
        assert!(recipe.validate(&recipe.defaults).is_empty());
    }
    for def in &doc.definitions[..2] {
        let recipe = approved
            .iter()
            .find(|r| r.id == def.component.model)
            .unwrap();
        assert_eq!(recipe.defaults, def.component);
    }
}

#[test]
fn nested_errors_retain_field_path_and_code() {
    let spec = Spec::of::<Document>();
    for (path, bad, code) in [
        (
            "/definitions/0/component/model",
            json!("assembly"),
            "assembly.component",
        ),
        (
            "/definitions/0/component/model",
            json!("enclosure"),
            "assembly.component",
        ),
        (
            "/definitions/0/component/format_version",
            json!(2),
            "format.version",
        ),
        (
            "/definitions/0/component/model_version",
            json!(0),
            "model.version",
        ),
        (
            "/definitions/0/component/parameters/spacing",
            json!(63),
            "plate.margin",
        ),
        (
            "/definitions/1/component/parameters/bore",
            json!(10.01),
            "washer.wall",
        ),
        (
            "/definitions/2/component/parameters/thickness",
            json!(0),
            "value.range",
        ),
        ("/definitions/1/reference", json!(null), "value.type"),
        ("/definitions/1/id", json!("plate"), "assembly.duplicate"),
        ("/instances/1/id", json!("base"), "assembly.duplicate"),
        (
            "/instances/1/definition",
            json!("absent"),
            "assembly.definition",
        ),
        ("/instances/1/name", json!(" X"), "placement.name"),
        ("/instances/1/name", json!("A\nB"), "placement.name"),
        ("/instances/1/name", json!("a".repeat(65)), "value.range"),
        ("/instances/1/translation/1", json!(-1000.1), "value.range"),
        ("/instances/1/rotation", json!(360.1), "value.range"),
    ] {
        let mut d = spec.defaults.clone();
        *d.parameters.pointer_mut(path).unwrap() = bad;
        let issues = spec.validate(&d);
        assert!(
            issues
                .iter()
                .any(|e| !e.warning && e.path == path && e.code == code),
            "{path} expected {code}: {issues:?}"
        );
    }
    for path in [
        "",
        "/instances/0",
        "/definitions/0",
        "/definitions/0/component",
        "/definitions/0/component/parameters",
    ] {
        let mut d = spec.defaults.clone();
        d.parameters.pointer_mut(path).unwrap()["visible"] = json!(false);
        let issues = spec.validate(&d);
        assert_eq!(issues[0].path, format!("{path}/visible"));
        assert_eq!(issues[0].code, "value.type");
    }
}

#[test]
fn limits_and_references() {
    let mut doc = Document::default();
    for id in [
        "",
        "-a",
        "a-",
        "a--b",
        "A",
        "ø",
        "../a",
        "x/y",
        "a_b",
        &"a".repeat(65),
    ] {
        doc.instances[0].id = id.into();
        assert_eq!(doc.validate()[0].code, "assembly.id");
    }
    let item = &mut doc.instances[0];
    item.id = "x".repeat(64);
    item.name = "ä".repeat(64);
    item.translation = [-1000., 0., 1000.];
    item.rotation = -360.;
    assert!(doc.validate().is_empty());
    doc.instances[0].rotation = f64::INFINITY;
    doc.instances[0].translation[0] = f64::NAN;
    assert_eq!(doc.validate().len(), 2);

    let mut doc = Document::default();
    doc.instances.pop();
    assert_eq!(doc.validate()[0].code, "assembly.unplaced");
    doc.definitions.pop();
    for def in &mut doc.definitions {
        def.reference = true;
    }
    assert_eq!(doc.validate()[0].code, "assembly.printable");

    let spec = Spec::of::<Document>();
    for (key, max) in [("definitions", 16), ("instances", 32)] {
        for count in [0, max + 1] {
            let mut d = spec.defaults.clone();
            d.parameters[key] = Value::Array(vec![d.parameters[key][0].clone(); count]);
            let issues = spec.validate(&d);
            assert_eq!(issues[0].path, format!("/{key}"));
            assert_eq!(issues[0].code, "value.range");
        }
    }
}

#[cfg(feature = "kernel")]
mod kernel {
    use super::*;
    use cad_kit::{BuildCache, Job, Quality};
    use cadrum::{DVec3 as V, Solid};
    use std::f64::consts::PI;

    #[test]
    fn sample_geometry_and_export_selection() -> anyhow::Result<()> {
        let design = Design::new(&Document::default());
        let job = crate::generate(&design, 1, Quality::Preview, || 0.).unwrap();
        let parts = &job.assembly.parts;
        assert_eq!(
            parts.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            ["plate", "spacer", "clearance"]
        );
        assert_eq!(
            job.assembly
                .instances
                .iter()
                .map(|o| o.part)
                .collect::<Vec<_>>(),
            [0, 1, 1, 2]
        );
        for (i, o) in job.manifest["instances"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let source = &design.parameters["instances"][i];
            assert_eq!(o["id"], source["id"]);
            assert_eq!(o["name"], source["name"]);
            assert_eq!(o["pose"]["translation"], source["translation"]);
        }
        let plate = &parts[0].solid;
        let expected = 4. * (72. * 30. - 9. * 5. - 2. * PI * 2.7_f64.powi(2));
        assert!((plate.volume() - expected).abs() < 1e-6);
        assert!(!plate.contains(V::new(32., 12., 2.)));
        assert!(plate.contains(V::new(-32., 12., 2.)));
        let step = job.export("step", None)?;
        let solids = Solid::read_step(&mut step.as_slice(), Default::default())?;
        assert_eq!(solids.len(), 3);
        for x in [-24., 24.] {
            assert!(!plate.contains(V::new(x, 0., 2.)));
            assert!(plate.contains(V::new(x, 3., 2.)));
            assert!(
                solids
                    .iter()
                    .any(|s| s.center().distance(V::new(x, 0., 5.)) < 1e-6)
            );
        }
        for ext in ["step", "glb", "3mf", "stl"] {
            assert!(job.export(ext, Some("clearance")).is_err());
            assert!(!job.export(ext, Some("spacer"))?.is_empty());
        }
        let manifest: Value = serde_json::from_slice(&job.export("manifest", None)?)?;
        let build = manifest["export"]["build"].as_array().unwrap();
        assert_eq!(
            build
                .iter()
                .map(|item| item["part"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["plate", "spacer", "spacer"]
        );
        assert_eq!(build[1]["objectid"], build[2]["objectid"]);
        assert_ne!(build[1]["transform"], build[2]["transform"]);
        let stl = job.export("stl", None)?;
        let triangles = |bytes: &[u8]| u32::from_le_bytes(bytes[80..84].try_into().unwrap());
        assert_eq!(
            triangles(&stl),
            triangles(&job.export("stl", Some("plate"))?)
                + 2 * triangles(&job.export("stl", Some("spacer"))?)
        );
        assert!(!job.export("3mf", None)?.is_empty());
        // The amber reference reaches Z=10 mm. The assembled GLB should
        // stop at the spacers' top face, Y=0.006 m in glTF coordinates.
        let glb = job.export("glb", None)?;
        let len = u32::from_le_bytes(glb[12..16].try_into()?) as usize;
        let gltf: Value = serde_json::from_slice(&glb[20..20 + len])?;
        let top = gltf["accessors"][0]["max"][1].as_f64().unwrap();
        assert!((top - 0.006).abs() < 1e-8);
        Ok(())
    }

    #[test]
    fn cache_tracks_geometry_independently_of_placement_and_identity() {
        let mut cache = BuildCache::default();
        let mut run = |doc: &Document, revision, quality| {
            Job::generate_cached::<Document>(
                &Design::new(doc),
                revision,
                quality,
                || 0.,
                &mut cache,
            )
        };
        let mut doc = Document::default();
        let first = run(&doc, 1, Quality::Preview).unwrap();
        assert_eq!(first.manifest["cache"]["solid_builds"], 3);

        doc.instances[0].translation = [10., -4., 1.];
        doc.instances[0].rotation = 90.;
        let moved = run(&doc, 2, Quality::Preview).unwrap();
        assert_eq!(moved.manifest["cache"]["solid_builds"], 0);
        assert_eq!(moved.manifest["cache"]["solid_hits"], 3);
        let pose = moved.assembly.instances[0].pose;
        let placed = pose.apply(moved.assembly.parts[0].solid.clone());
        assert!(!placed.contains(V::new(-2., 28., 3.)));
        assert!(placed.contains(V::new(-2., -36., 3.)));
        let clean =
            Job::generate::<Document>(&Design::new(&doc), 2, Quality::Preview, || 0.).unwrap();
        assert_eq!(moved.manifest["bounds"], clean.manifest["bounds"]);
        assert_eq!(moved.manifest["parts"], clean.manifest["parts"]);

        let original = doc.definitions[1].component.clone();
        doc.definitions[1].component.parameters["thickness"] = json!(3.);
        let edited = run(&doc, 3, Quality::Preview).unwrap();
        assert_eq!(edited.manifest["cache"]["solid_builds"], 1);
        let expected = 3. * PI * (36. - 2.7_f64.powi(2));
        assert!((edited.assembly.parts[1].solid.volume() - expected).abs() < 1e-6);
        doc.definitions[1].component.model_version = 2;
        assert!(run(&doc, 4, Quality::Preview).is_err());

        doc.definitions[1].component = original.clone();
        doc.definitions[2].component = original;
        doc.definitions[2].id = "guide".into();
        doc.instances[3].definition = "guide".into();
        doc.definitions.swap(0, 2);
        let reused = run(&doc, 5, Quality::Manufacturing).unwrap();
        assert_eq!(reused.manifest["cache"]["solid_builds"], 0);
        assert_eq!(reused.manifest["cache"]["solid_hits"], 3);
        let a = &reused.assembly;
        assert_eq!(a.instances[0].part, 2);
        assert_eq!(a.instances[3].part, 0);
        assert_eq!(a.parts[0].id, "guide");
        assert!(a.parts[0].name.contains("guide"));
        assert!(a.parts[0].reference && !a.parts[1].reference);
        assert_eq!(a.parts[1].id, "spacer");
        assert_eq!(
            a.parts[1].solid.volume(),
            first.assembly.parts[1].solid.volume()
        );
    }
}
