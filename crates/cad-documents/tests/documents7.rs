//! M7.0: exercise the public document boundary without a kernel or browser.
use cad_documents::{
    assembly::v2::Document as Assembly,
    editing::{Authority, Request, accept},
    project::{Project, compare},
};
use cad_input::{DESIGN_BYTES, preflight};
use cad_project::{Kind, Origin};
use cad_solid::{Command, Document, Session, Unit};
use parameters::{Design, Diagnostic};
use serde_json::{json, to_vec};

const PLATE: &[u8] = include_bytes!("../../../examples/solid/plate.json");
const RING: &[u8] = include_bytes!("../../../examples/solid/ring.json");
const PLANNED: &[u8] = include_bytes!("../../../examples/prepare-a1.cadproject.json");
const MOUNT: &[u8] = include_bytes!("../../../examples/mount.json");

fn design(raw: &[u8]) -> Design {
    preflight(raw, DESIGN_BYTES).unwrap();
    serde_json::from_slice(raw).unwrap()
}

fn reopen(p: &Project) -> Project {
    let restored = Project::parse(&to_vec(p).unwrap()).unwrap();
    assert_eq!(&restored, p);
    restored
}

fn id(n: u32) -> String {
    format!("{n:032x}")
}

#[test]
fn hardware_is_optional_per_document_and_survives_backups() {
    let enclosure = cad_documents::catalog()
        .into_iter()
        .find(|s| s.id == "enclosure")
        .unwrap()
        .defaults
        .clone();
    let mut p = Project::new(id(1), "Case", id(2), "Base", enclosure).unwrap();
    let initial = p.clone();
    assert!(p.set_hardware(Some([0., 1., 1.])).is_err());
    assert_eq!(initial, p);
    let board = Some([80., 48., 18.]);
    p.set_hardware(board).unwrap();
    assert_eq!(reopen(&p).project_version, 3);
    let copy = reopen(&p.independent(id(10), id(11)).unwrap());
    assert_eq!(copy.current().hardware_mm, board);
    assert_eq!(copy.active, id(11));
    assert_eq!(copy.id, id(10));
    assert_eq!(p.current().revision, 1);
    p.derive(id(3), "Tall", Kind::Variant).unwrap();
    assert_eq!(reopen(&p).current().hardware_mm, board);
    p.set_hardware(None).unwrap();
    p.activate(&id(2)).unwrap();
    assert_eq!(reopen(&p).current().hardware_mm, board);
    p.set_hardware(None).unwrap();
    assert_eq!(reopen(&p).project_version, 1);
}

fn origin(kind: Kind, source: String, revision: u32) -> Option<Origin> {
    Some(Origin {
        kind,
        source,
        revision,
    })
}

