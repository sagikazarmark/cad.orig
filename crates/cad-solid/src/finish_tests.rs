use super::*;
use serde_json::json;

fn solid(id: &str) -> Link {
    Link {
        id: id.into(),
        role: Role::Solid,
    }
}

fn pick(id: &str) -> Link {
    Link {
        id: id.into(),
        role: Role::Selection,
    }
}

fn mm(value: f64) -> Expr {
    Expr::Literal {
        unit: Unit::Mm,
        value,
    }
}

fn set(doc: &mut Document, id: &str, value: f64) {
    doc.parameters.iter_mut().find(|p| p.id == id).unwrap().expr = mm(value);
}

fn op<'a>(doc: &'a mut Document, id: &str) -> &'a mut Operation {
    &mut doc.history.iter_mut().find(|f| f.id == id).unwrap().op
}

fn selected(drilled: bool) -> Document {
    let design = serde_json::from_str(include_str!("../../../examples/sketch/mount.json")).unwrap();
    let mut doc = Document::open(&design).unwrap();
    if !drilled {
        doc.history.truncate(2);
        doc.root = solid("plate");
    }
    for (id, formula) in [("rad", "depth / 2"), ("step", "dia / 4")] {
        doc.parameters.push(Parameter {
            id: id.into(),
            symbol: id.into(),
            label: id.into(),
            expr: doc.parse_expression(formula).unwrap(),
        });
    }
    let mut session = Session::new(doc).unwrap();
    // Both picks predate the first finish, even when C is used on its result.
    for (id, point) in [("first", "a"), ("opposite", "c")] {
        let plan = session.document().compile().unwrap();
        let target = session.document().root.clone();
        let lineage = plan.selectable[&target.id].lineage.clone();
        apply(
            &mut session,
            Edit::Select {
                source: plan.source,
                id: id.into(),
                label: point.into(),
                target,
                reference: Box::new(Reference {
                    lineage,
                    member: Member::Edge(point.into()),
                }),
            },
        );
    }
    session.document().clone()
}

fn finish(doc: &Document, id: &str, op: Operation) -> Edit {
    Edit::Finish {
        source: doc.compile().unwrap().source,
        id: id.into(),
        label: id.into(),
        op,
        parameter: None,
    }
}

fn fillet(doc: &Document) -> Operation {
    Operation::Fillet {
        target: doc.root.clone(),
        selection: pick("first"),
        expected: Box::new(doc.compile().unwrap().selections["first"].clone()),
        radius: "rad".into(),
    }
}

fn chamfer(doc: &Document) -> Operation {
    Operation::Chamfer {
        target: doc.root.clone(),
        selection: pick("opposite"),
        expected: Box::new(doc.compile().unwrap().selections["opposite"].clone()),
        setback: "step".into(),
    }
}

fn finished(drilled: bool) -> Document {
    let doc = selected(drilled);
    let mut session = Session::new(doc.clone()).unwrap();
    apply(&mut session, finish(&doc, "round", fillet(&doc)));
    let doc = session.document();
    let next = finish(doc, "bevel", chamfer(doc));
    apply(&mut session, next);
    session.document().clone()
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
    let old = session.document().clone();
    let lengths = session.history_lengths();
    let revision = session.revision();
    let error = session.apply(batch(revision, edits)).err().unwrap();
    assert_eq!(session.document(), &old);
    assert_eq!(session.history_lengths(), lengths);
    assert_eq!(session.revision(), revision);
    error
}

fn formula(id: &str, text: &str) -> Edit {
    Edit::Formula {
        id: id.into(),
        text: text.into(),
    }
}

fn delete(id: &str) -> Edit {
    Edit::Delete { id: id.into() }
}

