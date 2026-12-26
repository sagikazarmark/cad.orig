use super::*;
use cad_assembly::v2::Attachment;
use parameters::{Design, Parameters};
use serde_json::json;

#[cfg(feature = "kernel")]
mod kernel;

const ATTACHED: &str = include_str!("../../../../../examples/attached.json");
const CHAIN: &str = include_str!("../../../../../examples/chain.json");

#[test]
fn construction_frames_reject_shape_substitution_and_missing_members() {
    let part: Design =
        serde_json::from_str(include_str!("../../../../../examples/solid/plate.json")).unwrap();
    let mut doc = Document::snapshot(part.clone()).unwrap();
    let mut child = doc.instances[0].clone();
    child.id = "child".into();
    let key = doc
        .anchors(0)
        .into_iter()
        .find(|(k, _)| k.contains(".tool/") && k.contains("/1/1:"))
        .unwrap()
        .0;
    child.attachment = Some(Attachment {
        parent: "first".into(),
        parent_anchor: key,
        child_anchor: "part:v2:datum.xy".into(),
    });
    doc.instances[0].rotation[2] = 90.;
    doc.instances.push(child);
    let poses = doc.resolve().unwrap();
    near(poses[1].vector([1., 0., 0.]), [0., 1., 0.]);
    for parent in [false, true] {
        let mut stale = doc.clone();
        let a = stale.instances[1].attachment.as_mut().unwrap();
        let key = if parent {
            &mut a.parent_anchor
        } else {
            &mut a.child_anchor
        };
        *key = key.replace("part:v2:", "part:v1:");
        assert_eq!(stale.resolve().unwrap_err()[0].code, "assembly.anchor");
    }
    let mut stale = doc.clone();
    stale.definitions[0].component.model_version = 1;
    assert_eq!(
        stale.replaced("body", part.clone()).unwrap_err()[0].code,
        "model.version"
    );
    assert_eq!(stale.definitions[0].component.model_version, 1);
    let mut edited = part.clone();
    edited.parameters["history"][0]["label"] = json!("Blank");
    let fork = doc.edit_snapshot("child", true, edited.clone()).unwrap();
    assert_eq!(fork.definitions.len(), 2);
    assert_eq!(fork.definitions[0].component, part);
    assert_eq!(fork.definitions[1].component, edited);
    near(
        fork.resolve().unwrap()[1].translation(),
        poses[1].translation(),
    );
    let shared = doc.edit_snapshot("first", false, edited.clone()).unwrap();
    assert_eq!(shared.definitions.len(), 1);
    assert_eq!(shared.definitions[0].component, edited);
    assert!(doc.edit_snapshot("unknown", false, part.clone()).is_err());
    assert!(doc.replaced("body", edited).is_ok());
    let mut suppressed = part.clone();
    suppressed.parameters["history"]
        .as_array_mut()
        .unwrap()
        .last_mut()
        .unwrap()["suppressed"] = json!(true);
    for fork in [true, false] {
        assert_eq!(
            doc.edit_snapshot("first", fork, suppressed.clone())
                .unwrap_err()[0]
                .code,
            "assembly.anchor"
        );
        assert_eq!(doc.definitions.len(), 1);
        assert_eq!(doc.definitions[0].component, part);
    }
    let errors = doc.replaced("body", suppressed).unwrap_err();
    assert_eq!(errors[0].code, "assembly.anchor");
    assert!(
        doc.replaced("body", Design::new(&cad_solid::Document::default()))
            .is_err()
    );
    assert!(doc.replaced("body", Design::new(&doc)).is_err());
    let mut legacy = super::super::Document::default();
    legacy.definitions[0].component = part;
    assert!(
        legacy
            .validate()
            .iter()
            .any(|e| e.code == "assembly.component")
    );
}

fn sample(text: &str) -> Document {
    let d: Design = serde_json::from_str(text).unwrap();
    assert_eq!(Document::migrate(&d).unwrap(), d);
    let doc = parameters::decode::<Document>(&d.parameters).unwrap();
    assert_eq!(Design::new(&doc), d);
    doc
}

