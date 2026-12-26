use cad_documents::{project::Project, validate};
use cad_input::{DESIGN_BYTES, preflight};
use cad_project::{MAX_DOCUMENTS, PROJECT_BYTES};
use cad_solid::Command;
use parameters::{Design, Diagnostic};
use serde_json::json;

fn duplicate(path: &str) -> Diagnostic {
    Diagnostic::error(
        path,
        "doc.duplicate",
        "Repeated JSON key; keep exactly one value.",
    )
}

#[test]
fn duplicates_precede_decoding_and_escape_json_pointers() {
    let raw = br#"{"model_version":0,"model_\u0076ersion":1,"parameters":{"x":1,"x":2}}"#;
    assert_eq!(
        preflight(raw, DESIGN_BYTES),
        Err(duplicate("/model_version"))
    );

    let project =
        br#"{"documents":[{},{"design":{"parameters":{"a~/":[{"~1/":1,"\u007e1/":2}]}}}]}"#;
    let path = "/documents/1/design/parameters/a~0~1/0/~01~1";
    assert_eq!(preflight(project, PROJECT_BYTES), Err(duplicate(path)));
    assert_eq!(
        Project::parse(project).unwrap_err(),
        format!("{path}: doc.duplicate")
    );
    // Reusing a key in a sibling object is legal.
    preflight(
        br#"{"a":[{"x":null},{"x":false},{"x":-1},{"x":1e-2}]}"#,
        DESIGN_BYTES,
    )
    .unwrap();
}

#[test]
fn syntax_and_versions_are_left_to_the_typed_reader() {
    for raw in [
        r#"{"model":"washer""#,
        r#"{"format_version":1.5,"model":"washer","model_version":1,"parameters":{}}"#,
    ] {
        preflight(raw.as_bytes(), DESIGN_BYTES).unwrap();
        assert!(serde_json::from_str::<Design>(raw).is_err());
    }
    let raw = br#"{"format_version":0,"model":"washer","model_version":1,"parameters":{}}"#;
    preflight(raw, DESIGN_BYTES).unwrap();
    let d: Design = serde_json::from_slice(raw).unwrap();
    assert_eq!(
        validate(&d),
        [Diagnostic::error(
            "/format_version",
            "format.version",
            "Only design format 1 is supported"
        )]
    );
}

#[test]
fn byte_limits_and_command_scanning() {
    assert_eq!(
        (DESIGN_BYTES, MAX_DOCUMENTS, PROJECT_BYTES),
        (1_048_576, 8, 9_437_184)
    );
    let mut raw = br#"{"expected_revision":18446744073709551615,"action":"undo"}"#.to_vec();
    raw.resize(DESIGN_BYTES, b' ');
    preflight(&raw, DESIGN_BYTES).unwrap();
    assert_eq!(
        Command::parse(&raw, true).unwrap()[0].expected_revision,
        u64::MAX
    );
    raw.push(b' ');
    let error = Diagnostic::error("", "budget.bytes", "1048577 bytes; reduce to 1048576");
    assert_eq!(preflight(&raw, DESIGN_BYTES), Err(error.clone()));
    assert_eq!(Command::parse(&raw, true).unwrap_err(), error);
    preflight(&raw, PROJECT_BYTES).unwrap();
}

#[test]
fn transcript_array_exception_and_command_count() {
    let duplicate_action = br#"[{"expected_revision":0,"action":"redo","action":"undo"}]"#;
    assert_eq!(
        Command::parse(duplicate_action, false).unwrap_err(),
        duplicate("/0/action")
    );

    let mut rows = vec![json!({"expected_revision":0,"action":"undo"}); 128];
    let raw = serde_json::to_vec(&rows).unwrap();
    assert_eq!(Command::parse(&raw, false).unwrap().len(), 128);
    assert_eq!(
        Command::parse(&raw, true).unwrap_err(),
        Diagnostic::error(
            "",
            "doc.object",
            "Expected a JSON object with named fields, received an array."
        )
    );
    rows.push(rows[0].clone());
    assert_eq!(
        Command::parse(&serde_json::to_vec(&rows).unwrap(), false).unwrap_err(),
        Diagnostic::error("", "edit.length", "transcript: got 129; use 1–128 commands")
    );
}

#[test]
fn array_object_and_utf8_key_budgets_are_inclusive() {
    let scan = |value| preflight(&serde_json::to_vec(&value).unwrap(), DESIGN_BYTES);
    scan(json!({"items":vec![0; 4096]})).unwrap();
    assert_eq!(
        scan(json!({"items":vec![0; 4097]})),
        Err(Diagnostic::error(
            "/items",
            "budget.array",
            "More than 4096 elements; shorten the array."
        ))
    );

    let object_error = Diagnostic::error(
        "/items/0",
        "budget.object",
        "Use at most 4096 members and field names up to 256 bytes.",
    );
    let mut members = json!({});
    for n in 0..4096 {
        members[n.to_string()] = json!(n);
    }
    scan(json!({"items":[members]})).unwrap();
    members["extra"] = json!(0);
    assert_eq!(scan(json!({"items":[members]})), Err(object_error.clone()));

    let key = "é".repeat(128);
    scan(json!({"items":[{(key.clone()):0}]})).unwrap();
    assert_eq!(scan(json!({"items":[{(key + "a"):0}]})), Err(object_error));
}
