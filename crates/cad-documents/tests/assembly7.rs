//! M7.4: assembly composition through the public validation and generation paths.
use cad_assembly::reference::Reference;
use cad_documents::{
    assembly::{Document, v2},
    validate,
};
use parameters::{Design, Diagnostic, Spec};
use serde_json::json;

#[test]
fn both_assembly_schemas_include_the_original_defaults_and_fields() {
    use sha2::{Digest, Sha256};
    // Compact Spec::schema bytes captured on M7.3, including field order.
    for (spec, expected) in [
        (
            Spec::of::<Document>(),
            "01d3e348236912b81a20021aff029664087508896be66262e978fc1e63c5dca4",
        ),
        (
            Spec::of::<v2::Document>(),
            "edba63a517c43b1faa24210febff9437781064a0269ead8a88d22d7ae0e9a78c",
        ),
    ] {
        assert_eq!(spec.schema["title"], "Document");
        assert_eq!(spec.schema["default"], spec.defaults.parameters);
        assert_eq!(
            format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&spec.schema).unwrap())
            ),
            expected
        );
    }
}

fn reject(design: &Design, expected: &[Diagnostic]) {
    let spec = match design.model_version {
        1 => Spec::of::<Document>(),
        2 => Spec::of::<v2::Document>(),
        _ => unreachable!(),
    };
    assert_eq!(spec.validate(design), expected);
    assert_eq!(validate(design), expected);
    assert_eq!(v2::Document::migrate(design).unwrap_err(), expected);
}

fn requires_v2() -> Diagnostic {
    Diagnostic::error(
        "/definitions",
        "assembly.component",
        "STEP references and part snapshots require assembly version 2.",
    )
}

fn wrong_model_version(name: &str, required: u32) -> Diagnostic {
    Diagnostic::error(
        "/definitions/0/component/model_version",
        "model.version",
        format!("{name} requires version {required}"),
    )
}

#[test]
fn component_versions_precede_parameter_checks_in_both_assemblies() {
    for (model, name) in [
        ("plate", "Mounting plate"),
        ("washer", "Flat washer"),
        ("subrack-part", "Subrack"),
        ("gridfinity-bin", "Gridfinity bin"),
        ("gridfinity-baseplate", "Gridfinity baseplate"),
        ("solid-part", "Solid part"),
        ("step-reference", "STEP reference"),
    ] {
        let required = if model == "solid-part" { 2 } else { 1 };
        for (format, version) in [(1, 0), (1, required + 1), (2, required), (2, required + 1)]
            .into_iter()
            .chain([(1, 1), (2, 1)].into_iter().filter(|_| required == 2))
        {
            let mut mount = Document::default();
            mount.definitions[0].reference = model == "step-reference";
            mount.definitions[0].component = Design {
                format_version: format,
                model: model.into(),
                model_version: version,
                parameters: json!(null),
            };
            let mut expected = vec![];
            if format != 1 {
                expected.push(Diagnostic::error(
                    "/definitions/0/component/format_version",
                    "format.version",
                    "Only design format 1 is supported",
                ));
            }
            if version != required {
                expected.push(wrong_model_version(name, required));
            }
            reject(&Design::new(&v2::Document::from(mount.clone())), &expected);
            if matches!(model, "solid-part" | "step-reference") {
                expected.push(requires_v2());
            }
            reject(&Design::new(&mount), &expected);
        }
    }
}