#[test]
fn rack_and_gridfinity_preserve_order_identity_and_units() {
    let rack = Project::parse(include_bytes!("../../../examples/rack.cadproject.json")).unwrap();
    let grid = Project::parse(include_bytes!(
        "../../../examples/gridfinity.cadproject.json"
    ))
    .unwrap();
    for p in [&rack, &grid] {
        assert_eq!(p.project_version, 1);
        assert_eq!(p.documents.len(), 4);
        assert!(p.documents.iter().all(|d| !d.trashed && d.plan.is_none()));
        reopen(p);
    }
    assert_eq!(rack.active, id(4));
    assert_eq!(
        rack.documents
            .iter()
            .map(|d| d.revision)
            .collect::<Vec<_>>(),
        [1, 2, 2, 2]
    );
    for d in &rack.documents[1..3] {
        assert_eq!(d.origin, origin(Kind::Variant, id(1), 1));
    }
    assert_eq!(rack.current().origin, origin(Kind::Fork, id(3), 2));
    assert_eq!(rack.current().design.model_version, 2);
    assert_eq!(grid.active, "43b1595ea97335d71c27ba441b1e908a");
    assert_eq!(
        grid.documents
            .iter()
            .map(|d| d.design.model.as_str())
            .collect::<Vec<_>>(),
        [
            "gridfinity-layout",
            "gridfinity-bin",
            "gridfinity-baseplate",
            "gridfinity-bin"
        ]
    );

    let nominal = &rack.live(&id(1)).unwrap().design;
    let mut changed = rack.live(&id(2)).unwrap().design.clone();
    changed.parameters["bays"].as_array_mut().unwrap().reverse();
    changed.parameters["bays"][0]["label"] = json!("Second");
    assert_eq!(
        compare(nominal, &changed).unwrap(),
        [
            "/bay_order/0: \"a\" → \"b\" ",
            "/bay_order/1: \"b\" → \"a\" ",
            "/bays/b/label: \"B\" → \"Second\" ",
            "/fit/bore_dmm: 3.6 → 3.4 mm",
            "/fit/channel_dmm: 2.8 → 2.7 mm",
            "/fit/nut_dmm: 5.9 → 5.7 mm",
        ]
    );
    let layout = &grid.current().design;
    let mut changed = layout.clone();
    changed.parameters["bins"]
        .as_array_mut()
        .unwrap()
        .swap(0, 3);
    changed.parameters["bins"][0]["bin"]["height"] = json!(5);
    assert_eq!(
        compare(layout, &changed).unwrap(),
        [
            "/bin_order/0: \"a\" → \"d\" ",
            "/bin_order/3: \"d\" → \"a\" ",
            "/bins/d/bin/height: 3 → 5 U",
        ]
    );
    assert_eq!(
        compare(nominal, layout).unwrap_err(),
        "Choose the same model and version"
    );
}

// Keep a real saved plan alongside a materialized fork and two editable solids.
fn mixed() -> Project {
    let mut p = Project::parse(PLANNED).unwrap();
    p.derive(id(1), "Assembly", Kind::Fork).unwrap();
    p.add(id(2), "Plate", design(PLATE)).unwrap();
    p.derive(id(3), "Variant", Kind::Variant).unwrap();
    p
}

#[test]
fn document_copy_and_variant_transfer_demand_without_placement_or_links() {
    let mut p = mixed();
    let source = p.documents[0].id.clone();
    p.activate(&source).unwrap();
    let mut plan = p.current().plan.clone().unwrap();
    let first = &mut plan.copies[0];
    first.allowed = 1 << first.turn;
    first.locked = true;
    p.save_plan(plan.clone()).unwrap();

    let private = reopen(&p.independent(id(10), id(11)).unwrap());
    assert_eq!(private.documents.len(), 1);
    assert!(private.current().origin.is_none());
    p.duplicate(id(12), "Second run", true).unwrap();
    let variant = reopen(&p);
    assert_eq!(
        variant.current().origin,
        origin(Kind::Variant, source.clone(), 1)
    );
    for doc in [private.current(), variant.current()] {
        let demand = doc.plan.as_ref().unwrap();
        assert_eq!(demand.document, doc.id);
        assert_eq!(demand.profile, plan.profile);
        assert_eq!(demand.copies.len(), plan.copies.len());
        for (c, old) in demand.copies.iter().zip(&plan.copies) {
            assert_eq!(c.occurrence, old.occurrence);
            assert_eq!(c.included, old.included);
            assert_eq!(
                (c.plate, c.locked, c.xy, c.turn, c.allowed),
                (None, false, [0, 0], 0, 15)
            );
        }
    }
    p.duplicate(id(13), "Design only", false).unwrap();
    assert!(p.current().plan.is_none());
    assert_eq!(p.live(&source).unwrap().plan.as_ref(), Some(&plan));
}

