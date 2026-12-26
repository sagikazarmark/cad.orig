use cad_documents::solid_inputs::package::{MAX_BYTES, Publication, Template};
use parameters::Design;
use serde_json::{Value, json};

const PLATE: &str = include_str!("../../../examples/templates/mount.json");

fn fixture() -> Value {
    serde_json::from_str(PLATE).unwrap()
}

fn reject(bytes: &[u8]) -> parameters::Diagnostic {
    Template::read(bytes)
        .err()
        .expect("invalid package accepted")
}

#[test]
fn publication_exposes_eligible_lengths_and_rechecks_the_frozen_copy() {
    let wire = fixture();
    let design: Design = serde_json::from_value(wire["design"].clone()).unwrap();
    let choices = Publication::choices(&design).unwrap();
    assert_eq!(
        choices.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(),
        ["width", "height", "depth", "y", "dia"]
    );
    assert_eq!(choices[0].2, 80.);
    assert!(Publication::choices(&Design::new(&cad_solid::Document::default())).is_err());
    let mut publication = Publication {
        identity: serde_json::from_value(wire["identity"].clone()).unwrap(),
        name: wire["name"].as_str().unwrap().into(),
        description: wire["description"].as_str().unwrap().into(),
        notice: wire["notice"].as_str().unwrap().into(),
        fields: serde_json::from_value(wire["fields"].clone()).unwrap(),
        presets: serde_json::from_value(wire["presets"].clone()).unwrap(),
    };
    publication.fields[0].label = "Rail length".into();
    publication.fields.reverse();
    let template = publication.clone().compile(&design).unwrap();
    let saved = template.variant(template.initial()).unwrap();
    let reopened = Template::read(&saved).unwrap();
    let inputs = reopened.inputs();
    let d = inputs.descriptor();
    assert_eq!(d.field_order[0], "diameter");
    assert_eq!(d.schema["properties"]["span"]["title"], "Rail length");
    let wide = inputs.evaluate(&d.presets[0].values, None).unwrap();
    assert_eq!(wide.derived_mm[0].1, 88.);
    assert_eq!(serde_json::to_value(&design).unwrap(), wire["design"]);
    let mut invalid = publication.clone();
    invalid.fields[3].parameter = "x".into();
    assert!(invalid.compile(&design).is_err());
    let mut invalid = publication.clone();
    invalid.fields[3].maximum = 90.;
    assert!(invalid.compile(&design).is_err());
    publication.presets[0].values["x"] = json!(7);
    assert!(publication.compile(&design).is_err());
}

#[test]
fn template_projects_the_original_plate_and_checks_edits() {
    let plate = Template::read(PLATE.as_bytes()).unwrap();
    let native: Value =
        serde_json::from_str(include_str!("../../../examples/sketch/mount.json")).unwrap();
    assert_eq!(fixture()["design"], native);
    let inputs = plate.inputs();
    let d = inputs.descriptor();
    assert_eq!(d.field_order, ["span", "height", "thickness", "diameter"]);
    assert_eq!(plate.initial(), &d.defaults);
    assert_eq!(d.defaults["span"], json!(80.));
    assert_eq!(d.schema["properties"]["span"]["maximum"], json!(200.));
    assert_eq!(d.schema["properties"]["thickness"]["x-step"], json!(0.5));
    assert_eq!(plate.notice(), fixture()["notice"]);
    let wide = inputs.evaluate(&d.presets[0].values, None).unwrap();
    assert_eq!(wide.derived_mm, [("Bore center U".into(), 88.)]);
    assert_eq!(wide.overrides, json!({"span":100.}));
    for (width, code) in [
        (9, "binding.range"),
        (12, "sketch.branch"),
        (14, "profile.clearance"),
        (201, "binding.range"),
    ] {
        let mut values = d.defaults.clone();
        values["span"] = width.into();
        let issue = inputs.evaluate(&values, None).unwrap_err();
        assert_eq!(issue.code, code);
        assert_eq!(issue.path, "/span");
        assert!(plate.variant(&values).is_err());
    }
}

#[test]
fn template_variant_freezes_construction_even_if_identity_is_reused() {
    let mut wire = fixture();
    wire["overrides"] = json!({"thickness":7});
    let plate = Template::read(wire.to_string().as_bytes()).unwrap();
    assert_eq!(plate.initial()["thickness"], 7);
    let mut values = plate.inputs().descriptor().defaults.clone();
    values["span"] = json!(100.25);
    let saved = plate.variant(&values).unwrap();
    let encoded: Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(encoded["overrides"], json!({"span":100.25}));
    assert_eq!(encoded["design"], wire["design"]);
    wire["design"]["parameters"]["parameters"][3]["expr"]["binary"]["right"]["literal"]["value"] =
        json!(15);
    wire["fields"][0]["label"] = json!("Renamed");
    let changed = Template::read(wire.to_string().as_bytes()).unwrap();
    let reopened = Template::read(&saved).unwrap();
    assert_eq!(
        changed.inputs().descriptor().identity,
        reopened.inputs().descriptor().identity
    );
    assert_eq!(
        changed.inputs().evaluate(&values, None).unwrap().derived_mm[0].1,
        85.25
    );
    let restored = reopened
        .inputs()
        .evaluate(reopened.initial(), None)
        .unwrap();
    assert_eq!(restored.derived_mm[0].1, 88.25);
    assert_eq!(
        restored.design,
        plate.inputs().evaluate(&values, None).unwrap().design
    );
    assert_eq!(reopened.notice(), plate.notice());
}

