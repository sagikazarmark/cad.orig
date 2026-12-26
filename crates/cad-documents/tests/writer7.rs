//! M7.2: a long-lived writer must agree with a fresh project encode on every edit.
use cad_documents::project::{Project, Writer};
use cad_project::{Kind, Origin};
use serde_json::json;

const GRID: &[u8] = include_bytes!("../../../examples/gridfinity.cadproject.json");
const RACK: &[u8] = include_bytes!("../../../examples/rack.cadproject.json");
const PLANNED: &[u8] = include_bytes!("../../../examples/prepare-a1.cadproject.json");

#[track_caller]
fn accepted(writer: &mut Writer, p: &Project) -> String {
    let expected = p.encode().unwrap();
    assert_eq!(expected.as_bytes(), serde_json::to_vec(p).unwrap());
    assert_eq!(writer.encode(p).unwrap(), expected);
    expected
}

// Edit in place without going through the checked document operations. A failed
// write must neither authorize a retry nor spoil the last good backup.
#[track_caller]
fn reject_edit(writer: &mut Writer, p: &mut Project, edit: impl FnOnce(&mut Project)) {
    let good = p.clone();
    let bytes = accepted(writer, p);
    edit(p);
    let error = p.encode().unwrap_err();
    for _ in 0..2 {
        assert_eq!(writer.encode(p).unwrap_err(), error);
    }
    *p = good;
    assert_eq!(writer.encode(p).unwrap(), bytes);
}

#[test]
fn warm_writer_rechecks_the_solid_version_even_when_ids_and_revisions_match() {
    let mut writer = Writer::default();
    let mut p = Project::parse(PLANNED).unwrap();
    let part =
        serde_json::from_slice(include_bytes!("../../../examples/sketch/plate.json")).unwrap();
    let id = "e".repeat(32);
    p.add(id.clone(), "Control", part).unwrap();
    for hidden in [false, true] {
        if hidden {
            let first = p.documents[0].id.clone();
            p.activate(&first).unwrap();
            p.trash(&id, true).unwrap();
        }
        for version in [1, 3] {
            reject_edit(&mut writer, &mut p, |p| {
                p.documents.last_mut().unwrap().design.model_version = version;
            });
        }
    }
}

#[test]
fn active_switches_require_a_live_document_even_when_only_active_changes() {
    let mut writer = Writer::default();
    let mut p = Project::parse(GRID).unwrap();
    let layout = p.active.clone();
    let bin = p.documents[1].id.clone();
    // The old ID also occurs before the active field and inside the documents.
    p.name = format!("Layout \"{layout}\"");
    let original = accepted(&mut writer, &p);
    p.activate(&bin).unwrap();
    accepted(&mut writer, &p);
    reject_edit(&mut writer, &mut p, |p| p.active = "f".repeat(32));
    reject_edit(&mut writer, &mut p, |p| p.active.clear());
    reject_edit(&mut writer, &mut p, |p| p.documents[1].trashed = true);
    // Preserve the full encoder's error precedence when both fields are bad.
    reject_edit(&mut writer, &mut p, |p| {
        p.active.clear();
        p.documents[0].revision = 0;
    });

    p.trash(&bin, true).unwrap();
    assert_eq!(p.active, layout);
    reject_edit(&mut writer, &mut p, |p| p.active = bin.clone());
    p.trash(&bin, false).unwrap();
    p.activate(&bin).unwrap();
    accepted(&mut writer, &p);
    p.activate(&layout).unwrap();
    assert_eq!(accepted(&mut writer, &p), original);
}

