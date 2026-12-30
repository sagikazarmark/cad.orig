use super::*;
use cad_input::preflight;
use serde_json::json;

fn doc(raw: &str) -> Document {
    Document::open(&serde_json::from_str(raw).unwrap()).unwrap()
}
fn plate() -> Document {
    doc(include_str!("../../../examples/solid/plate.json"))
}
fn set(d: &mut Document, id: &str, value: f64) {
    let p = d.parameters.iter_mut().find(|p| p.id == id).unwrap();
    p.expr = Expr::Literal {
        unit: Unit::Mm,
        value,
    };
}
fn cmd(r: u64, edits: Vec<Edit>) -> Command {
    Command {
        expected_revision: r,
        action: Action::Batch { edits },
    }
}
fn remove(id: &str) -> Edit {
    Edit::Delete { id: id.into() }
}
fn link(id: &str) -> Link {
    Link {
        id: id.into(),
        role: Role::Solid,
    }
}

#[test]
#[cfg(feature = "kernel")]
fn through_hole_must_clear_the_actual_stock() {
    let mut d = Document::default();
    for (name, value) in [("t", 5.), ("diam", 4.), ("over", 1.), ("zero", 0.)] {
        d.parameters.push(Parameter {
            id: name.into(),
            symbol: name.into(),
            label: name.into(),
            expr: Expr::Literal {
                unit: Unit::Mm,
                value,
            },
        });
    }
    let hole = Operation::SurfaceHole(Hole {
        thickness: "t".into(),
        diameter: "diam".into(),
        clearance: "zero".into(),
        overrun: "over".into(),
        bottom: false,
        radial: false,
        end: HoleEnd::Through,
        head: HoleHead::Plain,
    });
    for (id, op) in [
        ("tool", hole),
        (
            "place",
            Operation::Translate {
                input: link("tool"),
                x: "zero".into(),
                y: "zero".into(),
                z: "zero".into(),
            },
        ),
        (
            "cut",
            Operation::Difference {
                target: d.root.clone(),
                cutters: vec![link("place")],
            },
        ),
    ] {
        d.history.push(Feature {
            id: id.into(),
            label: id.into(),
            suppressed: false,
            op,
        });
    }
    d.root = link("cut");
    let mut eval = Evaluation::default();
    assert_eq!(eval.evaluate(&d, true).1.unwrap_err().code, "build.through");
    set(&mut d, "t", 10.);
    assert!(eval.evaluate(&d, true).1.is_ok());
    for (name, value) in [("z", 0.), ("rim", 8.), ("step", 2.)] {
        d.parameters.push(Parameter {
            id: name.into(),
            symbol: name.into(),
            label: name.into(),
            expr: Expr::Literal {
                unit: Unit::Mm,
                value,
            },
        });
    }
    let Operation::Translate { z, .. } = &mut d.history[2].op else {
        unreachable!()
    };
    *z = "z".into();
    let Operation::SurfaceHole(h) = &mut d.history[1].op else {
        unreachable!()
    };
    h.end = HoleEnd::Blind {
        depth: "diam".into(),
    };
    for bottom in [false, true] {
        let Operation::SurfaceHole(h) = &mut d.history[1].op else {
            unreachable!()
        };
        h.bottom = bottom;
        set(&mut d, "z", 0.);
        assert!(eval.evaluate(&d, true).1.is_ok());
        set(&mut d, "z", if bottom { 6. } else { -6. });
        assert_eq!(eval.evaluate(&d, true).1.unwrap_err().code, "build.hole");
    }
    let Operation::SurfaceHole(h) = &mut d.history[1].op else {
        unreachable!()
    };
    h.bottom = false;
    h.end = HoleEnd::Through;
    h.head = HoleHead::Counterbore {
        mouth: "rim".into(),
        recess: "step".into(),
    };
    set(&mut d, "over", 3.);
    set(&mut d, "z", 0.);
    assert!(eval.evaluate(&d, true).1.is_ok());
    set(&mut d, "z", 2.);
    assert_eq!(eval.evaluate(&d, true).1.unwrap_err().code, "build.hole");
    set(&mut d, "z", 0.);
    let Operation::Translate { x, .. } = &mut d.history[2].op else {
        unreachable!()
    };
    *x = "diam".into();
    assert_eq!(eval.evaluate(&d, true).1.unwrap_err().code, "build.hole");
}

#[test]
fn self_cut_is_rejected_before_publication() {
    let base = Document::default();
    let target = base.root.clone();
    let mut session = Session::new(base.clone()).unwrap();
    let feature = Feature {
        id: "cut".into(),
        label: "Cut".into(),
        suppressed: false,
        op: Operation::Difference {
            target: target.clone(),
            cutters: vec![target],
        },
    };
    let error = session
        .apply(cmd(
            0,
            vec![
                Edit::Insert { feature },
                Edit::Root {
                    source: link("cut"),
                },
            ],
        ))
        .err()
        .unwrap();
    assert_eq!(error.code, "edit.cutter");
    assert_eq!(session.document(), &base);
    assert_eq!(session.history_lengths(), (0, 0));
}

#[test]
fn solved_draft_keeps_authored_seeds_and_rejects_conflict_atomically() {
    let mut d = doc(include_str!("../../../examples/sketch/plate.json"));
    set(&mut d, "width", 90.125);
    let initial = d.compile().unwrap();
    let raw = &initial.sketches["outline"];
    let solved = &initial.solutions["outline"];
    assert_eq!(solved.freedom, 7);
    assert_eq!(solved.sketch.points[0].u, -10.125);
    let mut drawing =
        Drawing::new(raw.clone(), |id| id == "sk1").with_values(initial.values.clone());
    assert_eq!(drawing.finished(), *raw);
    let anchor = drawing
        .constrain(Rule::Fixed { point: "a".into() })
        .unwrap();
    assert_eq!(anchor, "sk2");
    assert_eq!(drawing.solution().unwrap().sketch.points[0].u, -10.125);
    assert!(drawing.move_point("b", [92., 0.]).is_err());
    drawing.move_point("b", [92., 1.]).unwrap();
    assert_eq!(drawing.sketch().points[1].u, 80.);
    assert_eq!(drawing.sketch().points[1].v, 1.);
    let before = drawing.finished();
    let rule = Rule::Distance {
        start: "a".into(),
        end: "b".into(),
        axis: Direction::U,
        value: "size".into(),
    };
    let conflict = drawing.constrain(rule.clone()).unwrap();
    assert_eq!(drawing.solution().unwrap_err().code, "sketch.conflict");
    assert!(drawing.move_point("b", [80., 3.]).is_err());
    let edit = |sketch| Edit::Properties {
        id: "outline".into(),
        op: Operation::Sketch(sketch),
    };
    let mut session = Session::new(d.clone()).unwrap();
    let rejected = session
        .apply(cmd(0, vec![edit(drawing.sketch().clone())]))
        .err()
        .unwrap();
    assert_eq!(rejected.code, "sketch.conflict");
    assert!(rejected.path.starts_with("/history/1/op/sketch"));
    assert!(!session.reserved(&conflict));
    assert_eq!(session.document(), &d);
    assert_eq!(session.history_lengths(), (0, 0));
    drawing.remove_constraint(&conflict).unwrap();
    assert_eq!(drawing.finished(), before);
    assert!(drawing.undo());
    assert_eq!(drawing.solution().unwrap_err().code, "sketch.conflict");
    assert!(drawing.undo());
    assert_ne!(drawing.constrain(rule).unwrap(), conflict);
    assert!(drawing.undo());
    let change = session
        .apply(cmd(0, vec![edit(drawing.finished())]))
        .unwrap();
    assert_eq!(change.plan.solutions["outline"].freedom, 5);
    assert_eq!(change.plan.signature, initial.signature);
    session
        .apply(Command {
            expected_revision: 1,
            action: Action::Undo,
        })
        .unwrap();
    assert_eq!(session.document(), &d);
    let again = session
        .apply(Command {
            expected_revision: 2,
            action: Action::Redo,
        })
        .unwrap();
    assert_eq!(again.plan.solutions, change.plan.solutions);
}