#[test]
fn template_raw_reader_rejects_duplicate_members_and_excess_input() {
    for (before, after) in [
        (r#""version": 1"#, r#""version":1,"vers\u0069on":1"#),
        (r#""key":"span""#, r#""key":"span","key":"alias""#),
        (r#""value":80"#, r#""value":80,"value":70"#),
        (
            r#""overrides": {}"#,
            r#""overrides":{"span":80,"span":100}"#,
        ),
    ] {
        let raw = PLATE.replacen(before, after, 1);
        assert_eq!(reject(raw.as_bytes()).code, "doc.duplicate");
    }
    let raw = format!("{PLATE}{}", " ".repeat(MAX_BYTES - PLATE.len()));
    assert!(Template::read(raw.as_bytes()).is_ok());
    assert_eq!(reject(format!("{raw} ").as_bytes()).code, "budget.bytes");
    reject(format!("{PLATE} {{}}").as_bytes());
    reject(
        PLATE
            .replacen("\"step\":1}", "\"step\":1e500}", 1)
            .as_bytes(),
    );
}

#[test]
fn template_rejects_bad_metadata_unbound_fields_presets_and_overrides() {
    for (path, bad) in [
        ("/kind", json!("project")),
        ("/version", json!(2)),
        ("/design/model_version", json!(3)),
        ("/identity", json!(["examples", "mount", "1"])),
        ("/identity/revision", json!(" ")),
        ("/notice", json!("")),
        ("/fields", json!([])),
        ("/fields/0/key", json!("height")),
        ("/fields/0/parameter", json!("x")),
        ("/fields/0/parameter", json!("missing")),
        ("/fields/0/parameter", json!("depth")),
        ("/fields/0/unit", json!("deg")),
        ("/fields/0/unit", json!({"mm":null})),
        ("/fields/0/minimum", json!(90)),
        ("/fields/0/maximum", json!(5)),
        ("/fields/0/step", json!(0)),
        ("/fields/0/step", json!(1e-30)),
        ("/presets/0/name", json!("Compact")),
        ("/presets/0/values", json!({"span":100})),
        ("/presets/0/values/span", json!(12)),
        ("/presets/0/values/span", json!(201)),
        ("/overrides", json!({"x":100})),
        ("/overrides", json!({"span":201})),
        ("/overrides", json!({"span":12})),
        ("/overrides", json!({"diameter":"8"})),
        ("/overrides", json!({"width":100})),
        ("/overrides", json!([])),
    ] {
        let mut wire = fixture();
        *wire.pointer_mut(path).unwrap() = bad;
        assert!(
            Template::read(wire.to_string().as_bytes()).is_err(),
            "{path}"
        );
    }
    for path in ["", "/fields/0", "/identity", "/presets/1", "/design"] {
        let mut wire = fixture();
        wire.pointer_mut(path).unwrap()["$ref"] = json!("https://example.invalid/");
        reject(wire.to_string().as_bytes());
    }
    let mut wire = fixture();
    wire["presets"] = json!(vec![wire["presets"][0].clone(); 17]);
    reject(wire.to_string().as_bytes());
}

#[test]
fn template_requires_supported_native_construction() {
    let mut wire = fixture();
    let catalog = cad_documents::catalog();
    for model in [
        "washer",
        "gridfinity-layout",
        "modular-subrack",
        "nuc-rackmount",
        "assembly",
    ] {
        wire["design"] = json!(catalog.iter().find(|s| s.id == model).unwrap().defaults);
        assert_eq!(reject(wire.to_string().as_bytes()).code, "model.unknown");
    }
    wire["design"] = json!(Design::new(&cad_assembly::reference::Reference::default()));
    assert_eq!(reject(wire.to_string().as_bytes()).code, "model.unknown");
    wire["design"] = json!(Design::new(&cad_solid::Document::default()));
    wire["fields"].as_array_mut().unwrap().truncate(1);
    wire["fields"][0]["parameter"] = json!("size");
    wire["presets"] = json!([]);
    assert_eq!(
        reject(wire.to_string().as_bytes()).path,
        "/design/parameters/history/0"
    );
    let mut wire = fixture();
    wire["design"]["parameters"]["parameters"].as_array_mut().unwrap().push(json!({
        "id":"unused","symbol":"unused","label":"Loose","expr":{"literal":{"unit":"mm","value":70}}
    }));
    wire["fields"][0]["parameter"] = json!("unused");
    assert_eq!(reject(wire.to_string().as_bytes()).path, "/fields/0");
}

#[cfg(feature = "kernel")]
#[test]
fn template_builds_defaults_all_presets_and_a_reopened_variant() {
    let plate = Template::read(PLATE.as_bytes()).unwrap();
    let inputs = plate.inputs();
    let d = inputs.descriptor();
    let mut variant = d.defaults.clone();
    variant["span"] = json!(90.5);
    variant["thickness"] = json!(7.5);
    let reopened = Template::read(&plate.variant(&variant).unwrap()).unwrap();
    for (i, (model, values)) in [
        (inputs, &d.defaults),
        (inputs, &d.presets[0].values),
        (inputs, &d.presets[1].values),
        (reopened.inputs(), reopened.initial()),
    ]
    .into_iter()
    .enumerate()
    {
        let checked = model.evaluate(values, None).unwrap();
        let job = cad_documents::generate(
            &checked.design,
            i as u32 + 1,
            cad_kit::Quality::Preview,
            || 0.,
        )
        .unwrap();
        let mm = |key: &str| values[key].as_f64().unwrap();
        let volume = (mm("span") * mm("height")
            - std::f64::consts::PI * (mm("diameter") / 2.).powi(2))
            * mm("thickness");
        assert!((job.manifest["parts"][0]["volume_mm3"].as_f64().unwrap() - volume).abs() < 1e-6);
        assert_eq!(job.scene.bodies().len(), 1);
        assert_eq!(mm("span") - checked.derived_mm[0].1, 12.);
    }
}