#[test]
fn mixed_project_keeps_independent_variants_and_historical_origins_in_trash() {
    let mut p = mixed();
    let layout = p.documents[0].clone();
    assert_eq!(
        p.documents[1].origin,
        origin(Kind::Fork, layout.id.clone(), 1)
    );
    assert_eq!(p.active, id(3));
    assert_eq!(p.current().origin, origin(Kind::Variant, id(2), 1));
    let variant = p.current().clone();
    p.first();
    p.activate(&id(2)).unwrap();
    let mut next = p.current().design.clone();
    next.parameters["parameters"][0]["expr"]["literal"]["value"] = json!(120);
    p.commit(next).unwrap();
    p.commit(p.current().design.clone()).unwrap();
    assert_eq!(p.current().revision, 2);
    let edited = p.current().clone();
    p.trash(&id(2), true).unwrap();
    assert_eq!(p.current(), &variant);
    assert!(p.live(&id(2)).is_none());
    assert_eq!(
        p.activate(&id(2)).unwrap_err(),
        "Unknown or trashed document"
    );
    p.trash(&layout.id, true).unwrap();
    let mut p = reopen(&p);
    assert_eq!(p.current(), &variant);
    p.trash(&id(2), false).unwrap();
    p.trash(&layout.id, false).unwrap();
    assert_eq!(p.live(&id(2)), Some(&edited));
    assert_eq!(p.live(&layout.id), Some(&layout));
    assert_eq!(p.current(), &variant);
    reopen(&p);
}

#[test]
fn mixed_project_version_counts_hidden_plans_and_rejects_stale_saves() {
    let mut p = mixed();
    let source = p.documents[0].clone();
    let plan = source.plan.unwrap();
    assert!(p.documents[1..].iter().all(|d| d.plan.is_none()));
    p.trash(&source.id, true).unwrap();
    p.delete_plan();
    assert_eq!(p.project_version, 2);
    let mut wrong = p.clone();
    wrong.project_version = 1;
    let version_error = "/project_version: expected 1 without plans or 2 with plans";
    assert_eq!(
        Project::parse(&to_vec(&wrong).unwrap()).unwrap_err(),
        version_error
    );
    p.trash(&source.id, false).unwrap();
    p.activate(&source.id).unwrap();
    p.delete_plan();
    assert_eq!(reopen(&p).project_version, 1);
    wrong = p.clone();
    wrong.project_version = 2;
    assert_eq!(
        Project::parse(&to_vec(&wrong).unwrap()).unwrap_err(),
        version_error
    );
    p.save_plan(plan.clone()).unwrap();
    assert_eq!(reopen(&p).project_version, 2);
    let mut changed = source.design;
    changed.parameters["bins"][0]["bin"]["height"] = json!(4);
    p.commit(changed).unwrap();
    let before = reopen(&p);
    assert_eq!(p.current().revision, 2);
    assert_eq!(p.current().plan.as_ref(), Some(&plan));
    assert_eq!(
        p.save_plan(plan).unwrap_err(),
        "Review the current source first"
    );
    assert_eq!(p, before);
}

#[test]
fn mixed_project_rejects_bad_origins_and_invalid_inactive_or_trashed_documents() {
    let p = mixed();
    for trashed in [false, true] {
        let mut bad = p.clone();
        bad.trash(&p.documents[0].id, trashed).unwrap();
        bad.documents[0].plan.as_mut().unwrap().revision = 2;
        assert_eq!(
            Project::parse(&to_vec(&bad).unwrap()).unwrap_err(),
            "/documents/0/plan: invalid source"
        );
        bad.documents[0].plan = p.documents[0].plan.clone();
        bad.documents[0].design.parameters["bins"][3]["x"] = json!(0);
        assert_eq!(
            Project::parse(&to_vec(&bad).unwrap()).unwrap_err(),
            "/documents/0/design/bins/3/x: gridfinity.input"
        );

        let mut bad = p.clone();
        bad.trash(&id(2), trashed).unwrap();
        reopen(&bad);
        bad.documents[2].design.parameters["root"]["id"] = json!("missing");
        assert_eq!(
            Project::parse(&to_vec(&bad).unwrap()).unwrap_err(),
            "/documents/2/design/root: root.invalid"
        );
        let mut bad = p.clone();
        bad.trash(&id(1), trashed).unwrap();
        bad.documents[1].design = design(MOUNT);
        assert_eq!(
            Project::parse(&to_vec(&bad).unwrap()).unwrap().documents[1]
                .design
                .model_version,
            2
        );
        bad.documents[1].design.parameters["instances"][0]["name"] = json!(" ");
        assert_eq!(
            Project::parse(&to_vec(&bad).unwrap()).unwrap_err(),
            "/documents/1/design/instances/0/name: placement.name"
        );
    }
    let mut bad = p.clone();
    bad.documents[2].origin = origin(Kind::Variant, id(3), 1);
    assert_eq!(
        Project::parse(&to_vec(&bad).unwrap()).unwrap_err(),
        "/documents/2/origin: cycle"
    );
    for invalid in [
        origin(Kind::Variant, id(2), 2),
        origin(Kind::Variant, id(1), 1),
        origin(Kind::Fork, id(2), 1),
    ] {
        let mut bad = p.clone();
        bad.documents[3].origin = invalid;
        assert_eq!(
            Project::parse(&to_vec(&bad).unwrap()).unwrap_err(),
            "/documents/3/origin: invalid source, kind or revision"
        );
    }
}

