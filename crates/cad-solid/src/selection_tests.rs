use super::*;
use sha2::{Digest, Sha256};

fn mount() -> Document {
    let design = serde_json::from_str(include_str!("../../../examples/sketch/mount.json")).unwrap();
    Document::open(&design).unwrap()
}

fn solid(id: &str) -> Link {
    Link {
        id: id.into(),
        role: Role::Solid,
    }
}

fn sketch(doc: &mut Document, index: usize) -> &mut Sketch {
    let Operation::Sketch(s) = &mut doc.history[index].op else {
        panic!()
    };
    s
}

fn mm(value: f64) -> Expr {
    Expr::Literal {
        value,
        unit: Unit::Mm,
    }
}

// Spell out the witness independently of the compiler's candidate map.
fn reference(target: &str, member: Member) -> Reference {
    Reference {
        lineage: Lineage {
            extrusion: "plate".into(),
            sketch: "outline".into(),
            profile: "rim".into(),
            corners: ["a", "b", "c", "d"].map(String::from),
            sides: ["ab", "bc", "cd", "da"].map(String::from),
            cut: (target == "pocket").then(|| ThroughCut {
                feature: "pocket".into(),
                sketch: "bore".into(),
                profile: "cutout".into(),
                circle: "hole".into(),
                center: "center".into(),
                direction: Normal::Negative,
            }),
        },
        member,
    }
}

fn edge() -> Member {
    Member::Edge("c".into())
}

fn face() -> Member {
    Member::Face("bc".into())
}

fn saved(target: &str, member: Member) -> Feature {
    Feature {
        id: "pick".into(),
        label: "Exterior".into(),
        suppressed: false,
        op: Operation::Selection {
            target: solid(target),
            reference: Box::new(reference(target, member)),
        },
    }
}

fn source(doc: &Document) -> String {
    let mut design = Design::new(doc);
    design.parameters.sort_all_objects();
    let bytes = serde_json::to_vec(&design).unwrap();
    format!("{:x}", Sha256::digest(bytes))
}

fn select(doc: &Document, id: &str, member: Member) -> Edit {
    Edit::Select {
        source: source(doc),
        id: id.into(),
        label: "Exterior".into(),
        target: doc.root.clone(),
        reference: Box::new(reference(&doc.root.id, member)),
    }
}

fn reselect(doc: &Document, member: Member) -> Edit {
    Edit::Reselect {
        source: source(doc),
        id: "pick".into(),
        target: doc.root.clone(),
        reference: Box::new(reference(&doc.root.id, member)),
    }
}

fn batch(expected_revision: u64, edits: Vec<Edit>) -> Command {
    Command {
        expected_revision,
        action: Action::Batch { edits },
    }
}

fn apply(session: &mut Session, edit: Edit) -> Change {
    session
        .apply(batch(session.revision(), vec![edit]))
        .unwrap()
}

fn reject(session: &mut Session, edits: Vec<Edit>) -> Diagnostic {
    let before = session.document().clone();
    let history = session.history_lengths();
    let revision = session.revision();
    let error = session.apply(batch(revision, edits)).err().unwrap();
    assert_eq!(session.document(), &before);
    assert_eq!(session.history_lengths(), history);
    assert_eq!(session.revision(), revision);
    error
}