#[test]
fn aligned_initial_seeds_do_not_bypass_direction_on_parameter_edits() {
    let mut d = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(s) = &mut d.history[1].op else {
        unreachable!()
    };
    s.points[0].u = 80.;
    let mut session = Session::new(d.clone()).unwrap();
    for value in [0., -80.] {
        let e = Edit::Set {
            id: "width".into(),
            expr: Expr::Literal {
                unit: Unit::Mm,
                value,
            },
        };
        assert_eq!(
            session.apply(cmd(0, vec![e])).err().unwrap().code,
            "sketch.branch"
        );
        assert_eq!(session.document(), &d);
        assert_eq!(session.revision(), 0);
    }
}

#[test]
fn review_removing_conflict_restores_exact_seeds() {
    let mut d = doc(include_str!("../../../examples/sketch/plate.json"));
    set(&mut d, "width", 100.);
    let plan = d.compile().unwrap();
    let sketch = &plan.sketches["outline"];
    let mut drawing = Drawing::new(sketch.clone(), |_| false).with_values(plan.values);
    let id = drawing
        .constrain(Rule::Distance {
            start: "a".into(),
            end: "b".into(),
            axis: Direction::U,
            value: "size".into(),
        })
        .unwrap();
    assert_eq!(drawing.solution().unwrap_err().code, "sketch.conflict");
    drawing.remove_constraint(&id).unwrap();
    assert_eq!(drawing.sketch().points[0].u, 0.);
    assert_eq!(&drawing.finished(), sketch);
    assert!(drawing.undo());
    assert!(drawing.redo());
    assert_eq!(&drawing.finished(), sketch);
    drawing.move_point("a", [-20., 0.]).unwrap();
    assert_eq!(&drawing.finished(), sketch);
}

#[test]
fn exchanging_constraint_ids_cannot_reverse_a_span() {
    let mut d = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(sketch) = &mut d.history[1].op else {
        unreachable!()
    };
    sketch.points[0].u = 80.;
    sketch.constraints.push(Constraint {
        id: "datum".into(),
        rule: Rule::Fixed { point: "c".into() },
    });
    let mut exchanged = sketch.clone();
    exchanged.constraints[0].id = "datum".into();
    exchanged.constraints[1].id = "drive".into();
    let mut session = Session::new(d.clone()).unwrap();
    let edit = |sketch| Edit::Properties {
        id: "outline".into(),
        op: Operation::Sketch(sketch),
    };
    session
        .apply(cmd(0, vec![edit(exchanged.clone())]))
        .unwrap();
    let mut session = Session::new(d.clone()).unwrap();
    let change = Edit::Formula {
        id: "width".into(),
        text: "-80mm".into(),
    };
    let error = session
        .apply(cmd(0, vec![edit(exchanged.clone()), change.clone()]))
        .err()
        .unwrap();
    assert_eq!(error.code, "sketch.branch");
    assert_eq!(session.document(), &d);
    exchanged.constraints[0].id = "new_span".into();
    session
        .apply(cmd(0, vec![edit(exchanged), change]))
        .unwrap();
}

#[test]
fn redundant_zero_cannot_mask_an_established_direction() {
    let mut d = doc(include_str!("../../../examples/sketch/plate.json"));
    set(&mut d, "width", 4e-8);
    d.parameters.push(Parameter {
        id: "zero".into(),
        symbol: "zero".into(),
        label: "Zero".into(),
        expr: Expr::Literal {
            unit: Unit::Mm,
            value: 0.,
        },
    });
    let Operation::Sketch(s) = &mut d.history[1].op else {
        unreachable!()
    };
    s.points[0].u = 80.;
    let mut zero = s.constraints[0].clone();
    zero.id = "datum".into();
    let Rule::Distance { value, .. } = &mut zero.rule else {
        unreachable!()
    };
    *value = "zero".into();
    s.constraints.push(zero);
    let mut replaced = s.clone();
    replaced.constraints[1].rule = s.constraints[0].rule.clone();
    replaced.constraints[0].rule = Rule::Fixed { point: "c".into() };
    assert_eq!(
        d.compile().unwrap().solutions["outline"].redundant,
        ["datum"]
    );
    for (reverse, bad, good) in [(false, "-5mm", "5mm"), (true, "5mm", "-5mm")] {
        if reverse {
            let Rule::Distance { start, end, .. } = &mut replaced.constraints[1].rule else {
                unreachable!()
            };
            std::mem::swap(start, end);
        }
        let mut session = Session::new(d.clone()).unwrap();
        let edit = |text: &str| {
            cmd(
                0,
                vec![
                    Edit::Properties {
                        id: "outline".into(),
                        op: Operation::Sketch(replaced.clone()),
                    },
                    Edit::Formula {
                        id: "width".into(),
                        text: text.into(),
                    },
                ],
            )
        };
        let err = session.apply(edit(bad)).err().unwrap();
        assert_eq!(err.code, "sketch.branch");
        assert_eq!(session.document(), &d);
        assert_eq!(session.history_lengths(), (0, 0));
        session.apply(edit(good)).unwrap();
    }
    // A normal unrelated edit leaves the redundant equation intact.
    Session::new(d)
        .unwrap()
        .apply(cmd(
            0,
            vec![Edit::Formula {
                id: "size".into(),
                text: "12mm".into(),
            }],
        ))
        .unwrap();
}

#[test]
fn review_same_id_endpoint_swap_cannot_reverse_a_span() {
    let mut d = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(s) = &mut d.history[1].op else {
        unreachable!()
    };
    s.points[0].u = 80.;
    let mut replaced = s.clone();
    let Rule::Distance { start, end, .. } = &mut replaced.constraints[0].rule else {
        unreachable!()
    };
    std::mem::swap(start, end);
    let mut session = Session::new(d.clone()).unwrap();
    let result = session.apply(cmd(
        0,
        vec![Edit::Properties {
            id: "outline".into(),
            op: Operation::Sketch(replaced),
        }],
    ));
    assert_eq!(
        result.err().map(|d| d.code).as_deref(),
        Some("sketch.branch")
    );
    assert_eq!(session.document(), &d);
    assert_eq!(session.history_lengths(), (0, 0));
}

