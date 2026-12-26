use cad_input::{DESIGN_BYTES, preflight};
use cad_solid::Command;
use parameters::Diagnostic;
use std::fmt::Write;

#[test]
fn scanning_continues_past_numeric_extremes_to_decoded_duplicate_keys() {
    // A scan that stops at a number silently defers to the typed reader.
    let raw = br#"{"":[-9223372036854775808,18446744073709551615,-0.0,1e+30,
        {"0/~":1,"\u0030\/\u007e":2}]}"#;
    assert_eq!(
        preflight(raw, DESIGN_BYTES),
        Err(Diagnostic::error(
            "//4/0~1~0",
            "doc.duplicate",
            "Repeated JSON key; keep exactly one value."
        ))
    );
}

#[test]
fn command_scanner_checks_the_extra_array_element_before_counting_it() {
    let raw = format!(
        r#"[{}{{"action":"undo","action":"redo"}}]"#,
        "0,".repeat(4096)
    );
    for single in [false, true] {
        assert_eq!(
            Command::parse(raw.as_bytes(), single).unwrap_err(),
            Diagnostic::error(
                "/4096/action",
                "doc.duplicate",
                "Repeated JSON key; keep exactly one value."
            )
        );
    }
}

#[test]
fn object_member_limit_precedes_duplicate_detection_on_the_extra_key() {
    let mut raw = String::from(r#"{"items":{"#);
    for n in 0..4096 {
        write!(raw, r#""{n}":0,"#).unwrap();
    }
    raw.push_str(r#""0":1}}"#);
    assert_eq!(
        preflight(raw.as_bytes(), DESIGN_BYTES),
        Err(Diagnostic::error(
            "/items",
            "budget.object",
            "Use at most 4096 members and field names up to 256 bytes."
        ))
    );
}
