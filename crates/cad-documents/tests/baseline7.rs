//! M7.0 public catalog and input contracts, captured at ec73ab6.
//! devenv shell -- cargo test --locked --release -p cad-documents --test baseline7
use cad_documents::{assembly, catalog, families, family, supports_materialize, validate};
use parameters::{Design, Diagnostic};
use serde::Deserialize;
use serde_json::{Map, Value, json};

#[path = "baseline7/raw.rs"]
mod raw;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    version: u32,
    name: String,
    family: String,
    defaults: Value,
    // Ordered (label, top-level replacements) against the frozen defaults.
    presets: Vec<(String, Map<String, Value>)>,
}

fn baseline() -> Vec<Entry> {
    serde_json::from_str(include_str!("baseline7/catalog.json")).unwrap()
}

impl Entry {
    fn design(&self) -> Design {
        Design {
            format_version: 1,
            model: self.id.clone(),
            model_version: self.version,
            parameters: self.defaults.clone(),
        }
    }
}

#[test]
fn catalog_order_versions_and_families() {
    assert_eq!(families(), ["Assembly", "Gridfinity", "Parts", "Rack"]);
    let specs = catalog();
    let expected = baseline();
    assert_eq!(
        specs.iter().map(|s| s.id).collect::<Vec<_>>(),
        expected.iter().map(|e| e.id.as_str()).collect::<Vec<_>>()
    );
    for (spec, entry) in specs.iter().zip(expected) {
        assert_eq!(spec.version, entry.version, "{}", spec.id);
        assert_eq!(spec.name, entry.name, "{}", spec.id);
        assert_eq!(family(spec.id), Some(entry.family.as_str()), "{}", spec.id);
        assert_eq!(
            supports_materialize(spec.id),
            matches!(spec.id, "modular-subrack" | "gridfinity-layout"),
            "{}",
            spec.id
        );
    }
}

#[test]
fn catalog_defaults_schema_and_ordered_presets() {
    let specs = catalog();
    let expected = baseline();
    assert_eq!(specs.len(), expected.len());
    for (spec, entry) in specs.iter().zip(expected) {
        let default = entry.design();
        assert_eq!(spec.defaults, default, "{}", spec.id);
        assert_eq!(spec.schema["default"], default.parameters, "{}", spec.id);
        assert_eq!(spec.presets.len(), entry.presets.len(), "{}", spec.id);
        for ((label, actual), (expected, fields)) in spec.presets.iter().zip(entry.presets) {
            assert_eq!(label, &expected, "{}", spec.id);
            let mut preset = default.clone();
            preset.parameters.as_object_mut().unwrap().extend(fields);
            assert_eq!(actual, &preset, "{}: {label}", spec.id);
        }
    }
}

#[test]
fn default_and_preset_diagnostics() {
    let study = |message: &str| Diagnostic::warning("", "subrack.study", message);
    for spec in catalog() {
        let cases = std::iter::once(("default", &spec.defaults))
            .chain(spec.presets.iter().map(|(name, d)| (name.as_str(), d)));
        for (case, design) in cases {
            let mut expected = Vec::new();
            if spec.id == "modular-subrack" {
                expected.push(study(
                    "Nominal fit only. No load or retention qualification.",
                ));
                if case == "Fit coupon" {
                    expected.push(study(
                        "P1-derived screen only, not P2. Field settings retained for return.",
                    ));
                } else {
                    expected.push(study(
                        "420 mm rail exceeds A1. Upper and lower bands are references. Fillers reserve space only.",
                    ));
                    expected.push(study(
                        "Rear capture, upper restraint, lift, guide insertion, drag, cables and door clearance unresolved.",
                    ));
                }
            }
            assert_eq!(validate(design), expected, "{}: {case}", spec.id);
        }
    }
}

#[test]
fn catalog_rejects_wrong_versions_before_parameters() {
    for entry in baseline() {
        let mut d = entry.design();
        d.parameters = Value::Null;
        for version in [0, entry.version + 1]
            .into_iter()
            .chain((entry.id == "solid-part").then_some(1))
        {
            d.model_version = version;
            let wrong_model = Diagnostic::error(
                "/model_version",
                "model.version",
                format!("{} requires version {}", entry.name, entry.version),
            );
            d.format_version = 1;
            assert_eq!(validate(&d), std::slice::from_ref(&wrong_model), "{d:?}");
            d.format_version = 2;
            assert_eq!(
                validate(&d),
                [
                    Diagnostic::error(
                        "/format_version",
                        "format.version",
                        "Only design format 1 is supported",
                    ),
                    wrong_model,
                ],
                "{d:?}"
            );
        }
    }
}