#[test]
fn review_residual_tolerance_cannot_reverse_a_drive() {
    let mut d = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(s) = &mut d.history[1].op else {
        unreachable!()
    };
    s.points[1].u = 0.;
    s.points[2].u = -10.;
    let distance = |id: &str, a: &str, b: &str, value: &str| Constraint {
        id: id.into(),
        rule: Rule::Distance {
            start: a.into(),
            end: b.into(),
            axis: Direction::U,
            value: value.into(),
        },
    };
    s.constraints = vec![
        Constraint {
            id: "pin".into(),
            rule: Rule::Fixed { point: "c".into() },
        },
        distance("ca", "c", "a", "size"),
        distance("cb", "c", "b", "width"),
        distance("ab_drive", "a", "b", "tiny"),
    ];
    d.parameters.push(Parameter {
        id: "tiny".into(),
        symbol: "tiny".into(),
        label: "Tiny".into(),
        expr: Expr::Literal {
            unit: Unit::Mm,
            value: 4e-8,
        },
    });
    set(&mut d, "width", 10.00000004);
    let mut session = Session::new(d.clone()).unwrap();
    for width in [9.99999996, 10.] {
        let result = session.apply(cmd(
            0,
            vec![Edit::Set {
                id: "width".into(),
                expr: Expr::Literal {
                    unit: Unit::Mm,
                    value: width,
                },
            }],
        ));
        assert_eq!(
            result.err().map(|d| d.code).as_deref(),
            Some("sketch.branch")
        );
        assert_eq!(session.document(), &d);
    }
}

#[test]
fn exit_review_conflicting_projection_restores_pre_addition_draft() {
    let mut doc = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(s) = &mut doc.history[1].op else {
        unreachable!()
    };
    for (p, u) in s.points.iter_mut().zip([0., 0., -10., -2e-8]) {
        p.u = u;
    }
    let drive = |a: &str, b: &str, value: &str| Rule::Distance {
        start: a.into(),
        end: b.into(),
        axis: Direction::U,
        value: value.into(),
    };
    s.constraints = vec![
        Constraint {
            id: "pin_c".into(),
            rule: Rule::Fixed { point: "c".into() },
        },
        Constraint {
            id: "ca_drive".into(),
            rule: drive("c", "a", "size"),
        },
        Constraint {
            id: "cb_drive".into(),
            rule: drive("c", "b", "shift"),
        },
        Constraint {
            id: "tiny_drive".into(),
            rule: drive("a", "b", "tiny"),
        },
        Constraint {
            id: "adjacent_drive".into(),
            rule: drive("a", "d", "adjacent"),
        },
    ];
    let values = Values::from([
        ("size".into(), (Unit::Mm, 10.)),
        ("shift".into(), (Unit::Mm, 9.99999996)),
        ("tiny".into(), (Unit::Mm, 0.)),
        ("adjacent".into(), (Unit::Mm, -2e-8)),
    ]);
    let mut drawing = Drawing::new(s.clone(), |_| false).with_values(values);
    for v in [50., 48.] {
        drawing.move_point("d", [-2e-8, v]).unwrap();
        let before = drawing.finished();
        let solved = drawing.solution().unwrap();
        let id = drawing.constrain(drive("b", "d", "size")).unwrap();
        assert_eq!(drawing.solution().unwrap_err().code, "sketch.conflict");
        drawing.remove_constraint(&id).unwrap();
        assert_eq!(drawing.finished(), before);
        assert_eq!(drawing.solution().unwrap(), solved);
        assert!(drawing.undo());
        assert_eq!(drawing.solution().unwrap_err().code, "sketch.conflict");
        assert!(drawing.redo());
        assert_eq!(drawing.finished(), before);
    }
}

#[test]
fn exit_review_shallow_adjacent_crossing_is_not_a_join() {
    let mut doc = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(s) = &mut doc.history[1].op else {
        unreachable!()
    };
    s.points = [
        ("a", 0., 0.),
        ("b0", 10., 0.),
        ("b1", 10., -8e-8),
        ("c", 1., 1e-5),
    ]
    .map(|(id, u, v)| Point {
        id: id.into(),
        u,
        v,
    })
    .into();
    s.constraints = ["b0", "b1"]
        .map(|id| Constraint {
            id: format!("pin_{id}"),
            rule: Rule::Fixed { point: id.into() },
        })
        .into();
    s.constraints.push(Constraint {
        id: "join".into(),
        rule: Rule::Coincident {
            start: "b0".into(),
            end: "b1".into(),
        },
    });
    s.lines = [("ab", "a", "b0"), ("bc", "b1", "c"), ("ca", "c", "a")]
        .map(|(id, start, end)| Line {
            id: id.into(),
            start: start.into(),
            end: end.into(),
            construction: false,
        })
        .into();
    s.profiles[0].edges = s.lines.iter().map(|l| l.id.clone()).collect();
    for _ in 0..2 {
        for _ in 0..3 {
            let solved = s.solve(&Values::new()).unwrap();
            assert_eq!(solved.residual_mm, 8e-8);
            assert_eq!(
                solved.sketch.contour().unwrap_err().code,
                "contour.intersection"
            );
            assert_eq!(
                solved.sketch.profile_contour("rim").unwrap_err().code,
                "contour.intersection"
            );
            let mut raw = s.clone();
            raw.profiles.clear();
            assert!(Drawing::new(raw, |_| false).finished().profiles.is_empty());
            s.lines.rotate_left(1);
        }
        for l in &mut s.lines {
            std::mem::swap(&mut l.start, &mut l.end);
        }
    }
    s.points[2].v = 0.;
    assert_eq!(s.profile_contour("rim").unwrap().len(), 3);
}

#[test]
fn exit_review_coincidence_chain_cannot_hide_crossing() {
    let mut doc = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(s) = &mut doc.history[1].op else {
        unreachable!()
    };
    s.points = [("a", 0., 0.), ("b", 6., 0.), ("c", 6., 6.), ("e", 0., 6.)]
        .map(|(id, u, v)| Point {
            id: id.into(),
            u,
            v,
        })
        .into();
    s.constraints.clear();
    for i in 0..12 {
        let id = format!("d{i}");
        s.points.push(Point {
            id: id.clone(),
            u: 3.,
            v: 1.05e-6 - f64::from(i) * 9.9e-8,
        });
        s.constraints.push(Constraint {
            id: format!("pin{i}"),
            rule: Rule::Fixed { point: id },
        });
    }
    for i in 0..11 {
        s.constraints.push(Constraint {
            id: format!("join{i}"),
            rule: Rule::Coincident {
                start: format!("d{i}"),
                end: format!("d{}", i + 1),
            },
        });
    }
    s.lines = [
        ("ab", "a", "b"),
        ("bc", "b", "c"),
        ("cd", "c", "d0"),
        ("de", "d11", "e"),
        ("ea", "e", "a"),
    ]
    .map(|(id, start, end)| Line {
        id: id.into(),
        start: start.into(),
        end: end.into(),
        construction: false,
    })
    .into();
    s.profiles[0].edges = s.lines.iter().map(|l| l.id.clone()).collect();
    for (step, code) in [
        (9.9e-8, "contour.unresolved"),
        (8e-9, "contour.intersection"),
    ] {
        for (i, p) in s.points[4..].iter_mut().enumerate() {
            p.v = 1.05e-6 - i as f64 * step;
        }
        for _ in 0..2 {
            for _ in 0..5 {
                let solution = s.solve(&Values::new()).unwrap();
                assert!(solution.residual_mm <= 1e-7);
                assert_eq!(solution.sketch.contour().unwrap_err().code, code);
                assert_eq!(
                    solution.sketch.profile_contour("rim").unwrap_err().code,
                    code
                );
                let mut raw = s.clone();
                raw.profiles.clear();
                assert!(Drawing::new(raw, |_| false).finished().profiles.is_empty());
                s.lines.rotate_left(1);
            }
            s.lines.reverse();
            s.points[0..4].reverse();
            s.constraints[12..].reverse();
        }
    }
    for p in &mut s.points[4..] {
        p.v = 3.;
    }
    assert_eq!(s.contour().unwrap().len(), 5);
    assert_eq!(s.profile_contour("rim").unwrap().len(), 5);
}