#[test]
fn hidden_designs_and_saved_plans_still_determine_validity_and_version() {
    let mut writer = Writer::default();
    let mut p = Project::parse(PLANNED).unwrap();
    let source = p.active.clone();
    let plan = p.current().plan.clone().unwrap();
    p.derive("1".repeat(32), "Variant", Kind::Variant).unwrap();
    let planned = accepted(&mut writer, &p);
    for trashed in [false, true] {
        p.trash(&source, trashed).unwrap();
        reject_edit(&mut writer, &mut p, |p| p.project_version = 1);
        reject_edit(&mut writer, &mut p, |p| p.documents[0].plan = None);
        reject_edit(&mut writer, &mut p, |p| {
            let copies = &mut p.documents[0].plan.as_mut().unwrap().copies;
            copies[1].id = copies[0].id;
        });
        reject_edit(&mut writer, &mut p, |p| {
            p.documents[0].plan.as_mut().unwrap().document = p.active.clone();
        });
        reject_edit(&mut writer, &mut p, |p| {
            p.documents[0].plan.as_mut().unwrap().revision += 1;
        });
        reject_edit(&mut writer, &mut p, |p| {
            p.documents[0].design.parameters["bins"][3]["x"] = json!(0);
        });
    }

    p.trash(&source, false).unwrap();
    let variant = p.active.clone();
    p.activate(&source).unwrap();
    p.delete_plan();
    assert_eq!(p.project_version, 1);
    reject_edit(&mut writer, &mut p, |p| p.project_version = 2);
    p.save_plan(plan).unwrap();
    p.activate(&variant).unwrap();
    assert_eq!(accepted(&mut writer, &p), planned);

    // An older saved plan remains valid after an edit to its source.
    p.activate(&source).unwrap();
    let mut changed = p.current().design.clone();
    changed.parameters["bins"][0]["bin"]["height"] = json!(4);
    p.commit(changed).unwrap();
    assert_eq!(p.current().revision, 2);
    accepted(&mut writer, &p);
}

#[test]
fn historical_fork_checks_the_current_source_revision_and_origin_chain() {
    let mut writer = Writer::default();
    let mut p = Project::parse(RACK).unwrap();
    let source = p.documents[2].id.clone();
    let fork = p.active.clone();
    p.trash(&fork, true).unwrap();
    p.trash(&source, true).unwrap();
    let original = accepted(&mut writer, &p);
    // The fork names revision 2. Lowering its source to 1 breaks only that link.
    reject_edit(&mut writer, &mut p, |p| p.documents[2].revision = 1);
    reject_edit(&mut writer, &mut p, |p| p.documents[3].revision = 0);
    reject_edit(&mut writer, &mut p, |p| {
        p.documents[3].origin.as_mut().unwrap().kind = Kind::Variant;
    });
    reject_edit(&mut writer, &mut p, |p| {
        p.documents[3].origin.as_mut().unwrap().revision += 1;
    });
    reject_edit(&mut writer, &mut p, |p| {
        p.documents[0].origin = Some(Origin {
            kind: Kind::Variant,
            source: source.clone(),
            revision: 1,
        });
    });
    p.documents[2].revision += 1;
    accepted(&mut writer, &p);
    p.documents[2].revision -= 1;
    assert_eq!(accepted(&mut writer, &p), original);
}

#[test]
fn validating_a_legacy_assembly_preserves_the_original_wire_version() {
    let mut writer = Writer::default();
    let mut p = Project::parse(RACK).unwrap();
    let fork = p.active.clone();
    p.trash(&fork, true).unwrap();
    let current = accepted(&mut writer, &p);
    let assembly = p.documents[3].design.clone();
    p.documents[3].design =
        serde_json::from_slice(include_bytes!("../../../examples/mount.json")).unwrap();
    assert_eq!(p.documents[3].design.model_version, 1);
    reject_edit(&mut writer, &mut p, |p| {
        p.documents[3].design.parameters["instances"][0]["name"] = json!(" ");
    });
    p.documents[3].design = assembly;
    assert_eq!(accepted(&mut writer, &p), current);
}

#[test]
fn one_writer_handles_unrelated_projects_and_reused_identities() {
    let mut writer = Writer::default();
    let mut rack = Project::parse(RACK).unwrap();
    let grid = Project::parse(GRID).unwrap();
    let planned = Project::parse(PLANNED).unwrap();
    let original = accepted(&mut writer, &rack);
    let active = rack.active.clone();
    for other in [&grid, &planned] {
        reject_edit(&mut writer, &mut rack, |p| {
            *p = other.clone();
            p.active = active.clone();
        });
        accepted(&mut writer, other);
        assert_eq!(accepted(&mut writer, &rack), original);
    }

    // Same project, document IDs and revisions, different contents.
    let mut imported = rack.clone();
    for (doc, replacement) in imported.documents.iter_mut().zip(grid.documents) {
        doc.design = replacement.design;
        doc.origin = None;
    }
    reject_edit(&mut writer, &mut rack, |p| {
        *p = imported.clone();
        p.documents[0].design.model_version = u32::MAX;
    });
    accepted(&mut writer, &imported);
    reject_edit(&mut writer, &mut imported, |p| p.id = "X".repeat(32));
    reject_edit(&mut writer, &mut imported, |p| p.name.clear());
    reject_edit(&mut writer, &mut imported, |p| {
        p.documents[1].id = p.documents[0].id.clone();
    });
    assert_eq!(accepted(&mut writer, &rack), original);
}