#[test]
fn mixed_project_rejects_bad_first_parts_and_counts_trash_toward_capacity() {
    let mut p = mixed();
    let mut invalid = Document::default();
    invalid.root.id = "missing".into();
    let mut target = Some(p.clone());
    let result = accept(
        &Authority::capture(7, Some(&p)),
        7,
        &mut target,
        Request::First(invalid, id(4)),
    );
    assert_eq!(
        result.err().as_deref(),
        Some("root.invalid /root · missing: got Solid; select an existing solid output")
    );
    assert_eq!(target.as_ref(), Some(&p));
    for n in 4..=7 {
        p.add(id(n), "Ring", design(RING)).unwrap();
    }
    p.trash(&id(4), true).unwrap();
    let before = reopen(&p);
    assert_eq!(
        p.derive(id(8), "Extra", Kind::Variant).unwrap_err(),
        "Eight documents including trash. Start another project."
    );
    assert_eq!(p, before);
}

#[test]
fn first_primitive_cannot_cross_a_mount_or_project_change() {
    let original = mixed();
    let standalone = Authority::capture(7, None);
    let local = Authority::capture(7, Some(&original));
    for (expected, mount, mut target) in [
        (&standalone, 8, None),
        (&standalone, 7, Some(original.clone())),
        (&local, 7, None),
        (&local, 8, Some(original.clone())),
    ] {
        let before = target.clone();
        let first = || Request::First(Document::default(), id(4));
        assert_eq!(
            accept(expected, mount, &mut target, first())
                .err()
                .as_deref(),
            Some("Document changed; reopen the part")
        );
        assert_eq!(target, before);
        let current = Authority::capture(mount, target.as_ref());
        let accepted = accept(&current, mount, &mut target, first()).unwrap();
        assert_eq!(accepted.session.revision(), 0);
        assert_eq!(accepted.session.history_lengths(), (0, 0));
        if let Some(p) = target {
            assert_eq!(p.documents.len(), original.documents.len() + 1);
            assert_eq!(p.active, id(4));
            assert_eq!(reopen(&p).current().design, accepted.design);
        }
    }
}