#[test]
fn add_menu_is_ordered_and_distinct_from_internal_components() {
    let menu = cad_documents::assembly::components();
    assert_eq!(
        menu.iter().map(|s| (s.id, s.version)).collect::<Vec<_>>(),
        [("plate", 1), ("washer", 1)]
    );
    let mount = baseline().into_iter().find(|e| e.id == "assembly").unwrap();
    for (index, spec) in menu.iter().enumerate() {
        assert_eq!(
            json!(spec.defaults),
            mount.defaults["definitions"][index]["component"]
        );
        assert!(spec.presets.is_empty());
    }
}

fn nested(component: &Design, reference: bool, version: u32) -> Vec<Diagnostic> {
    // A second printable definition stays in the assembly even for references.
    let mut mount = assembly::Document::default();
    mount.definitions[0].component = component.clone();
    mount.definitions[0].reference = reference;
    let design = match version {
        1 => Design::new(&mount),
        2 => Design::new(&assembly::v2::Document::from(mount)),
        _ => unreachable!(),
    };
    assert_eq!(design.model_version, version);
    validate(&design)
}

#[test]
fn assembly_v1_and_v2_component_allowlists() {
    let internal = |model: &str, parameters| Design {
        format_version: 1,
        model: model.into(),
        model_version: 1,
        parameters,
    };
    let step = Design::new(&cad_assembly::reference::Reference::default());
    assert_eq!(
        (step.model.as_str(), step.model_version),
        ("step-reference", 1)
    );
    let mut candidates: Vec<_> = baseline().iter().map(Entry::design).collect();
    candidates.extend([
        generators::primitives::components().remove(0).defaults,
        internal("subrack-part", json!({"kind":"Key"})),
        internal("subrack-part", json!({"kind":"Device","width":20})),
        step,
        internal("unknown", json!({})),
    ]);
    for d in candidates {
        let model = d.model.as_str();
        let reference = model == "step-reference"
            || (model == "subrack-part" && d.parameters["kind"] == "Device");
        assert_eq!(assembly::reference_only(&d), reference, "{model}");
        if matches!(
            model,
            "plate" | "subrack-part" | "step-reference" | "unknown"
        ) {
            assert_eq!(family(model), None);
            assert_eq!(
                validate(&d),
                [Diagnostic::error(
                    "/model",
                    "model.unknown",
                    format!("Unknown model: {model}")
                )]
            );
        }
        for version in [1, 2] {
            let expected = match model {
                "plate" | "washer" | "gridfinity-bin" | "gridfinity-baseplate" | "subrack-part" => {
                    vec![]
                }
                "step-reference" | "solid-part" if version == 2 => vec![],
                "step-reference" | "solid-part" => vec![Diagnostic::error(
                    "/definitions",
                    "assembly.component",
                    "STEP references and part snapshots require assembly version 2.",
                )],
                _ => vec![Diagnostic::error(
                    "/definitions/0/component/model",
                    "assembly.component",
                    "Unsupported component type.",
                )],
            };
            assert_eq!(
                nested(&d, reference, version),
                expected,
                "{model} in v{version}"
            );
        }
        if reference {
            let message = if model == "step-reference" {
                "An imported STEP component must be reference only."
            } else {
                "Study envelopes must remain reference only."
            };
            assert_eq!(
                nested(&d, false, 2),
                [Diagnostic::error(
                    "/definitions/0/reference",
                    "assembly.reference",
                    message
                )]
            );
        }
    }
}

#[test]
fn washer_decimal_wall_through_raw_and_nested_validation() {
    for (outside, valid) in [
        ("4.099999999999999", false),
        ("4.1", true),
        ("4.1000000000000005", true),
    ] {
        let input = format!(
            r#"{{
            "format_version":1,"model":"washer","model_version":1,
            "parameters":{{"bore":2.1,"outside_diameter":{outside},"thickness":2}}
        }}"#
        );
        cad_input::preflight(input.as_bytes(), cad_input::DESIGN_BYTES).unwrap();
        let d: Design = serde_json::from_str(&input).unwrap();
        let expected = |path| {
            if valid {
                vec![]
            } else {
                vec![Diagnostic::error(
                    path,
                    "washer.wall",
                    "Leave at least 1 mm of radial wall.",
                )]
            }
        };
        assert_eq!(validate(&d), expected("/bore"), "{outside}");
        for version in [1, 2] {
            assert_eq!(
                nested(&d, false, version),
                expected("/definitions/0/component/parameters/bore"),
                "{outside} in v{version}"
            );
        }
    }
}