fn near(got: [f64; 3], expected: [f64; 3]) {
    for (x, y) in got.into_iter().zip(expected) {
        assert!((x - y).abs() < 1e-10, "{got:?} vs {expected:?}");
    }
}

#[test]
fn migration_is_explicit_validated_and_idempotent() {
    let mut mount = Design::new(&super::super::Document::default());
    let catalog = crate::catalog();
    let recipes: Vec<_> = catalog.iter().filter(|s| s.id == "assembly").collect();
    assert_eq!(recipes.len(), 1);
    assert_eq!(recipes[0].version, 2);
    assert_eq!(recipes[0].defaults, Document::migrate(&mount).unwrap());
    for angle in [-360., -45.125, 0., 270., 360.] {
        mount.parameters["instances"][0]["rotation"] = json!(angle);
        assert!(crate::validate(&mount).is_empty());
        let current = Document::migrate(&mount).unwrap();
        assert_eq!(current.model_version, 2);
        assert_eq!(Document::migrate(&current).unwrap(), current);
        assert!(crate::validate(&current).is_empty());
        let mut expected = mount.parameters.clone();
        for item in expected["instances"].as_array_mut().unwrap() {
            item["rotation"] = json!([0., 0., item["rotation"]]);
        }
        assert_eq!(current.parameters, expected);
    }
    for version in [0, 3, 99] {
        mount.model_version = version;
        assert_eq!(crate::validate(&mount)[0].code, "model.version");
        assert_eq!(
            Document::migrate(&mount).unwrap_err()[0].path,
            "/model_version"
        );
    }
    mount.model_version = 1;
    mount.parameters["instances"][0]["rotation"] = json!(-361);
    assert_eq!(
        Document::migrate(&mount).unwrap_err()[0].path,
        "/instances/0/rotation"
    );
    mount.format_version = 2;
    assert_eq!(
        Document::migrate(&mount).unwrap_err()[0].code,
        "format.version"
    );
    assert_eq!(
        Document::migrate(&generators::primitives::components()[0].defaults).unwrap_err()[0].code,
        "model.unknown"
    );
}

#[test]
fn attachments_track_edits_and_detach_in_place() {
    let mut doc = sample(ATTACHED);
    let original = doc.resolve().unwrap();
    assert_eq!(original, Document::default().resolve().unwrap());
    assert_eq!(original[1].translation(), [-24., 0., 4.]);
    assert_eq!(original[2].translation(), [24., 0., 4.]);
    let plate = &mut doc.definitions[0].component.parameters;
    plate["spacing"] = json!(52.);
    plate["thickness"] = json!(5.);
    assert_eq!(doc.anchors(0)[0].0, "left_hole");
    assert_eq!(doc.anchors(0)[0].1.translation(), [-26., 0., 5.]);
    assert_eq!(doc.anchors(1)[1].1.translation(), [0., 0., 2.]);
    assert_eq!(doc.anchors(3)[1].1.translation(), [0., 0., 6.]);
    assert!(doc.anchors(4).is_empty());
    doc.instances[0].translation = [10., 20., 30.];
    doc.instances[0].rotation = [90., 0., 90.];
    let moved = doc.resolve().unwrap();
    near(moved[1].translation(), [15., -6., 30.]);
    near(moved[2].translation(), [15., 46., 30.]);
    near(moved[2].vector([0., 0., 1.]), [1., 0., 0.]);
    assert_eq!(moved[3], original[3]);
    let undo = doc.clone();
    doc.instances[1].attachment = None;
    doc.instances[1].translation = moved[1].translation();
    doc.instances[1].rotation = moved[1].degrees();
    doc.instances[0].translation[1] += 5.;
    let detached = doc.resolve().unwrap();
    near(
        detached[1].point([2., 3., 4.]),
        moved[1].point([2., 3., 4.]),
    );
    near(detached[2].translation(), [15., 51., 30.]);
    assert_eq!(undo.resolve().unwrap(), moved);
}