#[test]
fn all_exterior_members_are_non_solid_and_survive_a_driving_edit() {
    let doc = mount();
    let initial = doc.compile().unwrap();
    assert_eq!(initial.source, source(&doc));
    assert_eq!(initial.selectable.len(), 2);
    let mut session = Session::new(doc.clone()).unwrap();
    for target in ["pocket", "plate"] {
        apply(
            &mut session,
            Edit::Root {
                source: solid(target),
            },
        );
        let before = session.document().compile().unwrap();
        let map = &before.selectable[target];
        assert_eq!(map.lineage, reference(target, edge()).lineage);
        assert_eq!(map.lo, [0.; 3]);
        assert_eq!(map.hi, [80., 50., 6.]);
        for member in map
            .lineage
            .corners
            .iter()
            .cloned()
            .map(Member::Edge)
            .chain(map.lineage.sides.iter().cloned().map(Member::Face))
        {
            let id = format!("pick{}", session.revision());
            let edit = select(session.document(), &id, member.clone());
            let change = apply(&mut session, edit);
            assert!(!change.geometry_changed);
            assert_eq!(change.affected, BTreeSet::from([id.clone()]));
            assert_eq!(change.plan.selections[&id], reference(target, member));
            assert_eq!(
                change.plan.dependencies[&id],
                BTreeSet::from([target.to_owned()])
            );
            assert_eq!(change.plan.active, before.active);
            assert_eq!(change.plan.signature, before.signature);
            let op = &session.document().history.last().unwrap().op;
            assert_eq!(op.role(), Role::Selection);
            assert_eq!(op.links(), [&solid(target)]);
            assert!(op.properties().is_empty());
        }
    }
    let full = session.document().compile().unwrap();
    assert_eq!(full.selections.len(), 16);
    assert_eq!(session.document().frames().unwrap().len(), 1);
    let extra = select(session.document(), "extra", edge());
    assert_eq!(reject(&mut session, vec![extra]).code, "budget.selections");
    assert!(!session.reserved("extra"));
    let wide = apply(
        &mut session,
        Edit::Formula {
            id: "width".into(),
            text: "100mm".into(),
        },
    );
    assert!(wide.geometry_changed);
    assert_eq!(wide.plan.selections, full.selections);
    assert!(full.selections.keys().all(|id| wide.affected.contains(id)));
    for target in ["pocket", "plate"] {
        assert_eq!(wide.plan.selectable[target].hi, [100., 50., 6.]);
    }
    let mut too_many = session.document().clone();
    too_many.history.push(saved("pocket", face()));
    assert_eq!(too_many.compile().unwrap_err().code, "budget.selections");
    assert!(Document::open(&Design::new(&too_many)).is_err());
}

#[test]
fn selections_share_the_document_feature_budget() {
    let mut doc = mount();
    for i in 0..27 {
        let mut copy = doc.history[1].clone();
        copy.id = format!("plate{i}");
        doc.history.push(copy);
    }
    let mut session = Session::new(doc.clone()).unwrap();
    apply(&mut session, select(&doc, "pick", edge()));
    let extra = select(session.document(), "extra", face());
    assert_eq!(reject(&mut session, vec![extra]).code, "budget.source");
}

#[test]
fn translated_square_is_independent_of_endpoint_order_and_enumeration() {
    let mut doc = mount();
    doc.parameters[0].expr = mm(50.);
    for i in [0, 2] {
        let s = sketch(&mut doc, i);
        for p in &mut s.points {
            p.u -= 210.;
            p.v += 320.;
        }
        s.points.reverse();
        s.constraints.reverse();
    }
    doc.history.push(saved("pocket", face()));
    for mask in 0..16 {
        let mut reordered = doc.clone();
        let outline = sketch(&mut reordered, 0);
        for (i, line) in outline.lines.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                std::mem::swap(&mut line.start, &mut line.end);
            }
        }
        outline.lines.reverse();
        outline.profiles[0].edges.rotate_left(mask % 4);
        if mask & 4 != 0 {
            outline.profiles[0].edges.reverse();
        }
        reordered.history.reverse();
        reordered.parameters.reverse();
        let plan = reordered.compile().unwrap();
        let map = &plan.selectable["pocket"];
        assert_eq!(map.lo, [-210., 320., 0.]);
        assert_eq!(map.hi, [-160., 370., 6.]);
        assert_eq!(plan.selections["pick"], reference("pocket", face()));
    }
}

#[test]
fn narrow_translated_stock_uses_solved_bounds_and_persists_only_ids() {
    let mut doc = mount();
    doc.history.truncate(2);
    doc.root = solid("plate");
    doc.history.push(saved("plate", edge()));
    for p in &mut sketch(&mut doc, 0).points {
        p.u += 900.;
        p.v -= 950.;
    }
    doc.parameters[0].expr = mm(0.125);
    doc.parameters[2].expr = mm(0.25);
    let plan = doc.compile().unwrap();
    let map = &plan.selectable["plate"];
    assert_eq!(map.lo, [900., -950., 0.]);
    assert_eq!(map.hi, [900.125, -900., 0.25]);
    let saved = Design::new(&doc);
    assert_eq!(
        saved.parameters["history"][2]["op"]["selection"]["reference"],
        serde_json::json!({
            "lineage": {
                "extrusion": "plate", "sketch": "outline", "profile": "rim",
                "corners": ["a", "b", "c", "d"], "sides": ["ab", "bc", "cd", "da"]
            },
            "member": {"edge": "c"}
        })
    );
    assert_eq!(Document::open(&saved).unwrap(), doc);
}

