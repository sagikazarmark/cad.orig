use super::*;
use serde_json::json;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq)]
struct Fixture;

type TestProject = Project<Fixture>;

thread_local! {
    static VALIDATIONS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

impl Resolver for Fixture {
    fn migrate(mut d: Design) -> std::result::Result<Design, Vec<Diagnostic>> {
        if d.model == "pattern" && d.model_version == 1 {
            let Some(count) = d.parameters.get("count") else {
                return Err(vec![Diagnostic::error(
                    "/parameters/count",
                    "legacy.missing",
                    "Missing legacy count",
                )]);
            };
            d.parameters = json!({"copies": count});
            d.model_version = 2;
        }
        Ok(d)
    }

    fn validate(d: &Design) -> Vec<Diagnostic> {
        VALIDATIONS.set(VALIDATIONS.get() + 1);
        if d.model_version != 2 || !matches!(d.model.as_str(), "pattern" | "layout") {
            return vec![Diagnostic::error(
                "/model",
                "unsupported",
                "Unknown model or version",
            )];
        }
        let mut issues = vec![Diagnostic::warning("", "fixture.note", "Fixture warning")];
        if d.parameters["copies"].as_u64().unwrap_or_default() == 0 {
            issues.push(Diagnostic::error(
                "/parameters/copies",
                "copies.range",
                "Expected a positive count",
            ));
        }
        issues
    }

    fn fork_origin(source_model: &str, derived_model: &str) -> bool {
        source_model == "pattern" && derived_model == "layout"
    }

    fn materialize(source: &Design) -> std::result::Result<Design, Vec<Diagnostic>> {
        if source.model != "pattern" || source.parameters["copies"].as_u64().unwrap() > 2 {
            return Err(vec![Diagnostic::error(
                "/parameters/copies",
                "layout.unavailable",
                "Only small patterns expand",
            )]);
        }
        Ok(Design {
            model: "layout".into(),
            ..source.clone()
        })
    }

    fn comparison(model: &str) -> Option<Comparison> {
        static SCHEMA: LazyLock<Value> = LazyLock::new(|| {
            json!({"properties": {"marks": {
                "type": "array",
                "items": {"properties": {"pitch": {"x-unit": "cm"}}}
            }}})
        });
        (model == "layout").then_some(Comparison {
            schema: &SCHEMA,
            ordered: Some(("marks", "sequence")),
        })
    }
}

fn id(n: usize) -> String {
    format!("{n:032x}")
}

fn pattern(copies: u32) -> Design {
    Design {
        format_version: 1,
        model: "pattern".into(),
        model_version: 2,
        parameters: json!({"copies": copies}),
    }
}

fn project() -> TestProject {
    TestProject::new(id(0), "Test", id(1), "Source", pattern(1)).unwrap()
}

fn reopen(p: &TestProject) -> Result<TestProject> {
    TestProject::parse(&serde_json::to_vec(p).unwrap())
}

#[test]
fn resolver_is_absent_from_the_wire_and_rejected_on_input() {
    let p = project();
    let mut wire: Value = serde_json::from_str(&p.encode().unwrap()).unwrap();
    assert_eq!(
        wire,
        json!({
            "project_version": 1, "id": id(0), "name": "Test", "active": id(1),
            "documents": [{
                "id": id(1), "name": "Source", "revision": 1, "design": pattern(1),
                "trashed": false, "origin": null
            }]
        })
    );
    assert_eq!(reopen(&p).unwrap(), p);
    wire["resolver"] = Value::Null;
    assert!(TestProject::parse(&serde_json::to_vec(&wire).unwrap()).is_err());
}

#[test]
fn historical_fork_survives_a_source_that_no_longer_expands() {
    let mut p = project();
    p.commit(pattern(2)).unwrap();
    p.derive(id(2), "Expanded", Kind::Fork).unwrap();
    let fork = p.current().clone();
    assert_eq!(fork.design.model, "layout");
    assert_eq!(fork.design.parameters["copies"], 2);
    assert_eq!(
        fork.origin,
        Some(Origin {
            kind: Kind::Fork,
            source: id(1),
            revision: 2,
        })
    );

    p.activate(&id(1)).unwrap();
    p.commit(pattern(3)).unwrap();
    let before = p.clone();
    assert_eq!(
        p.derive(id(3), "Too large", Kind::Fork).unwrap_err(),
        "/parameters/copies: layout.unavailable"
    );
    assert_eq!(p, before);
    assert_eq!(reopen(&p).unwrap(), p);
    p.trash(&id(1), true).unwrap();
    assert_eq!(reopen(&p).unwrap().current(), &fork);

    p.documents[1].design = pattern(2);
    assert!(reopen(&p).unwrap_err().starts_with("/documents/1/origin"));
}

#[test]
fn inactive_and_trashed_designs_are_validated() {
    let mut p = project();
    p.add(id(2), "Active", pattern(2)).unwrap();
    for trashed in [false, true] {
        p.trash(&id(1), trashed).unwrap();
        assert_eq!(reopen(&p).unwrap(), p);
        let mut bad = p.clone();
        bad.documents[0].design = pattern(0);
        let error = "/documents/0/design/parameters/copies: copies.range";
        assert_eq!(reopen(&bad).unwrap_err(), error);
        assert_eq!(bad.encode().unwrap_err(), error);
    }
}

#[test]
fn migration_precedes_validation_and_both_failures_preserve_the_project() {
    let legacy = |parameters| Design {
        model_version: 1,
        parameters,
        ..pattern(1)
    };
    let old = legacy(json!({"count": 4}));
    assert_eq!(checked::<Fixture>(old.clone()).unwrap(), pattern(4));
    let mut p = project();
    p.documents[0].design = old;
    let mut p = reopen(&p).unwrap();
    assert_eq!(p.current().design, pattern(4));
    assert_eq!(p.current().revision, 1);
    let before = p.clone();
    for (params, error) in [
        (json!({}), "/parameters/count: legacy.missing"),
        (json!({"count": 0}), "/parameters/copies: copies.range"),
    ] {
        assert_eq!(p.commit(legacy(params)).unwrap_err(), error);
        assert_eq!(p, before);
    }
}

#[test]
fn standalone_budget_includes_pretty_printing_and_failed_edits_are_atomic() {
    let mut d = pattern(2);
    d.parameters["padding"] = json!("");
    let overhead = serde_json::to_vec_pretty(&d).unwrap().len();
    d.parameters["padding"] = json!("x".repeat(DESIGN_BYTES - overhead));
    assert!(checked::<Fixture>(d.clone()).is_ok());
    d.parameters["padding"] = json!("x".repeat(DESIGN_BYTES - overhead + 1));
    assert!(serde_json::to_vec(&d).unwrap().len() <= DESIGN_BYTES);

    let mut p = project();
    let before = p.clone();
    assert!(p.add(id(2), "Oversized", d.clone()).is_err());
    assert_eq!(p, before);
    assert!(p.commit(d).is_err());
    assert_eq!(p, before);
    assert_eq!(reopen(&p).unwrap(), before);
}

#[test]
fn writer_checks_changed_designs_even_when_their_revision_is_unchanged() {
    let mut p = project();
    p.derive(id(2), "Variant", Kind::Variant).unwrap();
    let mut writer = Writer::default();
    VALIDATIONS.set(0);
    writer.encode(&p).unwrap();
    assert_eq!(VALIDATIONS.replace(0), 2);
    p.activate(&id(1)).unwrap();
    writer.encode(&p).unwrap();
    assert_eq!(VALIDATIONS.replace(0), 0);
    p.documents[1].design = pattern(2);
    writer.encode(&p).unwrap();
    assert_eq!(VALIDATIONS.replace(0), 1);
    p.documents[1].design = pattern(0);
    for _ in 0..2 {
        writer.encode(&p).unwrap_err();
        assert_eq!(VALIDATIONS.replace(0), 1);
    }
    p.documents[1].design.model_version = 1;
    p.documents[1].design.parameters = json!({"count":2});
    for _ in 0..2 {
        writer.encode(&p).unwrap();
        assert_eq!(VALIDATIONS.replace(0), 1);
    }
}

#[test]
fn writer_reuses_only_verified_document_bytes() {
    let mut p = project();
    p.derive(id(2), "Variant", Kind::Variant).unwrap();
    let mut writer = Writer::default();
    assert_eq!(writer.encode(&p).unwrap(), p.encode().unwrap());
    let checked = writer.checked.clone();
    p.activate(&id(1)).unwrap();
    assert_eq!(writer.encode(&p).unwrap(), p.encode().unwrap());
    assert_eq!(writer.checked, checked);
    p.documents[1].design = pattern(0);
    for _ in 0..2 {
        assert_eq!(writer.encode(&p).unwrap_err(), p.encode().unwrap_err());
        assert_eq!(writer.checked, checked);
    }
    p.documents[1].design = pattern(2);
    assert_eq!(writer.encode(&p).unwrap(), p.encode().unwrap());
    assert_ne!(writer.checked, checked);
}

#[test]
fn structural_write_limits_apply_before_the_active_document_changes() {
    let mut p = project();
    let mut d = pattern(2);
    d.parameters["marks"] = json!(vec![0; 4096]);
    d.parameters["x".repeat(256)] = Value::Null;
    p.commit(d.clone()).unwrap();
    let accepted = p.encode().unwrap();
    for (field, value, error) in [
        (
            "marks".into(),
            json!(vec![0; 4097]),
            "/parameters/marks: budget.array",
        ),
        ("x".repeat(257), Value::Null, "/parameters: budget.object"),
    ] {
        let mut bad = d.clone();
        bad.parameters[field] = value;
        assert_eq!(p.add(id(2), "New", bad.clone()).unwrap_err(), error);
        assert_eq!(p.encode().unwrap(), accepted);
        assert_eq!(p.commit(bad).unwrap_err(), error);
        assert_eq!(p.encode().unwrap(), accepted);
    }
}

#[test]
fn overflowing_numbers_cannot_enter_edited_or_hidden_designs() {
    // The native reader already rejects this token at decode time.
    let Ok(value) = serde_json::from_str::<Value>("1e400") else {
        return;
    };
    let mut p = project();
    let before = p.encode().unwrap();
    let mut d = pattern(2);
    d.parameters["marks"] = json!([value]);
    let error = "/parameters/marks/0: value.range";
    assert_eq!(p.add(id(2), "Overflow", d.clone()).unwrap_err(), error);
    assert_eq!(p.commit(d).unwrap_err(), error);
    assert_eq!(p.encode().unwrap(), before);
}

#[test]
fn private_number_objects_cannot_change_shape_on_reopen() {
    let mut p = project();
    let before = p.encode().unwrap();
    for value in [json!(false), json!("42")] {
        let mut d = pattern(2);
        d.parameters["marks"] = json!([{"$serde_json::private::Number": value}]);
        assert_eq!(
            p.commit(d).unwrap_err(),
            "/parameters/marks/0: doc.reserved"
        );
        assert_eq!(p.encode().unwrap(), before);
    }
}

#[test]
fn unrelated_definitions_are_compared_without_assuming_component_objects() {
    let mut a = Design {
        model: "layout".into(),
        ..pattern(1)
    };
    a.parameters["definitions"] = json!([1, {"component": 3}]);
    let mut b = a.clone();
    b.parameters["definitions"][0] = json!(2);
    assert_eq!(
        compare::<Fixture>(&a, &b).unwrap(),
        ["/definitions/0: 1 → 2 "]
    );
}

#[test]
fn nested_values_leave_room_for_the_project_envelope() {
    let mut p = project();
    let mut d = pattern(2);
    let mut nested = Value::Null;
    for _ in 0..122 {
        nested = Value::Array(vec![nested]);
    }
    d.parameters["nested"] = nested.clone();
    p.commit(d.clone()).unwrap();
    let before = p.encode().unwrap();
    d.parameters["nested"] = Value::Array(vec![nested]);
    let mut invalid = p.clone();
    invalid.documents[0].design = d.clone();
    assert!(reopen(&invalid).is_err());
    assert!(p.commit(d).unwrap_err().ends_with(": budget.depth"));
    assert_eq!(p.encode().unwrap(), before);
}

#[test]
fn aggregate_write_guard_rolls_back_after_staging() {
    let mut p = project();
    p.add(id(2), "Active", pattern(1)).unwrap();
    let good = p.encode().unwrap();
    // Inject excess data into the inactive document to exercise the outer
    // guard independently of the stricter per-design and quantity limits.
    p.documents[0].design.parameters["padding"] = json!("x".repeat(PROJECT_BYTES));
    let before = p.clone();
    let error = "Project exceeds 9 MiB";
    assert_eq!(p.derive(id(3), "Fork", Kind::Fork).unwrap_err(), error);
    assert_eq!(p, before);
    assert_eq!(p.add(id(3), "Third", pattern(1)).unwrap_err(), error);
    assert_eq!(p, before);
    assert_eq!(p.commit(pattern(2)).unwrap_err(), error);
    assert_eq!(p, before);
    assert_eq!(p.encode().unwrap_err(), error);
    assert_eq!(
        TestProject::parse(good.as_bytes())
            .unwrap()
            .encode()
            .unwrap(),
        good
    );
}

#[test]
fn exhausted_revision_allows_no_op_but_rejects_changes_atomically() {
    let mut p = project();
    p.documents[0].revision = u32::MAX;
    let before = p.clone();
    p.commit(pattern(1)).unwrap();
    assert_eq!(
        p.commit(pattern(2)).unwrap_err(),
        "Document revision exhausted"
    );
    assert_eq!(p, before);
    assert_eq!(reopen(&p).unwrap(), before);
}

#[test]
fn moving_a_variant_preserves_links_but_future_revisions_and_cycles_fail() {
    let mut p = project();
    p.derive(id(2), "Second", Kind::Variant).unwrap();
    p.derive(id(3), "Third", Kind::Variant).unwrap();
    p.first();
    assert_eq!(
        p.documents.iter().map(|d| d.id.clone()).collect::<Vec<_>>(),
        [id(3), id(1), id(2)]
    );
    assert_eq!(reopen(&p).unwrap(), p);

    let mut future = p.clone();
    future.documents[0].origin.as_mut().unwrap().revision = 2;
    assert!(
        reopen(&future)
            .unwrap_err()
            .starts_with("/documents/0/origin")
    );
    p.documents[1].origin = Some(Origin {
        kind: Kind::Variant,
        source: id(3),
        revision: 1,
    });
    assert!(reopen(&p).unwrap_err().contains("cycle"));
    assert!(p.encode().unwrap_err().contains("cycle"));
}

#[test]
fn absent_is_distinct_from_null_and_integer_matches_float() {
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
fn comparison_uses_resolver_order_key_stable_ids_and_item_units() {
    let mut a = Fixture::materialize(&pattern(2)).unwrap();
    a.parameters["marks"] = json!([{"id":"a","pitch":1}, {"id":"b","pitch":2}]);
    let mut b = a.clone();
    b.parameters["marks"] = json!([{"id":"b","pitch":3}, {"id":"a","pitch":1.0}]);
    assert_eq!(
        compare::<Fixture>(&a, &b).unwrap(),
        [
            "/marks/b/pitch: 2 → 3 cm",
            "/sequence/0: \"a\" → \"b\" ",
            "/sequence/1: \"b\" → \"a\" ",
        ]
    );
    assert!(compare::<Fixture>(&pattern(1), &pattern(2)).is_err());
}