#[test]
fn child_anchor_inverse_and_offsets_are_in_the_correct_frames() {
    let mut doc = sample(CHAIN);
    let poses = doc.resolve().unwrap();
    // Rz(90) Rx(90) maps (x,y,z) to (z,x,y); the upper spacer's
    // quarter turn then maps (x,y,z) to (z,-y,x).
    near(poses[1].translation(), [14., -4., 30.]);
    near(poses[2].translation(), [16., -4., 30.]);
    near(poses[3].translation(), [18., -4., 6.]);
    near(poses[3].point([24., 0., 4.]), [22., -4., 30.]);
    near(poses[3].vector([1., 2., 3.]), [3., -2., 1.]);
    doc.instances.reverse();
    doc.definitions.reverse();
    assert_eq!(
        doc.resolve().unwrap(),
        poses.into_iter().rev().collect::<Vec<_>>()
    );
    doc.instances[0].translation = [1., 2., 7.];
    doc.instances[0].rotation = [90., 0., 0.];
    let cap = doc.resolve().unwrap()[0];
    near(cap.point([24., 0., 4.]), [25., -6., 31.]);
    near(cap.vector([0., 0., 1.]), [0., 1., 0.]);
    doc.definitions[0].component.parameters["thickness"] = json!(3.);
    near(
        doc.resolve().unwrap()[0].point([24., 0., 4.]),
        [27., -6., 31.],
    );
}

#[test]
fn invalid_graph_has_field_paths_and_dependency_trace() {
    let mut doc = sample(CHAIN);
    doc.instances.reverse();
    let valid = doc.resolve().unwrap();
    for (field, value, code) in [
        ("parent", "missing", "assembly.parent"),
        ("parent", "upper", "assembly.self"),
        ("parent_anchor", "left_hole", "assembly.anchor"),
        ("child_anchor", "top", "assembly.anchor"),
    ] {
        let mut d = Design::new(&doc);
        d.parameters["instances"][1]["attachment"][field] = json!(value);
        let errors = Document::migrate(&d).unwrap_err();
        assert_eq!(errors, crate::validate(&d));
        assert_eq!(errors[0].path, format!("/instances/1/attachment/{field}"));
        assert_eq!(errors[0].code, code);
        assert!(errors[0].message.contains("cap → upper →"));
    }
    doc.instances[3].attachment = Some(Attachment {
        parent: "cap".into(),
        parent_anchor: "left_hole".into(),
        child_anchor: "right_hole".into(),
    });
    let cycle = doc.resolve().unwrap_err();
    assert_eq!(cycle[0].code, "assembly.cycle");
    assert_eq!(cycle[0].path, "/instances/3/attachment/parent");
    assert!(
        cycle[0]
            .message
            .contains("cap → upper → lower → base → cap")
    );
    doc.instances[3].attachment = None;
    assert_eq!(doc.resolve().unwrap(), valid);
    doc.instances[3].translation[0] = 999.;
    assert_eq!(doc.resolve().unwrap_err()[0].code, "assembly.extent");
}

#[test]
fn reject_bad_fields_before_resolving() {
    let mut doc = sample(ATTACHED);
    for (path, value) in [
        ("/instances/1/rotation", json!(1)),
        ("/instances/0/rotation/2", json!(-361.)),
        ("/instances/2/translation", json!([1., 2.])),
        ("/instances/1/attachment/parent", json!(null)),
        ("/instances/1/definition", json!("absent")),
        ("/definitions/0/component/parameters/spacing", json!(66.)),
    ] {
        let mut d = Design::new(&doc);
        *d.parameters.pointer_mut(path).unwrap() = value;
        assert_eq!(Document::migrate(&d).unwrap_err()[0].path, path);
    }
    doc.instances[1].translation[0] = f64::NAN;
    doc.instances[2].rotation[2] = f64::INFINITY;
    let issues = doc.resolve().unwrap_err();
    assert_eq!(issues[0].path, "/instances/1/translation/0");
    assert_eq!(issues[1].path, "/instances/2/rotation/2");
    doc.definitions[0].component.parameters["spacing"] = json!(66.);
    assert!(doc.anchors(0).is_empty());
}