// Rename the actual entities and all their uses, before adding the old
// witness. Each rewritten producer must still compile on its own.
fn exchange(doc: &Document, a: &str, b: &str) -> Document {
    fn swap(value: &mut serde_json::Value, a: &str, b: &str) {
        use serde_json::Value::*;
        match value {
            String(id) if id.as_str() == a => *id = b.into(),
            String(id) if id.as_str() == b => *id = a.into(),
            Array(items) => items.iter_mut().for_each(|v| swap(v, a, b)),
            Object(fields) => fields.values_mut().for_each(|v| swap(v, a, b)),
            _ => {}
        }
    }
    let mut value = serde_json::json!(doc);
    swap(&mut value, a, b);
    serde_json::from_value(value).unwrap()
}

fn stale(mut doc: Document) {
    doc.compile().unwrap();
    let mut pick = saved("pocket", edge());
    let Operation::Selection { target, .. } = &mut pick.op else {
        panic!()
    };
    *target = doc.root.clone();
    doc.history.push(pick);
    let error = doc.compile().unwrap_err();
    assert_eq!(error.code, "selection.changed");
    assert!(error.message.contains("pick"));
    assert!(Document::open(&Design::new(&doc)).is_err());
    assert!(Session::new(doc).is_err());
}

#[test]
fn every_part_of_the_path_matters_even_at_identical_dimensions() {
    let doc = mount();
    for id in [
        "outline", "rim", "plate", "a", "b", "c", "d", "ab", "bc", "cd", "da", "pocket", "bore",
        "cutout", "hole", "center",
    ] {
        stale(exchange(&doc, id, "replacement"));
    }
    // Same ID sets and geometry. Both swaps leave the selected corner C alone.
    stale(exchange(&doc, "a", "b"));
    stale(exchange(&doc, "ab", "cd"));
    let mut reversed = doc;
    let Operation::Pocket { direction, .. } = &mut reversed.history[3].op else {
        panic!()
    };
    *direction = Normal::Positive;
    let plan = reversed.compile().unwrap();
    let cut = plan.selectable["pocket"].lineage.cut.as_ref().unwrap();
    assert_eq!(cut.direction, Normal::Positive);
    stale(reversed);
}

#[test]
fn coincident_corners_are_ambiguous_even_when_the_contour_uses_shared_ids() {
    for split in [false, true] {
        for reverse in [false, true] {
            let mut doc = mount();
            let s = sketch(&mut doc, 0);
            s.points.push(Point {
                id: "alias".into(),
                u: 0.,
                v: 0.,
            });
            let (start, end) = if reverse {
                ("alias", "a")
            } else {
                ("a", "alias")
            };
            s.constraints.push(Constraint {
                id: "join".into(),
                rule: Rule::Coincident {
                    start: start.into(),
                    end: end.into(),
                },
            });
            if split {
                s.lines[0].start = "alias".into();
            }
            assert!(doc.compile().unwrap().selectable.is_empty());
            stale(doc);
        }
    }
}