#[test]
fn incompatible_anchor_order_cannot_rewrite_fixed_points() {
    let mut doc = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(template) = &mut doc.history[1].op else {
        unreachable!()
    };
    for sign in [1., -1.] {
        for axis in [Direction::U, Direction::V] {
            let mut s = template.clone();
            for (p, u) in s.points.iter_mut().zip([0., 0., -10., -2e-8]) {
                p.u = sign * u;
                if axis == Direction::V {
                    std::mem::swap(&mut p.u, &mut p.v);
                }
            }
            let drive = |a: &str, b: &str, value: &str| Rule::Distance {
                start: a.into(),
                end: b.into(),
                axis,
                value: value.into(),
            };
            s.constraints = ["a", "c", "d"]
                .map(|id| Constraint {
                    id: format!("pin_{id}"),
                    rule: Rule::Fixed { point: id.into() },
                })
                .into();
            s.constraints.push(Constraint {
                id: "cb_drive".into(),
                rule: drive("c", "b", "width"),
            });
            s.constraints.push(Constraint {
                id: "zero_drive".into(),
                rule: drive("a", "b", "zero"),
            });
            let values = Values::from([
                ("width".into(), (Unit::Mm, sign * 9.99999996)),
                ("zero".into(), (Unit::Mm, 0.)),
                ("forward".into(), (Unit::Mm, sign * 2e-8)),
                ("back".into(), (Unit::Mm, sign * -2e-8)),
            ]);
            for (a, b, value) in [("b", "d", "forward"), ("d", "b", "back")] {
                let mut drawing = Drawing::new(s.clone(), |_| false).with_values(values.clone());
                let before = drawing.solution().unwrap();
                assert!((before.residual_mm - 4e-8).abs() < 1e-14);
                let result = drawing.constrain(drive(a, b, value));
                assert_eq!(drawing.sketch().points, s.points);
                assert!(result.is_err_and(|e| e.contains("sketch.branch")));
                assert_eq!(drawing.history_lengths(), (0, 0));
                assert_eq!(drawing.solution().unwrap(), before);
                assert_eq!(drawing.finished(), s);
            }
        }
    }
}

#[test]
fn new_drive_respects_visible_order_across_residual() {
    let mut doc = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(s) = &mut doc.history[1].op else {
        unreachable!()
    };
    for (p, u) in s.points.iter_mut().zip([-4e-8, -4e-8, -10., -2e-8]) {
        p.u = u;
    }
    let distance = |a: &str, b: &str, value: &str| Rule::Distance {
        start: a.into(),
        end: b.into(),
        axis: Direction::U,
        value: value.into(),
    };
    s.constraints = vec![
        Constraint {
            id: "pin".into(),
            rule: Rule::Fixed { point: "c".into() },
        },
        Constraint {
            id: "ca".into(),
            rule: distance("c", "a", "size"),
        },
        Constraint {
            id: "cb".into(),
            rule: distance("c", "b", "width"),
        },
        Constraint {
            id: "zero_drive".into(),
            rule: distance("a", "b", "zero"),
        },
    ];
    let values = Values::from([
        ("size".into(), (Unit::Mm, 10.)),
        ("width".into(), (Unit::Mm, 9.99999996)),
        ("zero".into(), (Unit::Mm, 0.)),
        ("plus".into(), (Unit::Mm, 1.)),
        ("minus".into(), (Unit::Mm, -1.)),
    ]);
    for (a, b, good, bad) in [("b", "d", "plus", "minus"), ("d", "b", "minus", "plus")] {
        let mut drawing = Drawing::new(s.clone(), |_| false).with_values(values.clone());
        let before = drawing.solution().unwrap();
        assert!(before.sketch.points[1].u < before.sketch.points[3].u);
        let rejected = drawing.constrain(distance(a, b, bad));
        assert!(rejected.is_err_and(|e| e.contains("sketch.branch")));
        assert_eq!(drawing.sketch(), s);
        assert_eq!(drawing.history_lengths(), (0, 0));
        drawing.constrain(distance(a, b, good)).unwrap();
        let solved = drawing.finished().solve(&values).unwrap();
        assert_eq!(solved.sketch.points[3].u, solved.sketch.points[1].u + 1.);
        assert!(drawing.undo());
        assert_eq!(drawing.sketch(), s);
    }
}

#[test]
fn incident_signed_drive_survives_zero_residual_and_endpoint_snap() {
    let mut doc = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(template) = &mut doc.history[1].op else {
        unreachable!()
    };
    for sign in [1., -1.] {
        for axis in [Direction::U, Direction::V] {
            let mut s = template.clone();
            let distance = |id: &str, a: &str, b: &str| Constraint {
                id: id.into(),
                rule: Rule::Distance {
                    start: a.into(),
                    end: b.into(),
                    axis,
                    value: id.into(),
                },
            };
            for (p, u) in s.points.iter_mut().zip([0., 0., -10., -2e-8]) {
                p.u = sign * u;
                if axis == Direction::V {
                    std::mem::swap(&mut p.u, &mut p.v);
                }
            }
            s.constraints = vec![
                Constraint {
                    id: "pin".into(),
                    rule: Rule::Fixed { point: "c".into() },
                },
                distance("ca", "c", "a"),
                distance("cb", "c", "b"),
                distance("zero", "a", "b"),
                distance("ad", "a", "d"),
            ];
            let values = Values::from([
                ("ca".into(), (Unit::Mm, sign * 10.)),
                ("cb".into(), (Unit::Mm, sign * 9.99999996)),
                ("zero".into(), (Unit::Mm, 0.)),
                ("ad".into(), (Unit::Mm, sign * -2e-8)),
            ]);
            let mut drawing = Drawing::new(s.clone(), |_| false).with_values(values.clone());
            let mut to = [sign * -2e-8, 48.];
            if axis == Direction::V {
                to.swap(0, 1);
            }
            drawing.move_point("d", to).unwrap();
            let solved = drawing.solution().unwrap();
            let points = &solved.sketch.points;
            assert_eq!([points[3].u, points[3].v], to);
            assert_eq!(points[2], s.points[2]);
            assert!((solved.residual_mm - 4e-8).abs() < 1e-14);
            for p in &points[0..2] {
                let id = drawing.circle([p.u, p.v], 1., true).unwrap();
                let circle = drawing
                    .sketch()
                    .circles
                    .iter()
                    .find(|c| c.id == id)
                    .unwrap();
                assert_eq!(circle.center, p.id);
                assert_eq!(drawing.solution().unwrap().sketch.points, *points);
            }
            assert_eq!(
                drawing.finished().solve(&values).unwrap().sketch.points,
                *points
            );
            s.constraints.remove(0);
            let free = s.solve(&values).unwrap();
            let mut target = [12., 0.];
            if axis == Direction::V {
                target.swap(0, 1);
            }
            let translated = free.moved("a", target).unwrap().solve(&values).unwrap();
            let a = &translated.sketch.points[0];
            assert!((a.u - target[0]).abs() < 1e-7 && (a.v - target[1]).abs() < 1e-7);
        }
    }
}