#[test]
fn pending_edit_requires_same_project_document_and_revision_even_with_identical_source() {
    let p = mixed();
    let expected = Authority::capture(7, Some(&p));
    let session = Session::new(Document::open(&p.current().design).unwrap()).unwrap();
    let cmd = Command::parse(
        include_bytes!("../../../examples/solid/width.apply.json"),
        true,
    )
    .unwrap()
    .remove(0);
    let mut switched = p.clone();
    switched.activate(&id(2)).unwrap();
    let mut other = p.clone();
    other.id = id(100);
    let mut newer = p.clone();
    newer.documents[3].revision += 1;
    for changed in [switched, other, newer] {
        let mut target = Some(changed.clone());
        let result = accept(
            &expected,
            7,
            &mut target,
            Request::Edit(&session, cmd.clone()),
        );
        assert_eq!(
            result.err().as_deref(),
            Some("Document changed; reopen the part")
        );
        assert_eq!(target, Some(changed));
        assert_eq!(session.history_lengths(), (0, 0));
    }
    let mut original = Some(p);
    let accepted = accept(&expected, 7, &mut original, Request::Edit(&session, cmd)).unwrap();
    let saved = reopen(&original.unwrap());
    assert_eq!(saved.current().design, accepted.design);
    assert_eq!(saved.current().revision, 2);
    assert_eq!(accepted.session.history_lengths(), (1, 0));
}

fn diagnostic(d: Diagnostic, code: &str, path: &str) {
    assert!(!d.warning);
    assert_eq!(
        (d.code.as_str(), d.path.as_str()),
        (code, path),
        "{}",
        d.message
    );
}

#[test]
fn invalid_solid_files_fail_at_the_expected_boundary() {
    let duplicate = include_bytes!("../../../examples/solid/invalid/duplicate.json");
    diagnostic(
        preflight(duplicate, DESIGN_BYTES).unwrap_err(),
        "doc.duplicate",
        "/parameters/history",
    );
    for (raw, code, path) in [
        (
            include_bytes!("../../../examples/solid/invalid/cycle.json").as_slice(),
            "graph.cycle",
            "/parameters/0",
        ),
        (
            include_bytes!("../../../examples/solid/invalid/future.json").as_slice(),
            "model.version",
            "/model_version",
        ),
        (MOUNT, "model.unknown", "/model"),
    ] {
        diagnostic(Document::open(&design(raw)).unwrap_err(), code, path);
        diagnostic(
            cad_documents::open_solid(&design(raw)).unwrap_err(),
            code,
            path,
        );
    }
}

fn replay(raw: &[u8], commands: &[u8]) -> Session {
    let mut build = Session::new(Document::default()).unwrap();
    for command in Command::parse(commands, false).unwrap() {
        build.apply(command).unwrap();
    }
    let doc = Document::open(&design(raw)).unwrap();
    assert_eq!(build.document(), &doc);
    Session::new(doc).unwrap()
}