#[test]
fn unsupported_history_and_suppressed_bypass_cannot_inherit_a_pick() {
    let mut tilted = mount();
    for i in [0, 2] {
        sketch(&mut tilted, i).plane = Plane::Xz;
    }
    let mut negative = mount();
    let Operation::Extrude { direction, .. } = &mut negative.history[1].op else {
        panic!()
    };
    *direction = Normal::Negative;
    for doc in [tilted, negative] {
        assert!(doc.compile().unwrap().selectable.is_empty());
        stale(doc);
    }
    for suppressed in [false, true] {
        let mut doc = mount();
        doc.history[3].op = Operation::Difference {
            target: solid("plate"),
            cutters: vec![solid("tool")],
        };
        doc.history[3].suppressed = suppressed;
        doc.history.push(Feature {
            id: "tool".into(),
            label: "Tool".into(),
            suppressed: false,
            op: Operation::Extrude {
                sketch: Link {
                    id: "bore".into(),
                    role: Role::Sketch,
                },
                profile: "cutout".into(),
                direction: Normal::Positive,
                depth: "depth".into(),
            },
        });
        let plan = doc.compile().unwrap();
        assert_eq!(plan.selectable.len(), 1);
        assert!(plan.selectable.contains_key("plate"));
        let mut session = Session::new(doc.clone()).unwrap();
        reject(&mut session, vec![select(&doc, "pick", edge())]);
        stale(doc);
    }
    let mut blind = mount();
    blind.parameters[5].expr = mm(3.);
    let Operation::Pocket { depth, .. } = &mut blind.history[3].op else {
        panic!()
    };
    *depth = PocketDepth::Blind("dia".into());
    assert!(!blind.compile().unwrap().selectable.contains_key("pocket"));
    stale(blind);
    let mut boss = mount();
    boss.history[3].op = Operation::Additive {
        target: solid("plate"),
        sketch: Link {
            id: "bore".into(),
            role: Role::Sketch,
        },
        profile: "cutout".into(),
        direction: Normal::Positive,
        depth: "depth".into(),
    };
    assert!(!boss.compile().unwrap().selectable.contains_key("pocket"));
    stale(boss);
}

#[test]
fn reject_forged_members_links_and_alternate_wire_encodings() {
    for member in [
        Member::Face("c".into()),
        Member::Edge("bc".into()),
        Member::Face("hole".into()),
        Member::Edge("center".into()),
        Member::Face("datum.xy".into()),
        Member::Face("top".into()),
    ] {
        let mut doc = mount();
        doc.history.push(saved("pocket", member));
        assert_eq!(doc.compile().unwrap_err().code, "selection.changed");
        assert!(Document::open(&Design::new(&doc)).is_err());
    }
    let mut doc = mount();
    doc.history.push(saved("pocket", edge()));
    for role in [Role::Solid, Role::Selection] {
        let link = Link {
            id: "pick".into(),
            role,
        };
        let mut invalid = doc.clone();
        invalid.root = link.clone();
        assert_eq!(invalid.compile().unwrap_err().code, "root.invalid");
        invalid.root = doc.root.clone();
        invalid.history.push(Feature {
            id: "diff".into(),
            label: "Invalid cutter".into(),
            suppressed: false,
            op: Operation::Difference {
                target: doc.root.clone(),
                cutters: vec![link],
            },
        });
        assert_eq!(invalid.compile().unwrap_err().code, "port.type");
    }
    let design = Design::new(&doc);
    let path = "/history/4/op/selection/reference";
    for (field, invalid) in [
        ("member", serde_json::json!({"edge": "c", "face": "bc"})),
        ("member", serde_json::json!({"edge": 2})),
        ("lineage/corners", serde_json::json!(["a", "b", "c"])),
        ("lineage/sides", serde_json::json!(["ab", "bc", "cd", "ab"])),
        ("lineage/cut", serde_json::Value::Null),
    ] {
        let mut bad = design.clone();
        *bad.parameters
            .pointer_mut(&format!("{path}/{field}"))
            .unwrap() = invalid;
        assert!(Document::open(&bad).is_err(), "{field}");
    }
    let mut bad = design;
    bad.parameters.pointer_mut(path).unwrap()["kernel_id"] = 42.into();
    assert!(Document::open(&bad).is_err());
}