#[test]
fn finish_transcript_drives_both_sizes_and_preserves_the_original_picks() {
    let start = selected(true);
    let picks = start.compile().unwrap().selections;
    let mut session = Session::new(start.clone()).unwrap();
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
    let round = finish(&start, "round", fillet(&start));
    let change = run(&mut session, one(round));
    assert!(change.geometry_changed && session.reserved("round"));
    assert_eq!(session.document().root, solid("round"));
    assert_eq!(change.plan.values["rad"], (Unit::Mm, 3.));
    let rounded = session.document().clone();
    let bevel = finish(&rounded, "bevel", chamfer(&rounded));
    let change = run(&mut session, one(bevel.clone()));
    assert!(change.geometry_changed && session.reserved("bevel"));
    assert_eq!(session.document().root, solid("bevel"));
    assert_eq!(change.plan.values["step"], (Unit::Mm, 2.));
    for (id, target, selection, size) in [
        ("round", "pocket", "first", "rad"),
        ("bevel", "round", "opposite", "step"),
    ] {
        let f = session
            .document()
            .history
            .iter()
            .find(|f| f.id == id)
            .unwrap();
        assert_eq!(f.op.role(), Role::Solid);
        assert_eq!(f.op.links(), [&solid(target), &pick(selection)]);
        assert_eq!(f.op.properties(), [(size, Unit::Mm)]);
        assert_eq!(
            change.plan.dependencies[id],
            BTreeSet::from([target, selection, size].map(String::from))
        );
    }
    let both = session.document().clone();
    let radius = run(&mut session, one(formula("rad", "dia / 2")));
    assert!(radius.geometry_changed);
    assert_eq!(radius.plan.values["rad"], (Unit::Mm, 4.));
    assert_eq!(
        radius.affected,
        BTreeSet::from(["rad", "round", "bevel"].map(String::from))
    );
    let width = run(&mut session, one(formula("width", "100mm")));
    assert!(width.geometry_changed);
    for id in ["first", "opposite", "round", "bevel"] {
        assert!(width.affected.contains(id));
    }
    assert_eq!(width.plan.selections, picks);
    assert_eq!(width.plan.values["x"], (Unit::Mm, 88.));
    let wide = session.document().clone();
    let saved = Design::new(&wide);
    assert_eq!(saved.model_version, 2);
    let bytes = serde_json::to_vec_pretty(&saved).unwrap();
    let reopened = Document::open(&serde_json::from_slice(&bytes).unwrap()).unwrap();
    assert_eq!(reopened, wide);
    assert_eq!(reopened.compile().unwrap().source, width.plan.source);

    for _ in 0..2 {
        run(&mut session, Action::Undo);
    }
    assert_eq!(session.document(), &both);
    run(&mut session, Action::Undo);
    assert_eq!(session.document(), &rounded);
    assert_eq!(reject(&mut session, vec![bevel]).code, "edit.id");
    run(&mut session, Action::Undo);
    assert_eq!(session.document(), &start);
    assert!(session.reserved("round") && session.reserved("bevel"));
    for _ in 0..4 {
        run(&mut session, Action::Redo);
    }
    assert_eq!(session.document(), &wide);
    let mut replay = Session::new(start).unwrap();
    for cmd in Command::parse(&serde_json::to_vec(&commands).unwrap(), false).unwrap() {
        replay.apply(cmd).unwrap();
    }
    assert_eq!(replay.document(), &wide);
    assert_eq!(replay.revision(), session.revision());
}

