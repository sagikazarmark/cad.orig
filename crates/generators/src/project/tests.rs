use super::*;
use serde_json::json;

fn id(n: usize) -> String {
    format!("{n:032x}")
}
fn rack() -> Project {
    Project::new(
        id(0),
        "Rack",
        id(1),
        "Same",
        Design::new(&crate::subrack::Subrack::default()),
    )
    .unwrap()
}
fn bytes(p: &Project) -> Vec<u8> {
    serde_json::to_vec(p).unwrap()
}

#[test]
fn independent_copies_and_historical_sources() {
    let mut p = rack();
    p.derive(id(2), "Same", Kind::Variant).unwrap();
    let mut d = p.current().design.clone();
    d.parameters["fit"]["channel_dmm"] = 29.into();
    p.commit(d.clone()).unwrap();
    let changes = compare(&p.documents[0].design, &d).unwrap();
    assert_eq!(changes, ["/fit/channel_dmm: 2.8 → 2.9 mm"]);
    p.derive(id(3), "Assembly", Kind::Fork).unwrap();
    let fork = p.current().clone();
    assert_eq!(fork.origin.as_ref().unwrap().revision, 2);
    p.first();
    p.activate(&id(2)).unwrap();
    p.commit(p.live(&id(1)).unwrap().design.clone()).unwrap();
    p.rename("Updated").unwrap();
    p.trash(&id(2), true).unwrap();
    assert_eq!(p.current(), &fork);
    p.trash(&id(1), true).unwrap();
    assert!(p.trash(&id(3), true).is_err());
    assert_eq!(Project::parse(&bytes(&p)).unwrap(), p);
    p.trash(&id(2), false).unwrap();
    assert_eq!(p.live(&id(2)).unwrap().revision, 3);
}

#[test]
fn reject_bad_links_versions_and_inactive_design() {
    let mut p = rack();
    p.derive(id(2), "Same", Kind::Variant).unwrap();
    for (path, v) in [
        ("/project_version", json!(2)),
        ("/active", json!(id(4))),
        ("/documents/1/id", json!(id(1))),
        ("/documents/1/origin/revision", json!(2)),
        ("/documents/0/design/parameters/fit/nut_dmm", json!(100)),
        ("/documents/1/trashed", json!(true)),
    ] {
        let mut bad = json!(p);
        *bad.pointer_mut(path).unwrap() = v;
        assert!(
            Project::parse(&serde_json::to_vec(&bad).unwrap()).is_err(),
            "{path}"
        );
    }
}

#[test]
fn limits_and_legacy() {
    let mut p = rack();
    for n in 2..=MAX_DOCUMENTS {
        let legacy = serde_json::from_str(include_str!("../../../../examples/mount.json")).unwrap();
        p.add(id(n), "Mount", legacy).unwrap();
        assert_eq!(p.current().design.model_version, 2);
    }
    assert!(p.derive(id(9), "Too many", Kind::Variant).is_err());
    let mut raw = bytes(&p);
    raw.resize(PROJECT_BYTES, b' ');
    assert_eq!(Project::parse(&raw).unwrap(), p);
    raw.push(b' ');
    assert!(Project::parse(&raw).is_err());
    assert!(label(&"a".repeat(128)).is_ok());
    assert!(label(&"a".repeat(129)).is_err());
}

#[test]
fn stable_bays_and_absence() {
    let a = rack().current().design.clone();
    let mut b = a.clone();
    b.parameters["bays"].as_array_mut().unwrap().reverse();
    b.parameters["bays"][0]["slot"] = 6.into();
    let lines = compare(&a, &b).unwrap();
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().any(|l| l.starts_with("/bays/b/slot:")));
    let mut lines = vec![];
    diff(
        "",
        Some(&json!([1, null])),
        Some(&json!([1.0])),
        &Value::Null,
        &mut lines,
    );
    assert_eq!(lines, ["/1: null → absent "]);
}

#[test]
fn never_diff_raw_step_even_when_definition_added() {
    let mut d: Design =
        serde_json::from_str(include_str!("../../../../examples/reference.json")).unwrap();
    let old = rack();
    let mut p = old.clone();
    p.add(id(2), "Wedge", d.clone()).unwrap();
    assert_eq!(Project::parse(&bytes(&p)).unwrap(), p);
    let mut other = d.clone();
    other.parameters["definitions"] = json!([]);
    let lines = compare(&other, &d).unwrap().join("");
    assert!(lines.contains("bytes") && !lines.contains("ISO-10303"));
    let def = d.parameters["definitions"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|f| f["component"]["model"] == "step-reference")
        .unwrap();
    def["component"]["parameters"]["step"] = json!("bad");
    assert!(p.commit(d).is_err());
    assert_eq!(p.current().revision, 1);
}