#[test]
fn generic_edits_and_mixed_batches_cannot_create_or_repair_a_selection() {
    let doc = mount();
    let mut session = Session::new(doc.clone()).unwrap();
    let rename = Edit::Rename {
        id: "plate".into(),
        label: "Blank".into(),
    };
    let add = select(&doc, "pick", edge());
    for edits in [
        vec![Edit::Insert {
            feature: saved("pocket", edge()),
        }],
        vec![rename.clone(), add.clone()],
        vec![add.clone(), rename.clone()],
        vec![add.clone(), select(&doc, "second", face())],
        vec![Edit::Reselect {
            id: "plate".into(),
            source: source(&doc),
            target: doc.root.clone(),
            reference: Box::new(reference("pocket", edge())),
        }],
    ] {
        assert_eq!(reject(&mut session, edits).code, "edit.selection");
        assert!(!session.reserved("pick"));
    }
    apply(&mut session, add);
    let replace = reselect(session.document(), Member::Edge("a".into()));
    let properties = Edit::Properties {
        id: "pick".into(),
        op: saved("pocket", Member::Edge("a".into())).op,
    };
    let rewire = Edit::Rewire {
        id: "pick".into(),
        port: Port::Target,
        source: solid("plate"),
    };
    for edits in [
        vec![properties],
        vec![rewire.clone()],
        vec![
            rewire,
            Edit::Properties {
                id: "pick".into(),
                op: saved("plate", edge()).op,
            },
        ],
        vec![replace.clone(), rename.clone()],
        vec![rename, replace],
    ] {
        assert_eq!(reject(&mut session, edits).code, "edit.selection");
    }
    for id in ["pick", "plate", "pocket"] {
        reject(
            &mut session,
            vec![Edit::Suppress {
                id: id.into(),
                suppressed: true,
            }],
        );
    }
}

#[test]
fn digest_revision_current_root_and_complete_witness_are_independent_preconditions() {
    let doc = mount();
    let mut session = Session::new(doc.clone()).unwrap();
    let stale = select(&doc, "pick", edge());
    let rename = apply(
        &mut session,
        Edit::Rename {
            id: "pocket".into(),
            label: "Through hole".into(),
        },
    );
    assert!(!rename.geometry_changed);
    assert_ne!(rename.plan.source, source(&doc));
    assert_eq!(reject(&mut session, vec![stale]).code, "edit.selection");
    let current = select(session.document(), "pick", edge());
    let err = session
        .apply(batch(0, vec![current.clone()]))
        .err()
        .unwrap();
    assert_eq!(err.code, "edit.revision");
    assert_eq!(session.revision(), 1);
    for (target, witness) in [
        (solid("plate"), "plate"),
        (solid("pocket"), "plate"),
        (
            Link {
                id: "pocket".into(),
                role: Role::Selection,
            },
            "pocket",
        ),
    ] {
        let invalid = Edit::Select {
            source: rename.plan.source.clone(),
            id: "pick".into(),
            label: "Exterior".into(),
            target,
            reference: Box::new(reference(witness, edge())),
        };
        reject(&mut session, vec![invalid]);
    }
    assert!(!session.reserved("pick"));
    apply(&mut session, current);
    let stale = reselect(session.document(), Member::Edge("a".into()));
    let rename = apply(
        &mut session,
        Edit::Rename {
            id: "pick".into(),
            label: "Corner".into(),
        },
    );
    assert!(!rename.geometry_changed);
    assert_eq!(reject(&mut session, vec![stale]).code, "edit.selection");
    let invalid = Edit::Reselect {
        source: rename.plan.source,
        id: "pick".into(),
        target: solid("plate"),
        reference: Box::new(reference("plate", edge())),
    };
    assert_eq!(reject(&mut session, vec![invalid]).code, "edit.selection");
}