#[test]
fn strict_wire_requires_typed_links_full_expected_reference_and_parameter_ids() {
    let doc = finished(true);
    let design = Design::new(&doc);
    for (i, kind, size, parameter, selection) in [
        (6, "fillet", "radius", "rad", "first"),
        (7, "chamfer", "setback", "step", "opposite"),
    ] {
        let path = format!("/history/{i}/op/{kind}");
        let fields = design.parameters.pointer(&path).unwrap();
        assert_eq!(fields[size], parameter);
        assert_eq!(
            fields["selection"],
            json!({"id":selection,"role":"selection"})
        );
        assert_eq!(
            fields["expected"],
            json!(doc.compile().unwrap().selections[selection])
        );
        for field in ["target", "selection", "expected", size] {
            let mut bad = design.clone();
            bad.parameters
                .pointer_mut(&path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(field);
            assert!(Document::open(&bad).is_err(), "{kind}.{field}");
        }
        for (field, invalid) in [
            (size, json!(2)),
            ("selection", json!([selection, "selection"])),
            ("propagate", json!(true)),
            ("expected", json!({"edge": 0})),
        ] {
            let mut bad = design.clone();
            bad.parameters.pointer_mut(&path).unwrap()[field] = invalid;
            assert!(Document::open(&bad).is_err(), "{kind}.{field}");
        }
    }
    let start = selected(false);
    let command = batch(0, vec![finish(&start, "round", fillet(&start))]);
    let mut explicit_null = json!(command);
    let fields = &mut explicit_null["action"]["batch"]["edits"][0]["finish"];
    assert!(fields.get("parameter").is_none());
    fields["parameter"] = serde_json::Value::Null;
    assert!(Command::parse(&serde_json::to_vec(&explicit_null).unwrap(), true).is_err());
    for field in ["source", "id", "label", "op"] {
        let mut bad = json!(command);
        bad["action"]["batch"]["edits"][0]["finish"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        assert!(Command::parse(&serde_json::to_vec(&bad).unwrap(), true).is_err());
    }
}

#[test]
fn fresh_parameter_and_finish_are_one_atomic_command() {
    for (id, size, expected) in [("round", "rad", 3.), ("bevel", "step", 2.)] {
        let mut doc = selected(true);
        let index = doc.parameters.iter().position(|p| p.id == size).unwrap();
        let fresh = doc.parameters.remove(index);
        let operation = if id == "round" {
            fillet(&doc)
        } else {
            chamfer(&doc)
        };
        let add = |parameter| Edit::Finish {
            id: id.into(),
            label: id.into(),
            source: doc.compile().unwrap().source,
            op: operation.clone(),
            parameter,
        };
        let mut session = Session::new(doc.clone()).unwrap();
        let wrong = Parameter {
            id: "unused".into(),
            ..fresh.clone()
        };
        assert_eq!(
            reject(&mut session, vec![add(Some(wrong))]).code,
            "edit.finish"
        );
        assert!(!session.reserved("unused"));
        assert_eq!(reject(&mut session, vec![add(None)]).code, "param.missing");
        for (expr, code) in [
            (mm(500.), "finish.size"),
            (Expr::Ref { id: size.into() }, "graph.cycle"),
            (doc.parse_expression("2deg").unwrap(), "param.units"),
            (
                doc.parse_expression("depth / depth").unwrap(),
                "param.units",
            ),
        ] {
            let bad = Parameter {
                expr,
                ..fresh.clone()
            };
            assert_eq!(reject(&mut session, vec![add(Some(bad))]).code, code);
            assert!(!session.reserved(id) && !session.reserved(size));
        }
        let bytes = serde_json::to_vec(&batch(0, vec![add(Some(fresh.clone()))])).unwrap();
        let change = session
            .apply(Command::parse(&bytes, true).unwrap().remove(0))
            .unwrap();
        assert_eq!(change.plan.values[size], (Unit::Mm, expected));
        assert_eq!(
            change.affected,
            BTreeSet::from([id, size].map(String::from))
        );
        assert_eq!(session.document().root, solid(id));
        assert_eq!(session.document().parameters.last(), Some(&fresh));
        let after = session.document().clone();
        session
            .apply(Command {
                expected_revision: 1,
                action: Action::Undo,
            })
            .unwrap();
        assert_eq!(session.document(), &doc);
        assert!(session.reserved(id) && session.reserved(size));
        assert_eq!(
            reject(&mut session, vec![Edit::Add { parameter: fresh }]).code,
            "edit.id"
        );
        session
            .apply(Command {
                expected_revision: 2,
                action: Action::Redo,
            })
            .unwrap();
        assert_eq!(session.document(), &after);
    }
}

#[test]
fn only_a_single_current_finish_can_allocate_and_advance_the_root() {
    let doc = selected(true);
    let mut session = Session::new(doc.clone()).unwrap();
    let add = finish(&doc, "round", fillet(&doc));
    let rename = Edit::Rename {
        id: "pocket".into(),
        label: "Drilled".into(),
    };
    let mut other = fillet(&doc);
    let Operation::Fillet { target, .. } = &mut other else {
        panic!()
    };
    *target = solid("plate");
    for edits in [
        vec![Edit::Insert {
            feature: Feature {
                id: "round".into(),
                label: "Round".into(),
                suppressed: false,
                op: fillet(&doc),
            },
        }],
        vec![add.clone(), rename.clone()],
        vec![rename.clone(), add.clone()],
        vec![add.clone(), finish(&doc, "bevel", chamfer(&doc))],
        vec![finish(&doc, "round", other)],
        vec![finish(&doc, "round", doc.history[1].op.clone())],
    ] {
        assert_eq!(reject(&mut session, edits).code, "edit.finish");
        assert!(!session.reserved("round") && !session.reserved("bevel"));
    }
    assert!(!apply(&mut session, rename).geometry_changed);
    assert_eq!(reject(&mut session, vec![add]).code, "edit.finish");
    let current = finish(session.document(), "round", fillet(&doc));
    let err = session
        .apply(batch(0, vec![current.clone()]))
        .err()
        .unwrap();
    assert_eq!(err.code, "edit.revision");
    assert!(!session.reserved("round"));
    for id in ["rad", "first", "a"] {
        let duplicate = finish(session.document(), id, fillet(&doc));
        assert_eq!(reject(&mut session, vec![duplicate]).code, "edit.id");
    }
    apply(&mut session, current);
    assert_eq!(session.document().root, solid("round"));
}

#[test]
fn links_are_checked_independently_of_their_declared_roles() {
    let doc = finished(false);
    for (stock, selection) in [
        (pick("first"), pick("first")),
        (solid("first"), pick("first")),
        (solid("plate"), solid("plate")),
        (solid("plate"), pick("plate")),
        (solid("plate"), solid("first")),
        (
            solid("plate"),
            Link {
                id: "outline".into(),
                role: Role::Sketch,
            },
        ),
    ] {
        let mut bad = doc.clone();
        let Operation::Fillet {
            target,
            selection: link,
            ..
        } = op(&mut bad, "round")
        else {
            panic!()
        };
        *target = stock;
        *link = selection;
        assert_eq!(bad.compile().unwrap_err().code, "port.type");
    }
    let mut cycle = doc;
    let Operation::Selection { target, .. } = op(&mut cycle, "opposite") else {
        panic!()
    };
    *target = solid("bevel");
    assert_eq!(cycle.compile().unwrap_err().code, "graph.cycle");
}

#[test]
fn exact_corner_and_full_lineage_are_required_even_for_valid_saved_picks() {
    let doc = selected(true);
    for (id, consumer, forbidden) in [
        ("first", "round", ["b", "c", "d"]),
        ("opposite", "bevel", ["a", "b", "d"]),
    ] {
        for member in forbidden
            .map(|p| Member::Edge(p.into()))
            .into_iter()
            .chain([Member::Face("bc".into())])
        {
            let mut bad = doc.clone();
            let Operation::Selection { reference, .. } = op(&mut bad, id) else {
                panic!()
            };
            reference.member = member;
            let operation = if consumer == "round" {
                fillet(&bad)
            } else {
                chamfer(&bad)
            };
            let add = finish(&bad, consumer, operation);
            let mut session = Session::new(bad).unwrap();
            assert_eq!(reject(&mut session, vec![add]).code, "finish.reference");
            assert!(!session.reserved(consumer));
        }
    }
    let both = finished(true);
    for id in ["round", "bevel"] {
        for i in 0..5 {
            let mut bad = both.clone();
            let (Operation::Fillet { expected, .. } | Operation::Chamfer { expected, .. }) =
                op(&mut bad, id)
            else {
                panic!()
            };
            match i {
                0 => expected.member = Member::Edge("b".into()),
                1 => expected.lineage.sides.swap(1, 2),
                2 => expected.lineage.cut.as_mut().unwrap().center = "alias".into(),
                3 => expected.lineage.cut.as_mut().unwrap().direction = Normal::Positive,
                _ => expected.lineage.cut = None,
            }
            assert_eq!(bad.compile().unwrap_err().code, "finish.reference");
            assert!(Document::open(&Design::new(&bad)).is_err());
        }
    }
}

#[test]
fn coincident_stock_and_pockets_cannot_substitute_for_the_original_producer() {
    for drilled in [false, true] {
        let mut doc = selected(drilled);
        let mut copy = doc
            .history
            .iter()
            .find(|f| f.id == doc.root.id)
            .unwrap()
            .clone();
        copy.id = "twin".into();
        doc.history.push(copy);
        let twin = doc.compile().unwrap().selectable["twin"].lineage.clone();
        for id in ["first", "opposite"] {
            let mut mixed = doc.clone();
            let Operation::Selection { target, reference } = op(&mut mixed, id) else {
                panic!()
            };
            *target = solid("twin");
            reference.lineage = twin.clone();
            let mut session = Session::new(mixed.clone()).unwrap();
            if id == "opposite" {
                apply(&mut session, finish(&mixed, "round", fillet(&mixed)));
            }
            let current = session.document();
            let add = if id == "first" {
                finish(current, "round", fillet(current))
            } else {
                finish(current, "bevel", chamfer(current))
            };
            assert_eq!(reject(&mut session, vec![add]).code, "finish.reference");
        }
        for first in [fillet(&doc), chamfer(&doc)] {
            let mut session = Session::new(doc.clone()).unwrap();
            apply(&mut session, finish(&doc, "one", first.clone()));
            let current = session.document();
            let repeat = finish(current, "two", fillet(current));
            assert_eq!(reject(&mut session, vec![repeat]).code, "finish.reference");
            if matches!(first, Operation::Chamfer { .. }) {
                let current = session.document();
                let repeat = finish(current, "two", chamfer(current));
                assert_eq!(reject(&mut session, vec![repeat]).code, "finish.reference");
            }
        }
    }
}

#[test]
fn properties_can_only_rebind_size_and_reselection_requires_removing_consumers() {
    let mut doc = finished(true);
    let mut session = Session::new(doc.clone()).unwrap();
    for id in ["round", "bevel"] {
        let original = op(&mut doc, id).clone();
        let properties = |op| Edit::Properties { id: id.into(), op };
        for i in 0..3 {
            let mut changed = original.clone();
            let (Operation::Fillet {
                target,
                selection,
                expected,
                ..
            }
            | Operation::Chamfer {
                target,
                selection,
                expected,
                ..
            }) = &mut changed
            else {
                panic!()
            };
            match i {
                0 => *target = solid("plate"),
                1 => *selection = pick(if id == "round" { "opposite" } else { "first" }),
                _ => expected.lineage.sides.swap(0, 3),
            }
            // Restoring within the batch would hide the forbidden write at compile time.
            let err = reject(
                &mut session,
                vec![properties(changed), properties(original.clone())],
            );
            assert_eq!(err.code, "edit.finish");
        }
        let err = reject(
            &mut session,
            vec![Edit::Rewire {
                id: id.into(),
                port: Port::Target,
                source: original.links()[0].clone(),
            }],
        );
        assert_eq!(err.code, "edit.finish");
        let mut resized = original;
        match &mut resized {
            Operation::Fillet { radius, .. } => *radius = "depth".into(),
            Operation::Chamfer { setback, .. } => *setback = "rad".into(),
            _ => panic!(),
        }
        let change = apply(&mut session, properties(resized));
        assert!(change.geometry_changed);
        assert!(change.affected.contains("bevel"));
    }
    apply(
        &mut session,
        Edit::Root {
            source: solid("pocket"),
        },
    );
    for id in ["first", "opposite", "plate", "pocket", "round", "bevel"] {
        reject(
            &mut session,
            vec![Edit::Suppress {
                id: id.into(),
                suppressed: true,
            }],
        );
    }
    for id in ["first", "opposite", "plate", "pocket", "round"] {
        reject(&mut session, vec![delete(id)]);
    }
    let reselect = |doc: &Document| {
        let plan = doc.compile().unwrap();
        Edit::Reselect {
            source: plan.source,
            id: "first".into(),
            target: doc.root.clone(),
            reference: Box::new(plan.selections["opposite"].clone()),
        }
    };
    let blocked = reselect(session.document());
    reject(&mut session, vec![blocked]);
    apply(&mut session, delete("bevel"));
    let blocked = reselect(session.document());
    reject(&mut session, vec![blocked]);
    apply(&mut session, delete("round"));
    let repair = reselect(session.document());
    let change = apply(&mut session, repair);
    assert_eq!(
        change.plan.selections["first"].member,
        Member::Edge("c".into())
    );
    let mut replacement = chamfer(session.document());
    let Operation::Chamfer { selection, .. } = &mut replacement else {
        panic!()
    };
    *selection = pick("first");
    let add = finish(session.document(), "replacement", replacement);
    apply(&mut session, add);
    assert_eq!(session.document().root, solid("replacement"));
}

#[test]
fn size_limits_apply_to_both_adjacent_sides_and_the_two_removal_squares() {
    let doc = finished(false);
    for (size, other) in [("rad", "step"), ("step", "rad")] {
        let mut session = Session::new(doc.clone()).unwrap();
        for value in ["-1mm", "0mm", "0.0999mm", "49.901mm", "50mm", "1001mm"] {
            let err = reject(&mut session, vec![formula(size, value)]);
            assert_eq!(err.code, "finish.size", "{size}={value}");
        }
        apply(&mut session, formula(size, "0.1mm"));
        apply(&mut session, formula(size, "49.9mm"));
        // The squares overlap along Y only. Shrinking X now overlaps both.
        apply(&mut session, formula(other, "30mm"));
        let err = reject(&mut session, vec![formula("width", "79mm")]);
        assert_eq!(err.code, "finish.size");
        apply(&mut session, formula(other, "1mm"));
        apply(&mut session, formula("height", "80mm"));
        apply(&mut session, formula("width", "50mm"));
        let err = reject(&mut session, vec![formula("width", "49.99mm")]);
        assert_eq!(err.code, "finish.size");
        let restored = apply(&mut session, formula(size, "depth / 2"));
        assert_eq!(restored.plan.values[size], (Unit::Mm, 3.));
    }
}

#[test]
fn bore_clearance_uses_the_nearest_point_of_each_square_in_solved_coordinates() {
    let doc = finished(true);
    for (size, at_c) in [("rad", false), ("step", true)] {
        let mut placed = doc.clone();
        set(&mut placed, size, 16.);
        // Local distances from A or C. The bore radius is 4. A diagonal
        // gap of (3,3) clears the square, although both projections overlap.
        let place = |doc: &mut Document, x, y| {
            set(doc, "x", if at_c { 80. - x } else { x });
            set(doc, "y", if at_c { 50. - y } else { y });
        };
        for (x, y) in [(19., 19.), (10., 20.1), (20.11, 10.)] {
            place(&mut placed, x, y);
            placed.compile().unwrap();
        }
        for (x, y) in [(18.8, 18.8), (10., 20.09), (20.09, 10.), (15., 15.)] {
            place(&mut placed, x, y);
            assert_eq!(placed.compile().unwrap_err().code, "finish.size");
        }
        place(&mut placed, 19., 19.);
        let mut session = Session::new(placed).unwrap();
        let err = reject(&mut session, vec![formula("dia", "9mm")]);
        assert_eq!(err.code, "finish.size");
        apply(&mut session, formula(size, "15mm"));
        apply(&mut session, formula("dia", "9mm"));
    }
}

#[test]
fn temporary_finish_tools_obey_the_reach_budget() {
    let mut failures = vec![];
    for (rounded, depth, legal, excessive) in [(true, 6., 800., 900.), (false, 1000., 990., 999.)] {
        let mut doc = selected(false);
        for (id, value) in [
            ("width", 1000.),
            ("height", 1000.),
            ("depth", depth),
            ("rad", 3.),
        ] {
            set(&mut doc, id, value);
        }
        let operation = if rounded { fillet(&doc) } else { chamfer(&doc) };
        let size = if rounded { "rad" } else { "step" };
        doc.history.push(Feature {
            id: "finish".into(),
            label: "Corner".into(),
            suppressed: false,
            op: operation,
        });
        for output in ["plate", "finish"] {
            doc.root = solid(output);
            set(&mut doc, size, legal);
            doc.compile().unwrap();
            set(&mut doc, size, excessive);
            match doc.compile() {
                Err(e) => assert_eq!(e.code, "budget.work"),
                Ok(_) => failures.push((size, output)),
            }
        }
    }
    assert!(
        failures.is_empty(),
        "accepted over-budget tools: {failures:?}"
    );
}

#[test]
fn literal_minimum_finish_clearances_survive_coordinate_rounding() {
    let mut failures = vec![];
    for (drilled, width, height, y, r, d, limit) in [
        (false, 80., 16.2, 15., 16.1, 2., "rad"),
        (false, 50.3, 50., 15., 30., 20.2, "step"),
        (true, 80., 50., 15.1, 3., 30.8, "step"),
    ] {
        for offset in [0., -141.25] {
            let mut doc = finished(drilled);
            for (id, value) in [
                ("width", width),
                ("height", height),
                ("y", y),
                ("rad", r),
                ("step", d),
            ] {
                set(&mut doc, id, value);
            }
            for row in &mut doc.history {
                if let Operation::Sketch(sketch) = &mut row.op {
                    for p in &mut sketch.points {
                        p.u += offset;
                        p.v += offset;
                    }
                }
            }
            if let Err(e) = doc.compile() {
                assert_eq!(e.code, "finish.size");
                failures.push((width, r, d, offset));
            }
            set(&mut doc, limit, if limit == "rad" { r } else { d } + 1e-9);
            assert_eq!(doc.compile().unwrap_err().code, "finish.size");
        }
    }
    assert!(failures.is_empty(), "nominal refusals: {failures:?}");
}

#[test]
fn bore_clearance_includes_the_scale_of_cancelled_operands() {
    for (origin, y) in [(0., 14.9), (999.7, -984.8)] {
        let mut doc = finished(true);
        let Operation::Sketch(sketch) = op(&mut doc, "bore") else {
            unreachable!()
        };
        sketch
            .points
            .iter_mut()
            .find(|p| p.id == "origin")
            .unwrap()
            .v = origin;
        set(&mut doc, "y", y);
        set(&mut doc, "step", 31.);
        let plan = doc.compile().unwrap();
        let bore = plan.selectable["pocket"].bore.unwrap();
        assert!((bore.center[1] - 14.9).abs() < 1e-12);
        set(&mut doc, "y", y + 1e-9);
        assert_eq!(doc.compile().unwrap_err().code, "finish.size");
    }
}

#[test]
fn disconnected_finishes_share_source_and_work_budgets() {
    let mut doc = selected(false);
    for i in 0..27 {
        let mut copy = doc.history[1].clone();
        copy.id = format!("spare{i}");
        doc.history.push(copy);
    }
    let mut session = Session::new(doc.clone()).unwrap();
    apply(&mut session, finish(&doc, "round", fillet(&doc)));
    let current = session.document();
    let add = finish(current, "bevel", chamfer(current));
    assert_eq!(reject(&mut session, vec![add]).code, "budget.source");
    assert!(!session.reserved("bevel"));

    let mut doc = selected(false);
    doc.history.push(Feature {
        id: "busy".into(),
        label: "Tools".into(),
        suppressed: false,
        op: Operation::Difference {
            target: solid("plate"),
            cutters: vec![solid("plate"); 32],
        },
    });
    assert_eq!(doc.compile().unwrap().booleans, 32);
    for operation in [fillet(&doc), chamfer(&doc)] {
        let mut too_much = doc.clone();
        too_much.history.push(Feature {
            id: "unused".into(),
            label: "Unused".into(),
            suppressed: false,
            op: operation,
        });
        assert_eq!(too_much.compile().unwrap_err().code, "budget.work");
    }
    let mut moved = finished(true);
    moved.parameters.push(Parameter {
        id: "offset".into(),
        symbol: "offset".into(),
        label: "Offset".into(),
        expr: mm(1950.),
    });
    moved.history.push(Feature {
        id: "away".into(),
        label: "Too far".into(),
        suppressed: false,
        op: Operation::Translate {
            input: solid("bevel"),
            x: "offset".into(),
            y: "step".into(),
            z: "step".into(),
        },
    });
    assert_eq!(moved.compile().unwrap_err().code, "budget.work");
}

fn relocated() -> Document {
    fn rename(value: &mut serde_json::Value) {
        use serde_json::Value::*;
        match value {
            String(s) => {
                let new = match s.as_str() {
                    "a" => "pt_73",
                    "c" => "pt_01",
                    "ab" => "lower",
                    "outline" => "boundary",
                    "plate" => "pad",
                    "pocket" => "drill",
                    "center" => "axis_pt",
                    "hole" => "circle_3",
                    "first" => "edge_9",
                    "opposite" => "edge_5",
                    "round" => "z9",
                    "bevel" => "a0",
                    "rad" => "tool_r",
                    "step" => "distance_2",
                    _ => return,
                };
                *s = new.into();
            }
            Array(items) => items.iter_mut().for_each(rename),
            Object(fields) => fields.values_mut().for_each(rename),
            _ => {}
        }
    }
    let mut value = json!(finished(true));
    rename(&mut value);
    let mut doc: Document = serde_json::from_value(value).unwrap();
    for f in &mut doc.history {
        if let Operation::Sketch(sketch) = &mut f.op {
            for p in &mut sketch.points {
                p.u -= 140.;
                p.v += 65.;
            }
            sketch.lines.reverse();
            sketch.points.reverse();
            sketch.profiles[0].edges.reverse();
        }
    }
    doc.history.reverse();
    doc.parameters.reverse();
    doc
}

#[test]
fn corner_order_is_geometric_and_survives_reordering_and_renaming() {
    let doc = relocated();
    let plan = doc.compile().unwrap();
    assert_eq!(
        plan.selections["edge_9"].member,
        Member::Edge("pt_73".into())
    );
    assert_eq!(
        plan.selections["edge_5"].member,
        Member::Edge("pt_01".into())
    );
    assert_eq!(plan.selectable["drill"].lo, [-140., 65., 0.]);
    assert_eq!(plan.selectable["drill"].hi, [-60., 115., 6.]);
    assert_eq!(Document::open(&Design::new(&doc)).unwrap(), doc);
    // Replace an upstream edge without changing the solved shape or the
    // selected corner. Even an inactive chain must detect the stale side.
    let mut session = Session::new(doc.clone()).unwrap();
    apply(
        &mut session,
        Edit::Root {
            source: solid("pad"),
        },
    );
    let mut changed = doc;
    let Operation::Sketch(sketch) = op(&mut changed, "boundary") else {
        panic!()
    };
    sketch
        .lines
        .iter_mut()
        .find(|l| l.id == "lower")
        .unwrap()
        .id = "replacement".into();
    for constraint in &mut sketch.constraints {
        if let Rule::Horizontal { line } = &mut constraint.rule
            && line.as_str() == "lower"
        {
            *line = "replacement".into();
        }
    }
    let edges = &mut sketch.profiles[0].edges;
    *edges.iter_mut().find(|id| id.as_str() == "lower").unwrap() = "replacement".into();
    let replace = Edit::Properties {
        id: "boundary".into(),
        op: Operation::Sketch(sketch.clone()),
    };
    assert_eq!(
        reject(&mut session, vec![replace]).code,
        "selection.changed"
    );
    assert!(!session.reserved("replacement"));
}

#[cfg(feature = "kernel")]
mod geometry {
    use super::*;
    use cad_kit::Build;
    use cadrum::{DVec3 as V, SurfaceKind};
    use std::f64::consts::PI;

    fn check(doc: &Document, offset: V, drilled: bool, width: f64, radius: f64, setback: f64) {
        let assembly = doc.build().unwrap();
        assert_eq!(assembly.instances.len(), 1);
        assert_eq!(assembly.parts.len(), 1);
        let body = &assembly.parts[0].solid;
        body.validate_single_shell().unwrap();
        let bore = if drilled { 16. * PI } else { 0. };
        let round = radius * radius * (1. - PI / 4.);
        let bevel = setback * setback / 2.;
        let volume = 6. * (50. * width - bore - round - bevel);
        assert!((body.volume() - volume).abs() <= 0.001);
        let [lo, hi] = body.bounding_box();
        assert!(lo.abs_diff_eq(offset, 0.0001));
        assert!(hi.abs_diff_eq(offset + V::new(width, 50., 6.), 0.0001));
        if radius > 0. {
            // The bore may have the very same radius. Only the quarter
            // cylinder has this lateral area.
            let matching = body.iter_face().filter(|face| {
                matches!(face.surface().unwrap().kind, SurfaceKind::Cylinder { radius: r }
                    if (r - radius).abs() <= 0.0001)
                    && (face.area() - 3. * PI * radius).abs() < 0.0001
            });
            assert_eq!(matching.count(), 1);
        }
        for z in [0.1, 3., 5.9] {
            let material = |x, y| body.contains(offset + V::new(x, y, z));
            assert_eq!(material(width - 12., 15.), !drilled);
            for x in [width - 7., 12.] {
                assert!(material(x, 15.));
            }
            if width == 100. {
                assert!(material(68., 15.));
            }
            // Bracket both diagonal intersections to the frozen tolerance.
            let a = radius * (1. - std::f64::consts::FRAC_1_SQRT_2);
            let c = setback / 2.;
            for delta in [-0.0001, 0.0001] {
                assert_eq!(material(a + delta, a + delta), delta > 0.);
                assert_eq!(material(width - c - delta, 50. - c - delta), delta > 0.);
            }
            assert!(material(width - 0.1, 0.1));
            assert!(material(0.1, 49.9));
        }
    }

    #[test]
    fn frozen_plate_has_exact_sections_with_either_finish_alone_and_in_sequence() {
        for drilled in [false, true] {
            for width in [80., 100.] {
                let mut doc = selected(drilled);
                set(&mut doc, "width", width);
                let mut single = Session::new(doc.clone()).unwrap();
                apply(&mut single, finish(&doc, "bevel", chamfer(&doc)));
                check(single.document(), V::ZERO, drilled, width, 0., 2.);
                let mut session = Session::new(doc.clone()).unwrap();
                apply(&mut session, finish(&doc, "round", fillet(&doc)));
                check(session.document(), V::ZERO, drilled, width, 3., 0.);
                let rounded = session.document();
                let add = finish(rounded, "bevel", chamfer(rounded));
                apply(&mut session, add);
                check(session.document(), V::ZERO, drilled, width, 3., 2.);
            }
        }
        check(&relocated(), V::new(-140., 65., 0.), true, 80., 3., 2.);
    }

    #[test]
    fn live_size_and_width_edits_change_geometry_and_invalid_sizes_evict_the_body() {
        let mut session = Session::new(finished(true)).unwrap();
        let mut live = Evaluation::default();
        let mut keys = BTreeSet::new();
        for (id, expr, width, r, s) in [
            ("rad", "depth / 2", 80., 3., 2.),
            ("rad", "dia / 2", 80., 4., 2.),
            ("width", "100mm", 100., 4., 2.),
            ("step", "rad - 1mm", 100., 4., 3.),
        ] {
            let change = apply(&mut session, formula(id, expr));
            assert!(keys.insert(change.plan.signature));
            let (trace, result) = live.evaluate(session.document(), false);
            assert!(trace.kernel_calls > 0);
            let expected = 6. * (width * 50. - 16. * PI - r * r * (1. - PI / 4.) - s * s / 2.);
            assert!((result.unwrap() - expected).abs() <= 0.001);
            check(session.document(), V::ZERO, true, width, r, s);
        }
        let mut invalid = session.document().clone();
        set(&mut invalid, "rad", 100.);
        let (trace, result) = live.evaluate(&invalid, false);
        assert_eq!(result.unwrap_err().code, "finish.size");
        assert_eq!(trace.kernel_calls, 0);
        assert!(invalid.build().is_err());
        let (trace, result) = live.evaluate(session.document(), false);
        assert!(trace.kernel_calls > 0);
        result.unwrap();
    }

    #[test]
    fn disconnected_assembly_identity_distinguishes_equal_saved_edges_and_targets() {
        let mut doc = finished(true);
        doc.root = solid("plate");
        for (id, other) in [("round", "duplicate"), ("opposite", "parallel")] {
            let mut row = doc.history.iter().find(|f| f.id == id).unwrap().clone();
            row.id = other.into();
            doc.history.push(row);
        }
        let mut keys = BTreeSet::new();
        for id in ["round", "duplicate"] {
            for pick_id in ["opposite", "parallel"] {
                let Operation::Chamfer {
                    target, selection, ..
                } = op(&mut doc, "bevel")
                else {
                    panic!()
                };
                *target = solid(id);
                *selection = pick(pick_id);
                keys.insert(doc.compile().unwrap().assembly_signature());
            }
        }
        assert_eq!(keys.len(), 4);
    }

    #[test]
    fn disconnected_changes_require_new_assembly_keys_and_live_checks_on_every_evaluation() {
        let mut doc = finished(true);
        let block = Document::default();
        let signature = block.compile().unwrap().signature;
        doc.history.extend(block.history);
        doc.parameters.extend(block.parameters);
        doc.root = block.root;
        let mut live = Evaluation::default();
        let mut keys = BTreeSet::new();
        let mut check = |doc: &Document| {
            let plan = doc.compile().unwrap();
            assert_eq!(plan.signature, signature);
            assert!(!plan.can_reuse_evaluation());
            assert!(keys.insert(plan.assembly_signature()));
            for _ in 0..2 {
                let (trace, result) = live.evaluate(doc, false);
                assert!((result.unwrap() - 1000.).abs() <= 0.001);
                for id in ["plate", "pocket", "round", "bevel"] {
                    assert!(trace.evaluated.iter().any(|item| item == id), "{trace:?}");
                }
            }
        };
        check(&doc);
        set(&mut doc, "rad", 4.);
        check(&doc);
        set(&mut doc, "step", 3.);
        check(&doc);
        // Identical stock, selections and sizes, but now two parallel results.
        let Operation::Chamfer { target, .. } = op(&mut doc, "bevel") else {
            panic!()
        };
        *target = solid("pocket");
        check(&doc);
        set(&mut doc, "step", 50.);
        let (trace, result) = live.evaluate(&doc, false);
        assert_eq!(result.unwrap_err().code, "finish.size");
        assert_eq!(trace.kernel_calls, 0);
        assert!(doc.build().is_err());
    }
}
