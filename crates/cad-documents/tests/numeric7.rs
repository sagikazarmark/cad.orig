//! M7.2: run unchanged with and without serde_json/arbitrary_precision.
use cad_documents::project::{Project, Writer};
use parameters::Design;
use serde_json::json;

// Keep the raw token intact until the project reader sees it.
fn project(diameter: &str) -> Result<Project, String> {
    let raw = r#"{
        "project_version":1,"id":"00000000000000000000000000000000",
        "name":"\u0024serde_json::private::Number","active":"11111111111111111111111111111111",
        "documents":[
            {"id":"11111111111111111111111111111111","name":"Active","revision":1,
             "origin":null,"trashed":false,
             "design":{"format_version":1,"model":"washer","model_version":1,
                       "parameters":{"outside_diameter":12,"bore":5.4,"thickness":2}}},
            {"id":"22222222222222222222222222222222","name":"Trash","revision":1,
             "origin":null,"trashed":true,
             "design":{"format_version":1,"model":"washer","model_version":1,
                       "parameters":{"outside_diameter":TOKEN,"bore":5.4,"thickness":2}}}
        ]}"#
    .replace("TOKEN", diameter);
    Project::parse(raw.as_bytes())
}

#[test]
fn hidden_washer_rejects_overflow_and_literal_number_objects() {
    for token in [
        "1e400",
        "-1e400",
        r#"{"$serde_json::private::Number":"12"}"#,
        r#"{"\u0024serde_json::private::Number":"12"}"#,
    ] {
        assert!(project(token).is_err(), "accepted {token}");
    }
}

#[test]
fn finite_diameters_and_marker_text_in_names_round_trip() {
    let mut writer = Writer::default();
    for (token, expected) in [
        ("12", json!(12)),
        ("12.0", json!(12.0)),
        ("1.25e1", json!(12.5)),
    ] {
        let p = project(token).unwrap();
        assert_eq!(p.name, "$serde_json::private::Number");
        assert_eq!(
            p.documents[1].design.parameters["outside_diameter"],
            expected
        );
        let bytes = serde_json::to_string(&p).unwrap();
        assert_eq!(p.encode().unwrap(), bytes);
        assert_eq!(writer.encode(&p).unwrap(), bytes);
        assert_eq!(Project::parse(bytes.as_bytes()).unwrap(), p);
    }
}

#[test]
fn cached_diameter_cannot_authorize_a_number_object_on_retry() {
    let mut writer = Writer::default();
    let mut p = project("12").unwrap();
    let good = p.encode().unwrap();
    assert_eq!(writer.encode(&p).unwrap(), good);

    let mut invalid = vec![json!({"$serde_json::private::Number":"12"})];
    if let Ok(overflow) = serde_json::from_str("1e400") {
        invalid.push(overflow);
    }
    for bad in invalid {
        p.documents[1].design.parameters["outside_diameter"] = bad;
        for _ in 0..2 {
            assert!(p.encode().is_err());
            assert!(writer.encode(&p).is_err());
        }
        p.documents[1].design.parameters["outside_diameter"] = json!(12);
        assert_eq!(p.encode().unwrap(), good);
        assert_eq!(writer.encode(&p).unwrap(), good);
    }
}

#[test]
fn legacy_migration_cannot_hide_a_literal_number_object() {
    let mut legacy: Design =
        serde_json::from_str(include_str!("../../../examples/mount.json")).unwrap();
    let mut p = Project::new(
        "1".repeat(32),
        "Draft",
        "2".repeat(32),
        "Mount",
        legacy.clone(),
    )
    .unwrap();
    assert_eq!(p.current().design.model_version, 2);
    let before = p.encode().unwrap();
    legacy.parameters["definitions"][1]["component"]["parameters"]["outside_diameter"] =
        json!({"$serde_json::private::Number":"12"});
    let error = "/parameters/definitions/1/component/parameters/outside_diameter: doc.reserved";
    assert_eq!(
        p.add("3".repeat(32), "Other", legacy.clone()).unwrap_err(),
        error
    );
    assert_eq!(p.encode().unwrap(), before);
    assert_eq!(p.commit(legacy).unwrap_err(), error);
    assert_eq!(p.encode().unwrap(), before);
}

#[test]
fn negative_zero_in_hidden_documents_preserves_native_number_types() {
    let mut p = project("12").unwrap();
    p.documents[1].design =
        serde_json::from_str(include_str!("../../../examples/gridfinity-layout.json")).unwrap();
    let layout = p.encode().unwrap();
    assert!(layout.contains(r#""x":0,"#));
    for token in ["-0", "-0.0", "0e0"] {
        let input = layout.replacen(r#""x":0,"#, &format!(r#""x":{token},"#), 1);
        assert!(
            Project::parse(input.as_bytes()).is_err(),
            "accepted {token} as i32"
        );
    }

    p.documents[1].design =
        serde_json::from_str(include_str!("../../../examples/attached.json")).unwrap();
    let assembly = p.encode().unwrap();
    let input = assembly.replacen(r#""translation":[0.0,"#, r#""translation":[-0,"#, 1);
    assert_ne!(input, assembly);
    let decoded = Project::parse(input.as_bytes()).unwrap();
    let x = &decoded.documents[1].design.parameters["instances"][0]["translation"][0];
    assert!(x.is_f64() && x.as_f64().unwrap().is_sign_negative());
    assert!(
        decoded
            .encode()
            .unwrap()
            .contains(r#""translation":[-0.0,"#)
    );
}