#[test]
fn inactive_selection_blocks_upstream_substitutions_until_explicitly_cleared() {
    let mut doc = mount();
    let mut spare = doc.history[1].clone();
    spare.id = "spare".into();
    doc.history.push(spare);
    let mut session = Session::new(doc.clone()).unwrap();
    apply(&mut session, select(&doc, "pick", face()));
    let switched = apply(
        &mut session,
        Edit::Root {
            source: solid("plate"),
        },
    );
    assert!(!switched.plan.active.iter().any(|id| id == "pocket"));
    assert_eq!(
        switched.plan.selections["pick"],
        reference("pocket", face())
    );
    let rewire = Edit::Rewire {
        id: "pocket".into(),
        port: Port::Target,
        source: solid("spare"),
    };
    let replace = Edit::Properties {
        id: "bore".into(),
        op: exchange(&doc, "center", "new_center").history[2].op.clone(),
    };
    for edit in [rewire.clone(), replace.clone()] {
        let err = reject(&mut session, vec![edit]);
        assert_eq!(err.code, "selection.changed");
        assert!(err.message.contains("pick"));
    }
    // Restoring the original ID within a batch would hide the substitution
    // from a check that only examined the final witness.
    let restore = Edit::Properties {
        id: "bore".into(),
        op: doc.history[2].op.clone(),
    };
    let err = reject(&mut session, vec![replace.clone(), restore]);
    assert_eq!(err.code, "edit.id");
    assert!(!session.reserved("new_center"));
    reject(
        &mut session,
        vec![Edit::Delete {
            id: "pocket".into(),
        }],
    );
    let clear = apply(&mut session, Edit::Delete { id: "pick".into() });
    assert!(!clear.geometry_changed);
    assert!(clear.plan.selections.is_empty());
    assert!(session.reserved("pick"));
    let reused = select(session.document(), "pick", face());
    assert_eq!(reject(&mut session, vec![reused]).code, "edit.id");
    let changed = session.apply(batch(3, vec![rewire, replace])).unwrap();
    assert!(!changed.geometry_changed);
    let restored = apply(
        &mut session,
        Edit::Root {
            source: solid("pocket"),
        },
    );
    let lineage = &restored.plan.selectable["pocket"].lineage;
    assert_eq!(lineage.extrusion, "spare");
    assert_eq!(lineage.cut.as_ref().unwrap().center, "new_center");
    let old = select(session.document(), "fresh", face());
    assert_eq!(reject(&mut session, vec![old]).code, "selection.changed");
    let fresh = Edit::Select {
        source: restored.plan.source,
        id: "fresh".into(),
        label: "New side".into(),
        target: solid("pocket"),
        reference: Box::new(Reference {
            lineage: lineage.clone(),
            member: face(),
        }),
    };
    let accepted = apply(&mut session, fresh);
    assert_eq!(accepted.plan.selections["fresh"].lineage, *lineage);
}

#[test]
fn transcript_reorders_reselects_and_restores_exact_references() {
    let doc = mount();
    let mut session = Session::new(doc.clone()).unwrap();
    let mut commands = Vec::new();
    let mut run = |session: &mut Session, action| {
        let command = Command {
            expected_revision: session.revision(),
            action,
        };
        commands.push(command.clone());
        session.apply(command).unwrap()
    };
    let one = |edit| Action::Batch { edits: vec![edit] };
    run(&mut session, one(select(&doc, "pick", edge())));
    let moved = run(
        &mut session,
        one(Edit::Reorder {
            id: "pick".into(),
            index: 0,
        }),
    );
    assert!(!moved.geometry_changed);
    assert_eq!(session.document().history[0], saved("pocket", edge()));
    let other = Member::Edge("a".into());
    let replacement = reselect(session.document(), other.clone());
    let replaced = run(&mut session, one(replacement));
    assert!(!replaced.geometry_changed);
    assert_eq!(
        replaced.plan.selections["pick"],
        reference("pocket", other.clone())
    );
    run(
        &mut session,
        one(Edit::Root {
            source: solid("plate"),
        }),
    );
    let inactive = session.document().clone();
    assert_eq!(inactive.history[0], saved("pocket", other));
    let repair = reselect(&inactive, edge());
    let repaired = run(&mut session, one(repair));
    assert!(!repaired.geometry_changed);
    assert_eq!(session.document().history[0], saved("plate", edge()));
    let final_doc = session.document().clone();
    for expected in [inactive, final_doc.clone()] {
        let encoded = serde_json::to_vec_pretty(&Design::new(&expected)).unwrap();
        let reopened = Document::open(&serde_json::from_slice(&encoded).unwrap()).unwrap();
        assert_eq!(reopened, expected);
        assert_eq!(reopened.compile().unwrap().source, source(&expected));
    }
    run(&mut session, Action::Undo);
    assert_eq!(
        session.document().history[0],
        saved("pocket", Member::Edge("a".into()))
    );
    assert_eq!(session.history_lengths(), (4, 1));
    let stale = reselect(&final_doc, edge());
    assert_eq!(reject(&mut session, vec![stale]).code, "edit.selection");
    run(&mut session, Action::Redo);
    assert_eq!(session.document(), &final_doc);
    for _ in 0..5 {
        run(&mut session, Action::Undo);
    }
    assert_eq!(session.document(), &doc);
    for _ in 0..5 {
        run(&mut session, Action::Redo);
    }
    assert_eq!(session.document(), &final_doc);
    let bytes = serde_json::to_vec(&commands).unwrap();
    let mut replay = Session::new(doc).unwrap();
    for command in Command::parse(&bytes, false).unwrap() {
        replay.apply(command).unwrap();
    }
    assert_eq!(replay.document(), &final_doc);
    assert_eq!(replay.revision(), session.revision());
    let mut malformed = serde_json::json!(commands[0]);
    let select = &mut malformed["action"]["batch"]["edits"][0]["select"];
    select.as_object_mut().unwrap().remove("source");
    assert!(Command::parse(&serde_json::to_vec(&malformed).unwrap(), true).is_err());
}