#[test]
fn nested_solid_shape_and_source_errors_keep_the_parameter_prefix() {
    let mut mount = Document::default();
    mount.definitions[0].component = Design::new(&cad_solid::Document::default());
    let mut malformed = Design::new(&v2::Document::from(mount.clone()));
    malformed.parameters["definitions"][0]["component"]["parameters"]["history"] = json!([]);
    reject(
        &malformed,
        &[Diagnostic::error(
            "/definitions/0/component/parameters/history",
            "value.range",
            "minItems: 1 (received 0)",
        )],
    );

    mount.definitions[0].component.parameters["parameters"][0]["expr"]["literal"]["value"] =
        json!(0);
    let span = Diagnostic::error(
        "/definitions/0/component/parameters/history/0",
        "shape.span",
        "block: got size=0; set dimensions to 0.1–1000 mm",
    );
    reject(&Design::new(&mount), &[span.clone(), requires_v2()]);
    reject(&Design::new(&v2::Document::from(mount)), &[span]);

    let plate: Design =
        serde_json::from_str(include_str!("../../../examples/solid/plate.json")).unwrap();
    let snapshot = v2::Document::snapshot(plate).unwrap();
    for (path, value) in [
        ("/history/4/op/difference/target", json!(["blank", "solid"])),
        ("/root/role", json!({"solid": null})),
    ] {
        let mut design = Design::new(&snapshot);
        let path = format!("/definitions/0/component/parameters{path}");
        *design.parameters.pointer_mut(&path).unwrap() = value;
        reject(
            &design,
            &[Diagnostic::error(
                &path,
                "doc.encoding",
                "input: got alternate JSON representation; use named objects and string enum values",
            )],
        );
    }
}

#[test]
fn positional_snapshot_envelopes_fail_at_the_missing_named_fields() {
    let part = Design::new(&cad_solid::Document::default());
    let snapshot = v2::Document::snapshot(part).unwrap();
    // Schema limits run before the typed assembly's source check.
    for (path, fields) in [
        ("", &["definitions", "instances"][..]),
        ("/definitions/0", &["id", "component", "reference"][..]),
        (
            "/definitions/0/component",
            &["format_version", "model", "model_version", "parameters"][..],
        ),
        (
            "/definitions/0/component/parameters",
            &["parameters", "history", "root"][..],
        ),
    ] {
        let mut design = Design::new(&snapshot);
        let object = design.parameters.pointer_mut(path).unwrap();
        *object = fields.iter().map(|&field| object[field].clone()).collect();
        let expected: Vec<_> = fields
            .iter()
            .map(|field| {
                Diagnostic::error(
                    &format!("{path}/{field}"),
                    "value.required",
                    "Required field is missing",
                )
            })
            .collect();
        reject(&design, &expected);
    }
}

#[test]
fn embedded_step_budget_counts_each_definition_once() {
    let spec = Spec::of::<Reference>();
    let asset = |size: usize| {
        let mut step = Reference::default().step;
        step.push_str(&" ".repeat(size - step.len()));
        assert_eq!(step.len(), size);
        let design = Design::new(&Reference::import(step));
        assert_eq!(spec.validate(&design), []);
        design
    };
    // The spacer definition has two occurrences. The plate remains printable.
    let mut doc = v2::Document::default();
    doc.definitions[1].reference = true;
    doc.definitions[1].component = asset(256 * 1024);
    doc.definitions[2].component = asset(128 * 1024);
    let exact = Design::new(&doc);
    assert_eq!(validate(&exact), []);
    assert_eq!(v2::Document::migrate(&exact).unwrap(), exact);

    doc.definitions[2].component = asset(128 * 1024 + 1);
    reject(
        &Design::new(&doc),
        &[Diagnostic::error(
            "/definitions/2",
            "assembly.assets",
            "Limit embedded STEP sources to 384 KiB per design.",
        )],
    );
}

#[cfg(feature = "kernel")]
#[test]
fn direct_v1_build_rejects_v2_components_before_construction() {
    use cad_kit::{Build, BuildCache};
    let mut cache = BuildCache::default();
    for (component, reference) in [
        (Design::new(&Reference::default()), true),
        (Design::new(&cad_solid::Document::default()), false),
    ] {
        let mut doc = Document::default();
        doc.definitions[0].component = component;
        doc.definitions[0].reference = reference;
        v2::Document::from(doc.clone())
            .build_cached(&mut cache)
            .unwrap();
        for result in [doc.build(), doc.build_cached(&mut cache)] {
            assert_eq!(
                result.err().unwrap().to_string(),
                format!("/definitions: {}", requires_v2().message)
            );
        }
    }
}