// The suffix is persisted in attachments. Pin the complete key independently
// of the implementation, including when a dimension moves its frame.
fn check_frames(doc: &Document, expected: &[(&str, [f64; 3])], anchor: &str) {
    let frames = doc.frames().unwrap();
    assert_eq!(frames.len(), expected.len());
    for &(key, origin) in expected {
        let f = &frames[key];
        assert_eq!(f.origin_mm, origin, "{key}");
        assert_eq!(
            f.axes(),
            [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            "{key}"
        );
    }
    let anchors = Assembly::snapshot(Design::new(doc)).unwrap().anchors(0);
    assert_eq!(anchors, doc.keyed_frames().unwrap());
    assert_eq!(anchors.len(), frames.len());
    let (_, pose) = anchors.iter().find(|(k, _)| k == anchor).unwrap();
    let key = anchor.split(':').nth(2).unwrap();
    assert_eq!(pose.translation(), frames[key].origin_mm);
}

fn plate_frames(doc: &Document, x: f64) {
    check_frames(
        doc,
        &[
            ("datum.xy", [0.; 3]),
            ("blank.base", [0.; 3]),
            ("tool.base", [0.; 3]),
            ("first.base", [-x, -22., -1.]),
            ("array.base/0/0", [-x, -22., -1.]),
            ("array.base/0/1", [-x, 22., -1.]),
            ("array.base/1/0", [x, -22., -1.]),
            ("array.base/1/1", [x, 22., -1.]),
            ("holes.tool/array/0/0", [-x, -22., -1.]),
            ("holes.tool/array/0/1", [-x, 22., -1.]),
            ("holes.tool/array/1/0", [x, -22., -1.]),
            ("holes.tool/array/1/1", [x, 22., -1.]),
        ],
        "part:v2:holes.tool/array/1/1:e477b7590b78c25336238d85e6d750642cce6541e6871c3b2262c3a70a98b9f1",
    );
}

#[test]
fn plate_replay_tracks_linked_frames_bypass_order_and_history() {
    let mut s = replay(
        PLATE,
        include_bytes!("../../../examples/solid/plate.replay.json"),
    );
    plate_frames(s.document(), 42.);
    let edits = Command::parse(
        include_bytes!("../../../examples/solid/plate.edits.json"),
        false,
    )
    .unwrap();
    assert_eq!(edits.len(), 8);
    for (i, cmd) in edits.into_iter().enumerate() {
        let before = s.document().clone();
        let change = s.apply(cmd).unwrap();
        assert_eq!(change.revision, i as u64 + 1);
        assert_eq!(change.geometry_changed, i < 4);
        assert_eq!(change.plan.values["x"], (Unit::Mm, -52.));
        assert_eq!(change.plan.values["px"], (Unit::Mm, 104.));
        assert_eq!(
            change.plan.values["diameter"],
            (Unit::Mm, if i == 0 { 4.5 } else { 6. })
        );
        if i == 2 {
            assert_eq!(change.plan.active, ["blank", "holes"]);
            assert_eq!(s.document().frames().unwrap().len(), 2);
            diagnostic(
                s.document().frame("holes.tool/array/1/1").unwrap_err(),
                "ref.missing",
                "/root",
            );
        } else {
            plate_frames(s.document(), 52.);
        }
        if i == 4 {
            assert_eq!(
                compare(&Design::new(&before), &Design::new(s.document())).unwrap(),
                [
                    "/history_order/0: \"blank\" → \"tool\" ",
                    "/history_order/1: \"tool\" → \"blank\" ",
                ]
            );
        }
        let label = if i == 5 || i == 7 {
            "Overall width"
        } else {
            "Width"
        };
        assert_eq!(s.document().parameters[0].label, label);
        assert_eq!(
            s.history_lengths(),
            if i == 6 { (5, 1) } else { ((i + 1).min(6), 0) }
        );
    }
}

#[test]
fn ring_replay_tracks_bore_and_rejects_stale_commands_without_consuming_history() {
    let mut s = replay(
        RING,
        include_bytes!("../../../examples/solid/ring.replay.json"),
    );
    let frames = |doc: &Document| {
        check_frames(
            doc,
            &[
                ("datum.xy", [0.; 3]),
                ("disc.base", [0.; 3]),
                ("tool.base", [0.; 3]),
                ("bore.base", [0., 0., -1.]),
                ("ring.tool/bore", [0., 0., -1.]),
            ],
            "part:v2:ring.tool/bore:a4622335c0a8c75e3cd0f55be3b6661a3b3bbbfd868ece856b834d413206f346",
        )
    };
    frames(s.document());
    assert_eq!(
        s.document().compile().unwrap().values["inner"],
        (Unit::Mm, 10.)
    );
    let edits = Command::parse(
        include_bytes!("../../../examples/solid/ring.edits.json"),
        false,
    )
    .unwrap();
    assert_eq!(edits.len(), 1);
    let change = s.apply(edits[0].clone()).unwrap();
    assert!(change.geometry_changed);
    assert_eq!(change.plan.values["inner"], (Unit::Mm, 12.));
    assert_eq!(
        change.affected.into_iter().collect::<Vec<_>>(),
        ["bore", "disc", "inner", "outer", "ring", "tool"]
    );
    frames(s.document());
    let before = s.document().clone();
    diagnostic(
        s.apply(edits[0].clone()).err().unwrap(),
        "edit.revision",
        "/expected_revision",
    );
    assert_eq!(s.document(), &before);
    assert_eq!(s.revision(), 1);
    assert_eq!(s.history_lengths(), (1, 0));
}