#[cfg(feature = "kernel")]
#[test]
fn evaluation_must_recheck_selection_changes_in_both_directions() {
    use cad_kit::Build;

    let plain = mount();
    let mut selected = plain.clone();
    selected.history.push(saved("pocket", edge()));
    let mut replaced = selected.clone();
    replaced.history[4] = saved("pocket", face());
    let mut live = Evaluation::default();
    let volume = live.evaluate(&plain, false).1.unwrap();
    assert_eq!(live.evaluate(&plain, false).0.kernel_calls, 0);
    for (transition, doc) in [
        ("select", &selected),
        ("reselect", &replaced),
        ("clear", &plain),
    ] {
        let (trace, result) = live.evaluate(doc, false);
        assert!(trace.kernel_calls > 0, "{transition}: {trace:?}");
        assert!((result.unwrap() - volume).abs() < 0.001);
    }
    let assembly = replaced.build().unwrap();
    assert_eq!(assembly.instances.len(), 1);
    assert_eq!(assembly.parts.len(), 1);
    let mut invalid = replaced;
    invalid.history[4] = saved("pocket", Member::Face("hole".into()));
    let (trace, result) = live.evaluate(&invalid, false);
    assert_eq!(result.unwrap_err().code, "selection.changed");
    assert_eq!(trace.kernel_calls, 0);
    assert!(live.evaluate(&plain, false).0.kernel_calls > 0);
}

#[cfg(feature = "kernel")]
#[test]
fn assembly_signature_distinguishes_witnesses_and_inactive_producer_plans() {
    let mut doc = mount();
    let active = doc.compile().unwrap();
    doc.history.push(saved("pocket", edge()));
    let selected = doc.compile().unwrap();
    assert_eq!(active.signature, selected.signature);
    assert_ne!(active.assembly_signature(), selected.assembly_signature());

    let block = Document::default();
    doc.history.extend(block.history);
    doc.parameters.extend(block.parameters);
    doc.root = block.root;
    let root = doc.compile().unwrap().signature;
    let mut keys = BTreeSet::new();
    let mut live = Evaluation::default();
    let mut check = |doc: &Document| {
        let plan = doc.compile().unwrap();
        assert_eq!(plan.active, ["block"]);
        assert_eq!(plan.signature, root);
        assert!(keys.insert(plan.assembly_signature()));
        let (trace, result) = live.evaluate(doc, false);
        assert!((result.unwrap() - 1000.).abs() < 0.001);
        for id in ["plate", "pocket"] {
            assert!(trace.evaluated.iter().any(|item| item == id), "{trace:?}");
        }
    };
    check(&doc);
    doc.history[4] = saved("pocket", face());
    check(&doc);
    // Same selected face, same solved shape, different lineage.
    check(&exchange(&doc, "center", "replacement"));
    // Same witness and removed volume, different inactive tool position.
    doc.parameters[4].expr = mm(22.);
    check(&doc);
    doc.parameters[0].expr = mm(100.);
    check(&doc);
    doc.history[4] = saved("plate", face());
    check(&doc);
    doc.history[4] = saved("plate", Member::Face("hole".into()));
    assert_eq!(
        live.evaluate(&doc, false).1.unwrap_err().code,
        "selection.changed"
    );
}