#[cfg(feature = "kernel")]
#[test]
fn warm_step_cache_tracks_validated_bytes_and_keeps_exports_printable() -> anyhow::Result<()> {
    use cad_documents::generate_cached;
    use cad_kit::{BuildCache, Quality};
    use cadrum::{DVec3, Solid};

    let mut cache = BuildCache::default();
    let mut run =
        |d: &Design, revision| generate_cached(d, revision, Quality::Preview, || 0., &mut cache);
    let mut design: Design =
        serde_json::from_str(include_str!("../../../examples/reference.json"))?;
    let cold = run(&design, 1).unwrap();
    assert_eq!(cold.manifest["cache"]["solid_builds"], 2);
    let origin = |job: &cad_kit::Job| DVec3::from(job.assembly.instances[1].pose.translation);
    assert!(origin(&cold).distance(DVec3::new(12., 24., 15.)) < 1e-10);

    // The fixture rotates the manual frame's local +X onto world +Y.
    design.parameters["definitions"][0]["component"]["parameters"]["translation"][0] = json!(7.);
    let moved = run(&design, 2).unwrap();
    assert_eq!(moved.manifest["cache"]["solid_builds"], 0);
    assert_eq!(moved.manifest["cache"]["solid_hits"], 2);
    assert_eq!(moved.manifest["cache"]["mesh_hits"], 2);
    assert!(origin(&moved).distance(DVec3::new(12., 27., 15.)) < 1e-10);

    let mut wrong = design.clone();
    wrong.parameters["definitions"][0]["component"]["model_version"] = json!(2);
    assert_eq!(
        run(&wrong, 3).err().unwrap(),
        [wrong_model_version("STEP reference", 1)]
    );

    // Change only STEP metadata, keeping the cached digest until re-import.
    let mut reference: Reference = serde_json::from_value(
        design.parameters["definitions"][0]["component"]["parameters"].clone(),
    )?;
    reference.step = reference.step.replacen("Clipped wedge", "Clipped Wedge", 1);
    design.parameters["definitions"][0]["component"] = json!(Design::new(&reference));
    assert_eq!(
        run(&design, 4).err().unwrap(),
        [Diagnostic::error(
            "/definitions/0/component/parameters/sha256",
            "reference.digest",
            "STEP content differs from its SHA-256. Restore the original or re-import it.",
        )]
    );
    let imported = Reference {
        translation: reference.translation,
        rotation: reference.rotation,
        ..Reference::import(reference.step)
    };
    assert_ne!(imported.sha256, reference.sha256);
    design.parameters["definitions"][0]["component"] = json!(Design::new(&imported));
    let changed = run(&design, 5).unwrap();
    assert_eq!(changed.manifest["cache"]["solid_builds"], 1);
    assert_eq!(changed.manifest["cache"]["solid_hits"], 1);
    assert_eq!(changed.manifest["cache"]["mesh_hits"], 1);
    assert_eq!(origin(&changed), origin(&moved));

    let warm = run(&design, 6).unwrap();
    assert_eq!(warm.manifest["cache"]["solid_hits"], 2);
    assert_eq!(warm.scene.bodies().len(), 2);
    assert!(warm.assembly.parts[0].reference);
    for ext in ["step", "stl", "glb", "3mf", "zip", "manifest", "json"] {
        assert_eq!(
            warm.export(ext, Some("fixture")).unwrap_err().to_string(),
            "reference part cannot be exported: fixture"
        );
    }
    let saved: Design = serde_json::from_slice(&warm.export("json", None)?)?;
    assert_eq!(saved, design);
    let manifest: serde_json::Value = serde_json::from_slice(&warm.export("manifest", None)?)?;
    let build = manifest["export"]["build"].as_array().unwrap();
    assert_eq!(build.len(), 1);
    assert_eq!(build[0]["part"], "washer");
    let step = warm.export("step", None)?;
    let solids = Solid::read_step(&mut step.as_slice(), Default::default())?;
    assert_eq!(solids.len(), 1);
    let center = origin(&warm) + DVec3::new(0., -1., 4.).normalize();
    assert!(solids[0].center().distance(center) < 1e-6);
    Ok(())
}