#[test]
fn zero_offset_residual_is_not_a_signed_seed() {
    let mut doc = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(s) = &mut doc.history[1].op else {
        unreachable!()
    };
    s.points[1].u = 0.;
    s.points[2].u = -10.;
    let distance = |id: &str, a: &str, b: &str, value: &str| Constraint {
        id: id.into(),
        rule: Rule::Distance {
            start: a.into(),
            end: b.into(),
            axis: Direction::U,
            value: value.into(),
        },
    };
    s.constraints = vec![
        Constraint {
            id: "pin".into(),
            rule: Rule::Fixed { point: "c".into() },
        },
        distance("ca", "c", "a", "size"),
        distance("cb", "c", "b", "width"),
        distance("ab_drive", "a", "b", "zero"),
    ];
    let values = Values::from([
        ("size".into(), (Unit::Mm, 10.)),
        ("width".into(), (Unit::Mm, 9.99999996)),
        ("zero".into(), (Unit::Mm, 0.)),
    ]);
    let solution = s.solve(&values).unwrap();
    assert!((solution.residual_mm - 4e-8).abs() < 1e-14);
    let mut drawing = Drawing::new(s.clone(), |_| false).with_values(values.clone());
    drawing.move_point("d", [2., 48.]).unwrap();
    assert_eq!(drawing.solution().unwrap().sketch.points[3].v, 48.);
    assert_eq!(drawing.sketch().points[0].u, drawing.sketch().points[1].u);
    drawing.circle([2., 3.], 1., true).unwrap();
    drawing.radius("sc1", 2.).unwrap();
    drawing.solution().unwrap();
    assert!(drawing.undo());
    assert!(drawing.undo());
    assert!(drawing.undo());
    assert_eq!(drawing.sketch(), s);
    s.constraints.remove(0);
    for candidate in [s.clone(), {
        s.points.reverse();
        s.clone()
    }] {
        let floating = candidate.solve(&values).unwrap();
        let moved = floating.moved("a", [12., 0.]).unwrap();
        let result = moved.solve(&values).unwrap();
        for p in &result.sketch.points {
            if p.id == "a" || p.id == "b" {
                assert!((p.u - 12.).abs() < 1e-7);
            }
        }
    }
}

#[test]
fn sketch_planes_are_right_handed() {
    let x = [1., 0., 0.];
    let y = [0., 1., 0.];
    let z = [0., 0., 1.];
    assert_eq!(Plane::Xy.axes(), [x, y, z]);
    assert_eq!(Plane::Xz.axes(), [x, z, [0., -1., 0.]]);
    assert_eq!(Plane::Yz.axes(), [y, z, x]);
}

#[test]
fn invalid_transient_allocations_and_kind_changes_are_atomic() {
    let d = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(original) = &d.history[1].op else {
        panic!()
    };
    let mut session = Session::new(d.clone()).unwrap();
    let change = |s| Edit::Properties {
        id: "outline".into(),
        op: Operation::Sketch(s),
    };
    for id in ["x".repeat(33), "bad-id".into()] {
        let mut sketch = original.clone();
        sketch.points.push(Point {
            id: id.clone(),
            u: 1.,
            v: 2.,
        });
        let mut p = d.parameters[0].clone();
        p.id = id.clone();
        for edits in [
            vec![change(sketch), change(original.clone())],
            vec![Edit::Add { parameter: p }, remove(&id)],
        ] {
            assert_eq!(session.apply(cmd(0, edits)).err().unwrap().code, "doc.id");
            assert!(!session.reserved(&id));
        }
    }
    let mut swapped = original.clone();
    swapped.profiles.clear();
    swapped.points.push(Point {
        id: "rim".into(),
        u: 0.,
        v: 0.,
    });
    assert_eq!(
        session
            .apply(cmd(0, vec![change(swapped)]))
            .err()
            .unwrap()
            .code,
        "edit.id"
    );
    assert_eq!(session.document(), &d);
    assert_eq!((session.revision(), session.history_lengths()), (0, (0, 0)));
}

#[test]
fn session_allows_exactly_4096_ids_including_transient_objects() {
    let mut session = Session::new(Document::default()).unwrap();
    let allocate = |n| {
        let mut feature = Document::default().history.remove(0);
        feature.id = format!("tmp{n}");
        let delete = remove(&feature.id);
        [Edit::Insert { feature }, delete]
    };
    // The initial box and side parameter use the first two IDs.
    for (revision, start) in (2..4096).step_by(64).enumerate() {
        let edits = (start..(start + 64).min(4096)).flat_map(allocate).collect();
        session.apply(cmd(revision as u64, edits)).unwrap();
    }
    assert!(session.reserved("tmp4095"));
    assert_eq!(
        session
            .apply(cmd(64, allocate(4096).into()))
            .err()
            .unwrap()
            .code,
        "edit.id"
    );
    assert!(!session.reserved("tmp4096"));
    assert_eq!(
        (session.revision(), session.history_lengths()),
        (64, (64, 0))
    );
}

#[test]
fn sketch_ids_survive_deletion_and_branching_but_failed_allocations_roll_back() {
    let d = doc(include_str!("../../../examples/sketch/plate.json"));
    let Operation::Sketch(mut s) = d.history[1].op.clone() else {
        panic!()
    };
    let mut session = Session::new(d.clone()).unwrap();
    let change = |rev, sketch| {
        cmd(
            rev,
            vec![Edit::Properties {
                id: "outline".into(),
                op: Operation::Sketch(sketch),
            }],
        )
    };
    s.points.push(Point {
        id: "fresh".into(),
        u: f64::NAN,
        v: 0.,
    });
    assert_eq!(
        session.apply(change(0, s.clone())).err().unwrap().code,
        "sketch.point"
    );
    assert!(!session.reserved("fresh"));
    assert_eq!(session.history_lengths(), (0, 0));
    s.points.last_mut().unwrap().u = 1.;
    assert!(
        !session
            .apply(change(0, s.clone()))
            .unwrap()
            .geometry_changed
    );
    session
        .apply(Command {
            expected_revision: 1,
            action: Action::Undo,
        })
        .unwrap();
    assert_eq!(session.document(), &d);
    assert_eq!(session.apply(change(2, s)).err().unwrap().code, "edit.id");
    assert_eq!(session.history_lengths(), (0, 1));
    session
        .apply(Command {
            expected_revision: 2,
            action: Action::Redo,
        })
        .unwrap();
    session.apply(cmd(3, vec![remove("outline")])).unwrap();
    assert!(
        ["outline", "a", "ab", "drive", "rim", "fresh"]
            .into_iter()
            .all(|id| session.reserved(id))
    );
    let mut candidate = d.history[1].clone();
    candidate.id = "new_outline".into();
    assert_eq!(
        session
            .apply(cmd(4, vec![Edit::Insert { feature: candidate }]))
            .err()
            .unwrap()
            .code,
        "edit.id"
    );
    assert!(!session.reserved("new_outline"));
    assert_eq!(session.revision(), 4);
}

