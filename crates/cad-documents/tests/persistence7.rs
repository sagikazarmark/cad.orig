//! M7.2: project transactions through the public catalog adapter.
use cad_documents::project::Project;
use cad_project::Kind;
use parameters::Design;
use serde_json::{json, to_vec};

fn planned() -> Project {
    Project::parse(include_bytes!(
        "../../../examples/prepare-a1.cadproject.json"
    ))
    .unwrap()
}

fn reopen(p: &Project) -> Project {
    let encoded = p.encode().unwrap();
    assert_eq!(encoded.as_bytes(), to_vec(p).unwrap());
    Project::parse(encoded.as_bytes()).unwrap()
}

#[test]
fn deleting_one_of_two_plans_counts_the_remaining_inactive_or_trashed_plan() {
    let mut both = planned();
    let source = both.current().clone();
    both.derive("1".repeat(32), "Copy", Kind::Variant).unwrap();
    let mut second = source.plan.clone().unwrap();
    second.document = both.active.clone();
    both.save_plan(second).unwrap();
    let both = reopen(&both);
    assert!(both.current().plan.is_some());

    for trashed in [false, true] {
        let mut p = both.clone();
        p.trash(&source.id, trashed).unwrap();
        p.delete_plan();
        assert_eq!(p.project_version, 2);
        assert!(p.current().plan.is_none());
        let mut wrong = p.clone();
        wrong.project_version = 1;
        assert_eq!(
            Project::parse(&to_vec(&wrong).unwrap()).unwrap_err(),
            "/project_version: expected 1 without plans or 2 with plans"
        );

        let mut p = reopen(&p);
        p.trash(&source.id, false).unwrap();
        p.activate(&source.id).unwrap();
        assert_eq!(p.current(), &source);
        p.delete_plan();
        let wire = json!(p);
        assert_eq!(wire["project_version"], 1);
        for doc in wire["documents"].as_array().unwrap() {
            assert!(doc.get("plan").is_none());
        }
        assert_eq!(reopen(&p), p);
    }
}

#[test]
fn malformed_plan_neither_replaces_a_saved_plan_nor_upgrades_a_clean_project() {
    let saved = planned();
    let original = saved.current().plan.clone().unwrap();
    let mut clean = saved.clone();
    clean.delete_plan();
    let mut invalid = original.clone();
    invalid.copies[1].id = invalid.copies[0].id;
    for accepted in [&saved, &clean] {
        let mut p = reopen(accepted);
        assert_eq!(
            p.save_plan(invalid.clone()).unwrap_err(),
            "Invalid or duplicate copy #1"
        );
        assert_eq!(&p, accepted);
        p.save_plan(original.clone()).unwrap();
        assert_eq!(reopen(&p), saved);
    }
}

#[test]
fn v1_migration_must_reject_a_snapshot_even_when_v2_accepts_it() {
    let mut p = planned();
    let layout = p.active.clone();
    let mut legacy: Design =
        serde_json::from_slice(include_bytes!("../../../examples/mount.json")).unwrap();
    p.add("1".repeat(32), "Mount", legacy.clone()).unwrap();
    let mut current = p.current().design.clone();
    let plate: Design =
        serde_json::from_slice(include_bytes!("../../../examples/solid/plate.json")).unwrap();
    for design in [&mut current, &mut legacy] {
        design.parameters["definitions"][0]["component"] = json!(plate);
    }
    p.commit(current).unwrap();
    let accepted = reopen(&p);
    let error = "/definitions: assembly.component";
    assert_eq!(p.commit(legacy.clone()).unwrap_err(), error);
    assert_eq!(p, accepted);
    assert_eq!(
        p.add("2".repeat(32), "Import", legacy.clone()).unwrap_err(),
        error
    );
    assert_eq!(p, accepted);

    let mut incoming = p.clone();
    incoming.activate(&layout).unwrap();
    incoming.documents[1].design = legacy;
    incoming.documents[1].trashed = true;
    assert_eq!(
        incoming.encode().unwrap_err(),
        format!("/documents/1/design{error}")
    );
    assert_eq!(
        Project::parse(&to_vec(&incoming).unwrap()).unwrap_err(),
        format!("/documents/1/design{error}")
    );
}

#[test]
fn edited_fork_keeps_its_historical_layout_but_cannot_claim_a_bin_as_source() {
    let mut p = Project::parse(include_bytes!(
        "../../../examples/gridfinity.cadproject.json"
    ))
    .unwrap();
    let layout = p.active.clone();
    let bin = p.documents[1].id.clone();
    let fork = "1".repeat(32);
    p.derive(fork.clone(), "Fork", Kind::Fork).unwrap();
    let mut edited = p.current().design.clone();
    edited.parameters["instances"][1]["name"] = json!("Independent bin");
    p.commit(edited).unwrap();
    p.first();
    let snapshot = p.current().clone();
    p.activate(&layout).unwrap();
    let mut empty = p.current().design.clone();
    empty.parameters["bins"] = json!([]);
    p.commit(empty).unwrap();
    p.activate(&bin).unwrap();
    p.trash(&layout, true).unwrap();
    p.trash(&fork, true).unwrap();
    let mut restored = reopen(&p);
    restored.trash(&fork, false).unwrap();
    assert_eq!(restored.live(&fork), Some(&snapshot));

    // Same family and revision, but only the layout can be a fork source.
    let mut forged = p.clone();
    forged.documents[0].origin.as_mut().unwrap().source = bin;
    assert_eq!(
        Project::parse(&to_vec(&forged).unwrap()).unwrap_err(),
        "/documents/0/origin: invalid source, kind or revision"
    );
    let accepted = reopen(&p);
    assert_eq!(
        p.derive("2".repeat(32), "Invalid fork", Kind::Fork)
            .unwrap_err(),
        "/model: model.layout"
    );
    assert_eq!(p, accepted);
}

#[test]
fn revision_exhaustion_preserves_the_design_and_stale_plan() {
    let mut saved = planned();
    saved.documents[0].revision = u32::MAX;
    let mut p = reopen(&saved);
    let mut next = p.current().design.clone();
    next.parameters["bins"][0]["bin"]["height"] = json!(4);
    assert_eq!(p.commit(next).unwrap_err(), "Document revision exhausted");
    assert_eq!(p, saved);
    assert_eq!(reopen(&p), saved);
}