#[test]
fn open_rejects_another_model_with_valid_solid_parameters() {
    let mut source = Design::new(&Document::default());
    source.model = "another-model".into();
    let error = Document::open(&source).unwrap_err();
    assert_eq!(error.path, "/model");
    assert_eq!(error.code, "model.unknown");
}

#[test]
fn open_rejects_unsupported_model_version() {
    let mut source = Design::new(&Document::default());
    source.model_version += 1;
    let error = Document::open(&source).unwrap_err();
    assert_eq!(error.path, "/model_version");
    assert_eq!(error.code, "model.version");
}

#[test]
fn open_rejects_unsupported_design_format() {
    let mut source = Design::new(&Document::default());
    source.format_version += 1;
    let error = Document::open(&source).unwrap_err();
    assert_eq!(error.path, "/format_version");
    assert_eq!(error.code, "format.version");
}

#[test]
fn open_preserves_valid_solid_sources() {
    let block = Document::default();
    assert_eq!(Document::open(&Design::new(&block)).unwrap(), block);

    let expected = plate();
    let mut source = Design::new(&expected);
    source.parameters["parameters"][0]["expr"]["literal"]["value"] = json!(100);
    assert_eq!(Document::open(&source).unwrap(), expected);
}

#[test]
fn mouth_is_at_entry_and_tracks_angle_and_stock() {
    let mut doc = Document::default();
    for (name, text) in [
        ("t", "6mm"),
        ("d", "4mm"),
        ("m", "8mm"),
        ("e", "1mm"),
        ("c", "0mm"),
        ("a", "90deg"),
        ("b", "4mm"),
    ] {
        doc.parameters.push(Parameter {
            id: name.into(),
            symbol: name.into(),
            label: name.into(),
            expr: doc.parse_expression(text).unwrap(),
        });
    }
    let mut hole = Hole {
        thickness: "t".into(),
        diameter: "d".into(),
        clearance: "c".into(),
        overrun: "e".into(),
        bottom: false,
        radial: true,
        end: HoleEnd::Through,
        head: HoleHead::Countersink {
            mouth: "m".into(),
            angle: "a".into(),
        },
    };
    doc.history[0].op = Operation::SurfaceHole(hole.clone());
    let section = |d: &Document, h: &Hole| h.section(&d.compile().unwrap().values).unwrap();
    let entry = |d: &Document| {
        let keys = d.keyed_frames().unwrap();
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[1].0, "part:v2:datum.xy");
        keys[0].0.clone()
    };
    let top = entry(&doc);
    assert_eq!(
        top,
        "part:v2:block.base:e90bd6356982cb614f5f4d5828110442993256bfc4fbd79a7f461c64b76900f7"
    );
    assert_eq!(doc.frame("block.base").unwrap().origin_mm, [0., 0., 6.]);
    let mut values = doc.compile().unwrap().values;
    values.get_mut("c").unwrap().1 = 0.25;
    assert_eq!(hole.section(&values).unwrap().shaft, 4.5);
    hole.radial = false;
    assert_eq!(hole.section(&values).unwrap().shaft, 4.25);
    for angle in [0., 180., 1., 179.99, f64::NAN] {
        values.get_mut("a").unwrap().1 = angle;
        assert!(hole.section(&values).is_err());
    }
    values.insert("a".into(), (Unit::Mm, 90.));
    assert!(hole.section(&values).is_err());
    let mut wire = Design::new(&doc);
    wire.parameters["history"][0]["op"]["surface_hole"]["face"] = json!("inferred");
    assert!(Document::open(&wire).is_err());
    hole.radial = true;
    for e in [1., 2., 3.] {
        set(&mut doc, "e", e);
        let s = section(&doc, &hole);
        assert!((s.recess - 2.).abs() < 1e-10);
        assert!((s.tool_diameter - 2. * e - 8.).abs() < 1e-10);
    }
    doc.parameters
        .iter_mut()
        .find(|p| p.id == "a")
        .unwrap()
        .expr = Expr::Literal {
        unit: Unit::Deg,
        value: 60.,
    };
    assert!((section(&doc, &hole).recess - 12f64.sqrt()).abs() < 1e-10);
    assert_eq!(entry(&doc), top);
    hole.bottom = true;
    hole.end = HoleEnd::Blind { depth: "b".into() };
    doc.history[0].op = Operation::SurfaceHole(hole.clone());
    assert_eq!(doc.frame("block.base").unwrap().axes()[2][2], -1.);
    assert_eq!(
        entry(&doc),
        "part:v2:block.base:473828efcd0ce825e99dec1af6cf30ccbe965c3b0ec0d4a5bebec2d83a121361"
    );
    assert_eq!(section(&doc, &hole).start, 2.);
    set(&mut doc, "t", 4.);
    assert_eq!(doc.compile().unwrap_err().code, "shape.hole");
    set(&mut doc, "t", 8.);
    set(&mut doc, "m", 4.);
    assert_eq!(doc.compile().unwrap_err().code, "shape.hole");
}

#[test]
fn analytic_profiles_and_reflections() {
    use Operation::*;
    let mut doc = Document::default();
    for (name, value) in [
        ("d", 4.),
        ("head", 8.),
        ("h", 8.),
        ("r", 3.),
        ("w", 5.),
        ("l", 12.),
        ("plane", 1.),
        ("nine", 9.),
        ("zero", 0.),
    ] {
        doc.parameters.push(Parameter {
            id: name.into(),
            symbol: name.into(),
            label: name.into(),
            expr: Expr::Literal {
                unit: Unit::Mm,
                value,
            },
        });
    }
    let step = Stepped {
        diameter: "d".into(),
        head: "head".into(),
        height: "h".into(),
        recess: "r".into(),
    };
    let taper = Tapered {
        diameter: "d".into(),
        head: "head".into(),
        height: "h".into(),
        recess: "r".into(),
    };
    let slot = Obround {
        width: "w".into(),
        length: "l".into(),
        height: "h".into(),
    };
    let pi = std::f64::consts::PI;
    for (op, volume) in [
        (step, 68. * pi),
        (taper, 48. * pi),
        (slot, 8. * (35. + 6.25 * pi)),
    ] {
        doc.history[0].op = op;
        doc.compile().unwrap();
        let mut bad = doc.clone();
        if matches!(bad.history[0].op, Obround { .. }) {
            set(&mut bad, "l", 5.01);
            assert_eq!(bad.compile().unwrap_err().code, "shape.obround");
        } else {
            set(&mut bad, "r", 8.);
            assert_eq!(bad.compile().unwrap_err().code, "shape.profile");
            set(&mut bad, "r", 2.);
            set(&mut bad, "head", 3.);
            assert_eq!(bad.compile().unwrap_err().code, "shape.profile");
        }
        let mut mirrored = doc.clone();
        for (id, op) in [
            (
                "move",
                Translate {
                    input: link("block"),
                    x: "nine".into(),
                    y: "zero".into(),
                    z: "zero".into(),
                },
            ),
            (
                "copy",
                Mirror {
                    input: link("move"),
                    axis: Axis::X,
                    offset: "plane".into(),
                },
            ),
        ] {
            mirrored.history.push(Feature {
                id: id.into(),
                label: id.into(),
                suppressed: false,
                op,
            });
        }
        mirrored.root = link("copy");
        let pose = mirrored.frame("copy.base").unwrap();
        assert_eq!(pose.origin_mm, [-7., 0., 0.]);
        assert_eq!(pose.axes()[0], [1., 0., 0.]);
        #[cfg(feature = "kernel")]
        for part in [&doc, &mirrored] {
            let actual = Evaluation::default().evaluate(part, true).1.unwrap();
            assert!((actual - volume).abs() < 1e-7, "{actual} vs {volume}");
        }
        #[cfg(not(feature = "kernel"))]
        assert!(volume > 0.);
    }
}

#[test]
fn analytic_frames_vanish_on_bypass() {
    let mut d = plate();
    let key = "holes.tool/array/1/1";
    assert_eq!(
        json!(d.frame(key).unwrap())["origin_mm"],
        json!([42., 22., -1.])
    );
    set(&mut d, "width", 120.);
    assert_eq!(
        json!(d.frame(key).unwrap())["origin_mm"],
        json!([52., 22., -1.])
    );
    d.history[4].suppressed = true;
    assert_eq!(d.frame(key).unwrap_err().code, "ref.missing");
    assert!(
        !d.keyed_frames()
            .unwrap()
            .iter()
            .any(|(k, _)| k.contains(key))
    );
}

#[test]
fn nested_members_and_rotated_tools_retain_their_construction_keys() {
    let mut part = plate();
    for edit in [
        include_bytes!("../../../examples/solid/row.apply.json").as_slice(),
        include_bytes!("../../../examples/solid/nested.apply.json"),
    ] {
        let mut session = Session::new(part).unwrap();
        session
            .apply(Command::parse(edit, true).unwrap().remove(0))
            .unwrap();
        part = session.document().clone();
    }
    let nested = "part:v2:holes.tool/rows/1/0/0/1:0cbcd716435cae2f1cdfc6fc0955709ed0a1e0e2f347bf5fb5f76d94cfbb0b89";
    let pose = |d: &Document, key: &str| {
        d.keyed_frames()
            .unwrap()
            .into_iter()
            .find(|(k, _)| k == key)
            .unwrap()
            .1
    };
    assert_eq!(pose(&part, nested).translation(), [42., 22., -1.]);
    let bracket = doc(include_str!("../../../examples/solid/bracket.json"));
    let horizontal = "part:v2:mount.tool/horizontal:b750a1f9d2c7d41b49fe51bcf12ea3180bfc7bd45a6515b069c40085cf9a1a4e";
    let tool = pose(&bracket, horizontal);
    assert_eq!(tool.translation(), [-1., 20., 28.]);
    assert!((tool.vector([0., 0., 1.])[0] - 1.).abs() < 1e-12);
}

#[test]
fn positional_objects_and_tagged_nulls_are_not_source() {
    for (pointer, value) in [
        ("/history/4/op/difference/target", json!(["blank", "solid"])),
        ("/root/role", json!({"solid":null})),
        ("/parameters/0/expr/literal/unit", json!({"mm":null})),
    ] {
        let mut d = Design::new(&plate());
        *d.parameters.pointer_mut(pointer).unwrap() = value;
        let error = Document::open(&d).unwrap_err();
        assert_eq!(error.path, pointer);
        assert_eq!(error.code, "doc.encoding");
    }
    assert!(Command::parse(br#"[{"expected_revision":0,"action":"undo"}]"#, false).is_ok());
    assert!(Command::parse(br#"[[0,"undo"]]"#, false).is_err());
    assert!(Command::parse(br#"{"expected_revision":0,"action":{"undo":null}}"#, true).is_err());
    for raw in [
        r#"[1,"solid-part",2,{}]"#,
        r#"{"documents":[{"design":[]}]}"#,
    ] {
        assert_eq!(
            preflight(raw.as_bytes(), 256).unwrap_err().code,
            "doc.object"
        );
    }
}

#[test]
fn strict_source_and_raw_members() {
    let mut d = Design::new(&plate());
    d.parameters["history"][1]["op"]["cylinder"]["unexpected"] = json!(2);
    assert_eq!(Document::open(&d).unwrap_err().code, "value.type");
    let raw = br#"{"x":[{"a/b~":42,"a/b\u007e":0}]}"#;
    let dup = preflight(raw, raw.len()).unwrap_err();
    assert_eq!(dup.path, "/x/0/a~1b~0");
    assert_eq!(dup.code, "doc.duplicate");
    assert_eq!(
        preflight(raw, raw.len() - 1).unwrap_err().code,
        "budget.bytes"
    );
    let mut d = plate();
    d.parameters[0].id = "holes".into();
    assert_eq!(d.compile().unwrap_err().code, "doc.id");
    let mut d = plate();
    d.parameters[0].symbol = "depth".into();
    assert_eq!(d.compile().unwrap_err().code, "param.symbol");
    assert!(d.parse_expression("depth").is_err());
    let mut d = plate();
    d.root = link("array");
    assert_eq!(d.compile().unwrap_err().code, "root.invalid");
    d.root = link("absent");
    assert_eq!(d.compile().unwrap_err().code, "root.invalid");
}

#[test]
fn symbols_units_and_depth() {
    let mut d = plate();
    let plan = d.compile().unwrap();
    for (text, expected) in [
        ("width/2 - inset", 42.),
        ("-(width - 1e1mm) / 2", -45.),
        ("width/depth*60mm", 100.),
    ] {
        let expr = d.parse_expression(text).unwrap();
        d.parameters[0].label = "Changed".into();
        let again = d
            .parse_expression(&d.display_expression(&expr).unwrap())
            .unwrap();
        for e in [&expr, &again] {
            assert_eq!(
                e.eval(&plan.values, "", "test").unwrap(),
                (Unit::Mm, expected)
            )
        }
    }
    for (expr, code) in [
        ("1mm+1", "param.units"),
        ("1deg-1mm", "param.units"),
        ("2mm*width", "param.units"),
        ("1/1mm", "param.units"),
        ("2mm/-0", "param.zero"),
        ("10000/1e-320", "param.range"),
        ("10000*2/2", "param.range"),
    ] {
        assert_eq!(
            d.parse_expression(expr)
                .unwrap()
                .eval(&plan.values, "", "test")
                .unwrap_err()
                .code,
            code
        )
    }
    for e in [
        "1;quit", "1e999", "1inch", "unknown", "2(3)", "4mm mm", "1 +", "abs(-1)",
    ] {
        assert!(d.parse_expression(e).is_err())
    }
    assert!(d.parse_expression(&"(".repeat(4096)).is_err());
    for n in 15..=17 {
        assert_eq!(d.parse_expression(&vec!["1"; n].join("+")).is_ok(), n <= 16);
    }
    for f in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        set(&mut d, "width", f);
        assert!(d.compile().is_err())
    }
}

#[test]
fn graph_checks_every_definition() {
    let mut d = plate();
    let signature = d.compile().unwrap().signature;
    d.history.reverse();
    d.parameters.reverse();
    assert_eq!(d.compile().unwrap().signature, signature);
    d.history[0].suppressed = true;
    assert_eq!(d.compile().unwrap().active, ["blank", "holes"]);
    d.root = link("blank");
    set(&mut d, "diameter", 0.);
    assert_eq!(d.compile().unwrap_err().code, "shape.span");
    set(&mut d, "diameter", 5.);
    d.history[2].suppressed = true;
    assert_eq!(d.compile().unwrap_err().code, "feature.suppressed");
    d.history[2].suppressed = false;
    if let Operation::Translate { input, .. } = &mut d.history[2].op {
        *input = link("holes")
    }
    assert_eq!(d.compile().unwrap_err().code, "graph.cycle");
    let mut d = plate();
    d.parameters[0].expr = Expr::Ref { id: "x".into() };
    assert_eq!(d.compile().unwrap_err().code, "graph.cycle");
    d.parameters[0].expr = Expr::Ref {
        id: "absent".into(),
    };
    assert_eq!(d.compile().unwrap_err().code, "param.missing");
    let mut d = plate();
    if let Operation::Difference { cutters, .. } = &mut d.history[4].op {
        cutters[0].role = Role::Solid;
    }
    assert_eq!(d.compile().unwrap_err().code, "port.type");
}

#[test]
fn caps_are_inclusive_and_expansion_is_transitive() {
    for (key, n, lower) in [
        ("radius", 0.05_f64, true),
        ("diameter", 0.1, true),
        ("width", 1000., false),
    ] {
        for value in [n.next_down(), n, n.next_up()] {
            let mut d = plate();
            set(&mut d, key, value);
            assert_eq!(
                d.compile().is_ok(),
                if lower { value >= n } else { value <= n },
                "{key}={value}"
            );
        }
    }
    let mut d = plate();
    for i in 1..=3 {
        let mut f = d.history[3].clone();
        f.id = format!("p{i}");
        if let Operation::RectangularPattern { input, .. } = &mut f.op {
            *input = Link {
                id: if i == 1 {
                    "array".into()
                } else {
                    format!("p{}", i - 1)
                },
                role: Role::Pattern,
            };
        }
        d.history.push(f);
        if i == 1 {
            assert_eq!(d.compile().unwrap().placements, 20)
        } else {
            assert!(d.compile().is_err())
        }
    }
    let mut d = Document::default();
    for n in 2..=65 {
        let mut p = d.parameters[0].clone();
        p.id = format!("a{n}");
        p.symbol = p.id.clone();
        d.parameters.push(p);
        assert_eq!(d.compile().is_ok(), n <= 64);
    }
    d.parameters.truncate(1);
    for n in 2..=33 {
        let mut f = d.history[0].clone();
        f.id = format!("f{n}");
        d.history.push(f);
        assert_eq!(d.compile().is_ok(), n <= 32);
    }
}

#[test]
fn atomic_history_and_shared_input() {
    let base = doc(include_str!("../../../examples/solid/bracket.json"));
    let mut s = Session::new(base.clone()).unwrap();
    let rename = Edit::Rename {
        id: "diameter".into(),
        label: "Diameter".into(),
    };
    let update = Edit::Formula {
        id: "diameter".into(),
        text: "6mm".into(),
    };
    assert!(s.apply(cmd(1, vec![update.clone()])).is_err());
    let c = s
        .apply(cmd(0, vec![update.clone(), rename.clone()]))
        .unwrap();
    for id in ["drill", "turned", "vertical", "horizontal", "mount"] {
        assert!(c.affected.contains(id))
    }
    assert!(!c.affected.contains("foot"));
    s.apply(Command {
        expected_revision: 1,
        action: Action::Undo,
    })
    .unwrap();
    assert!(
        s.apply(cmd(2, vec![rename.clone(), remove("drill")]))
            .is_err()
    );
    assert_eq!(s.document(), &base);
    assert_eq!(s.revision(), 2);
    let mut parameter = base.parameters[0].clone();
    parameter.id = "pending".into();
    parameter.symbol = "pending".into();
    assert!(
        s.apply(cmd(2, vec![Edit::Add { parameter }, remove("drill")]))
            .is_err()
    );
    assert!(!s.reserved("pending"));
    assert_eq!(s.history_lengths(), (0, 1));
    assert_eq!(s.document(), &base);
    assert_eq!(s.revision(), 2);
    s.apply(Command {
        expected_revision: 2,
        action: Action::Redo,
    })
    .unwrap();
    s.apply(Command {
        expected_revision: 3,
        action: Action::Undo,
    })
    .unwrap();
    let c = s.apply(cmd(4, vec![rename])).unwrap();
    assert!(!c.geometry_changed);
    assert!(
        s.apply(Command {
            expected_revision: 5,
            action: Action::Redo
        })
        .is_err()
    );
    let edit = Edit::Rewire {
        id: "mount".into(),
        port: Port::Cutter { index: 0 },
        source: link("horizontal"),
    };
    assert!(s.apply(cmd(5, vec![edit, remove("vertical")])).is_ok());
    assert!(
        s.apply(cmd(
            6,
            vec![Edit::Insert {
                feature: base.history[6].clone()
            }]
        ))
        .is_err()
    );
}

#[cfg(feature = "kernel")]
#[test]
fn live_replay_matches_fresh_and_blocks_empty_results() {
    let mut live = Evaluation::default();
    let mut s = Session::new(plate()).unwrap();
    live.evaluate(s.document(), false).1.unwrap();
    let cmds: Vec<Command> =
        serde_json::from_str(include_str!("../../../examples/solid/plate.edits.json")).unwrap();
    for c in cmds {
        let change = s.apply(c).unwrap();
        let (trace, result) = live.evaluate(s.document(), false);
        assert_eq!(trace.kernel_calls > 0, change.geometry_changed);
        let fresh = Evaluation::default()
            .evaluate(s.document(), true)
            .1
            .unwrap();
        assert_eq!(fresh, result.unwrap());
    }
    let mut d = doc(include_str!("../../../examples/solid/common.json"));
    set(&mut d, "shift", 20.);
    assert_eq!(live.evaluate(&d, false).1.unwrap_err().code, "build.empty");
    assert!(live.evaluate(s.document(), false).0.kernel_calls > 0);
    let mut d = doc(include_str!("../../../examples/solid/key.json"));
    let v = live.evaluate(&d, false).1.unwrap();
    set(&mut d, "x", -11.);
    let (work, moved) = live.evaluate(&d, false);
    assert!(work.kernel_calls > 0 && (moved.unwrap() - v).abs() < 0.001);
}
