use super::*;
use SweepDirection::{Negative, Positive};
use std::f64::consts::PI;

fn bushing() -> Document {
    let design =
        serde_json::from_str(include_str!("../../../examples/sketch/bushing.json")).unwrap();
    Document::open(&design).unwrap()
}

fn section(doc: &mut Document) -> &mut Sketch {
    let Operation::Sketch(s) = &mut doc.history[0].op else {
        panic!()
    };
    s
}

fn link(id: &str, role: Role) -> Link {
    Link {
        id: id.into(),
        role,
    }
}

fn turn(axis: &str, direction: SweepDirection) -> Operation {
    Operation::Revolve {
        sketch: link("section", Role::Sketch),
        profile: "wall".into(),
        axis: axis.into(),
        angle: "sweep".into(),
        direction,
    }
}

fn set(doc: &mut Document, id: &str, unit: Unit, value: f64) {
    let p = doc.parameters.iter_mut().find(|p| p.id == id).unwrap();
    p.expr = Expr::Literal { unit, value };
}

fn batch(expected_revision: u64, edits: Vec<Edit>) -> Command {
    Command {
        expected_revision,
        action: Action::Batch { edits },
    }
}

fn check_plan(plan: &Explanation, upper: f64, angle: f64) {
    let p = &plan.revolves["bushing"];
    assert_eq!([p.bore, p.upper, p.flange], [4., upper, 10.]);
    assert_eq!([p.bottom, p.shoulder, p.top], [0., 5., 20.]);
    assert_eq!(p.angle, angle);
    // Two outer cylinders less a single through bore.
    let full = PI * (100. * 5. + upper * upper * 15. - 16. * 20.);
    assert!((p.volume_mm3 - full * angle.abs() / 360.).abs() < 1e-8);
}

#[test]
fn radius_edit_changes_the_active_solid_and_preserves_the_authored_section() {
    let doc = bushing();
    let op = &doc.history[1].op;
    assert_eq!(op, &turn("spindle", Positive));
    assert_eq!(op.role(), Role::Solid);
    assert_eq!(op.links(), [&link("section", Role::Sketch)]);
    assert_eq!(op.properties(), [("sweep", Unit::Deg)]);
    assert!(doc.has_profiles());
    let original = doc.compile().unwrap();
    assert!(original.can_reuse_evaluation());
    assert_eq!(original.active, ["section", "bushing"]);
    assert_eq!(
        original.dependencies["section"],
        BTreeSet::from(["radius".into(), "height".into()])
    );
    assert_eq!(
        original.dependencies["bushing"],
        BTreeSet::from(["section".into(), "sweep".into()])
    );
    check_plan(&original, 7., 360.);
    assert_eq!(
        original.signature,
        "15761cd447496676b1b8b05146a2dc469a311b9a211db842224142f6f7773976"
    );

    let mut session = Session::new(doc.clone()).unwrap();
    let change = session
        .apply(batch(
            0,
            vec![Edit::Formula {
                id: "radius".into(),
                text: "8mm".into(),
            }],
        ))
        .unwrap();
    assert!(change.geometry_changed);
    assert_eq!(
        change.affected,
        BTreeSet::from(["radius".into(), "section".into(), "bushing".into()])
    );
    check_plan(&change.plan, 8., 360.);
    assert_eq!(
        change.plan.signature,
        "a1d567965c1bc821d9be913ecbbce5427d0f1207ef34761ac801cecb2829b820"
    );
    assert_eq!(change.plan.sketches, original.sketches);
    assert_eq!(session.document().history, doc.history);
    let solved = &change.plan.solutions["section"];
    assert_eq!(solved.freedom, 0);
    assert!((0.0..=1e-7).contains(&solved.residual_mm));
    for i in [5, 6] {
        assert_eq!(original.sketches["section"].points[i].u, 7.);
        assert_eq!(solved.sketch.points[i].u, 8.);
    }
    let reopened = Document::open(&Design::new(session.document())).unwrap();
    assert_eq!(&reopened, session.document());
    assert_eq!(reopened.compile().unwrap().signature, change.plan.signature);
    for (expected_revision, action, expected) in [
        (1, Action::Undo, &original),
        (2, Action::Redo, &change.plan),
    ] {
        let restored = session
            .apply(Command {
                expected_revision,
                action,
            })
            .unwrap();
        assert_eq!(restored.plan.signature, expected.signature);
        assert_eq!(restored.plan.solutions, expected.solutions);
        assert_eq!(session.document().history, doc.history);
    }
}

#[test]
fn sweep_is_an_unsigned_degree_parameter_with_a_separate_direction() {
    let mut doc = bushing();
    let mut signatures = BTreeSet::new();
    for (direction, sign) in [(Positive, 1.), (Negative, -1.)] {
        doc.history[1].op = turn("spindle", direction);
        for degrees in [90., 180., 270., 360.] {
            set(&mut doc, "sweep", Unit::Deg, degrees);
            let plan = doc.compile().unwrap();
            check_plan(&plan, 7., sign * degrees);
            assert!(signatures.insert(plan.signature));
        }
        for degrees in [-360., -90., 0., 45., 89.999999, 180.000001, 361., 720.] {
            set(&mut doc, "sweep", Unit::Deg, degrees);
            let err = doc.compile().unwrap_err();
            assert_eq!(err.code, "revolve.angle", "{direction:?} {degrees}");
            assert_eq!(err.path, "/history/1/op/revolve/angle");
        }
    }
    for unit in [Unit::Mm, Unit::Scalar] {
        set(&mut doc, "sweep", unit, 90.);
        assert_eq!(doc.compile().unwrap_err().code, "param.units");
    }
    doc.parameters.retain(|p| p.id != "sweep");
    assert_eq!(doc.compile().unwrap_err().code, "param.missing");
}

#[test]
fn contour_start_winding_and_individual_line_directions_do_not_choose_the_sweep() {
    let mut doc = bushing();
    set(&mut doc, "sweep", Unit::Deg, 270.);
    doc.history[1].op = turn("spindle", Negative);
    for reverse in [false, true] {
        if reverse {
            let s = section(&mut doc);
            s.profiles[0].edges.reverse();
            for line in &mut s.lines[1..] {
                std::mem::swap(&mut line.start, &mut line.end);
            }
        }
        for _ in 0..6 {
            let s = section(&mut doc);
            s.lines[1..].rotate_left(1);
            s.profiles[0].edges.rotate_right(1);
            check_plan(&doc.compile().unwrap(), 7., -270.);
        }
    }
    let line = &mut section(&mut doc).lines[2];
    std::mem::swap(&mut line.start, &mut line.end);
    check_plan(&doc.compile().unwrap(), 7., -270.);
    section(&mut doc).profiles[0].edges.swap(1, 2);
    let err = doc.compile().unwrap_err();
    assert_eq!(err.code, "revolve.profile");
    assert!(err.message.contains("contour.reference"));
}

#[test]
fn axis_must_be_the_named_local_construction_line_on_positive_z() {
    let mut doc = bushing();
    for plane in [Plane::Xy, Plane::Yz] {
        section(&mut doc).plane = plane;
        assert_eq!(doc.compile().unwrap_err().code, "revolve.plane");
    }
    section(&mut doc).plane = Plane::Xz;
    for axis in ["missing", "north", "wall", "bc"] {
        doc.history[1].op = turn(axis, Positive);
        let err = doc.compile().unwrap_err();
        assert_eq!(err.code, "revolve.axis");
        assert_eq!(err.path, "/history/1/op/revolve/axis");
        assert!(err.message.contains(&format!("section.{axis}")));
    }
    doc.history[1].op = turn("spindle", Positive);
    section(&mut doc).lines[0].construction = false;
    assert_eq!(doc.compile().unwrap_err().code, "revolve.axis");
    section(&mut doc).lines[0].construction = true;
    for (u, v, code) in [
        (0., 0., "revolve.collapsed"),
        (0., 0.099999, "revolve.collapsed"),
        (0., -20., "revolve.orientation"),
        (1e-8, 20., "revolve.orientation"),
        (20., 0., "revolve.orientation"),
    ] {
        let north = &mut section(&mut doc).points[1];
        north.u = u;
        north.v = v;
        assert_eq!(doc.compile().unwrap_err().code, code, "{u}, {v}");
    }
    let s = section(&mut doc);
    s.points[0].u = 1.;
    s.points[1].u = 1.;
    s.points[1].v = 20.;
    assert_eq!(doc.compile().unwrap_err().code, "revolve.orientation");
    let s = section(&mut doc);
    s.points[0].u = 0.;
    s.points[1].u = 0.;
    s.points[0].v = 5.9;
    s.points[1].v = 6.;
    check_plan(&doc.compile().unwrap(), 7., 360.);
}

#[test]
fn axis_checks_use_solved_endpoints_even_when_the_seeds_look_valid() {
    let mut doc = bushing();
    let s = section(&mut doc);
    s.constraints.retain(|c| c.id != "pin_north");
    s.constraints.push(Constraint {
        id: "axis_length".into(),
        rule: Rule::Distance {
            start: "origin".into(),
            end: "north".into(),
            axis: Direction::V,
            value: "length".into(),
        },
    });
    doc.parameters.push(Parameter {
        id: "length".into(),
        symbol: "length".into(),
        label: "Construction line length".into(),
        expr: Expr::Literal {
            unit: Unit::Mm,
            value: 0.1,
        },
    });
    let plan = doc.compile().unwrap();
    check_plan(&plan, 7., 360.);
    let solved = &plan.solutions["section"];
    assert_eq!(solved.sketch.points[1].v, 0.1);
    assert!(solved.revolve_axes().map(|l| l.id.as_str()).eq(["spindle"]));
    set(&mut doc, "length", Unit::Mm, 0.099999);
    assert_eq!(doc.compile().unwrap_err().code, "revolve.collapsed");
    assert_eq!(section(&mut doc).points[1].v, 20.);
    let mut values = plan.values;
    values.insert("length".into(), (Unit::Mm, 0.099999));
    let collapsed = section(&mut doc).solve(&values).unwrap();
    assert_eq!(collapsed.revolve_axes().count(), 0);
}

#[test]
fn nominal_minima_survive_subtraction_before_and_after_pinning() {
    for (axis, early) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut doc = bushing();
        let s = section(&mut doc);
        let (start, end, coordinate, index) = if axis {
            s.points[1].id = "tip".into();
            s.points[1].v = 5.;
            s.lines[0].end = "tip".into();
            s.constraints.remove(1);
            s.constraints.push(Constraint {
                id: "straight".into(),
                rule: Rule::Vertical {
                    line: "spindle".into(),
                },
            });
            ("origin", "tip", Direction::V, 0)
        } else {
            s.constraints[2].rule = Rule::Fixed { point: "b".into() };
            ("a", "c", Direction::U, 3)
        };
        s.constraints.insert(
            index + usize::from(!early),
            Constraint {
                id: "span".into(),
                rule: Rule::Distance {
                    start: start.into(),
                    end: end.into(),
                    axis: coordinate,
                    value: "length".into(),
                },
            },
        );
        doc.parameters.push(Parameter {
            id: "length".into(),
            symbol: "length".into(),
            label: "Length".into(),
            expr: Expr::Literal {
                unit: Unit::Mm,
                value: 0.,
            },
        });
        for value in [0.1, 0.100001, 0.099999] {
            set(
                &mut doc,
                "length",
                Unit::Mm,
                if axis { value } else { 10. - value },
            );
            if value < 0.1 {
                assert_eq!(
                    doc.compile().unwrap_err().code,
                    if axis {
                        "revolve.collapsed"
                    } else {
                        "revolve.span"
                    }
                );
            } else {
                let plan = doc.compile().unwrap();
                let solution = &plan.solutions["section"];
                assert_eq!(solution.freedom, 0);
                assert_eq!(solution.revolve_axes().count(), 1);
                let span = if axis {
                    solution.sketch.points[1].v
                } else {
                    plan.revolves["bushing"].bore
                };
                assert!((span - value).abs() < 1e-14);
            }
        }
    }
}

#[test]
fn deleting_the_selected_axis_requires_explicit_reselection_and_is_atomic() {
    let mut doc = bushing();
    let s = section(&mut doc);
    let mut spare = s.lines[0].clone();
    spare.id = "spare".into();
    s.lines.push(spare);
    let mut session = Session::new(doc.clone()).unwrap();
    let mut next = section(&mut doc).clone();
    next.lines.remove(0);
    let delete = Edit::Properties {
        id: "section".into(),
        op: Operation::Sketch(next),
    };
    let err = session.apply(batch(0, vec![delete.clone()])).err().unwrap();
    assert_eq!(err.code, "revolve.axis");
    assert!(err.message.contains("section.spindle"));
    assert_eq!(session.document(), &doc);
    assert_eq!(session.revision(), 0);
    assert_eq!(session.history_lengths(), (0, 0));
    let select = Edit::Properties {
        id: "bushing".into(),
        op: turn("spare", Positive),
    };
    let change = session.apply(batch(0, vec![delete, select])).unwrap();
    check_plan(&change.plan, 7., 360.);
    assert!(change.geometry_changed);
    assert!(session.reserved("spindle"));
    session
        .apply(Command {
            expected_revision: 1,
            action: Action::Undo,
        })
        .unwrap();
    assert_eq!(session.document(), &doc);
}

#[test]
fn only_the_sketch_port_can_rewire_and_both_names_must_follow_it() {
    let mut doc = bushing();
    let mut other = doc.history[0].clone();
    other.id = "other".into();
    let Operation::Sketch(s) = &mut other.op else {
        panic!()
    };
    s.constraints.clear();
    for p in &mut s.points {
        p.id.insert_str(0, "alt_");
    }
    for line in &mut s.lines {
        line.id.insert_str(0, "alt_");
        line.start.insert_str(0, "alt_");
        line.end.insert_str(0, "alt_");
    }
    s.profiles[0].id = "alt_wall".into();
    for edge in &mut s.profiles[0].edges {
        edge.insert_str(0, "alt_");
    }
    doc.history.push(other);
    let mut session = Session::new(doc.clone()).unwrap();
    let rewire = |port, source| Edit::Rewire {
        id: "bushing".into(),
        port,
        source,
    };
    let source = link("other", Role::Sketch);
    let move_to_other = rewire(Port::Sketch, source.clone());
    let select = |axis: &str, profile: &str| Edit::Properties {
        id: "bushing".into(),
        op: Operation::Revolve {
            sketch: source.clone(),
            axis: axis.into(),
            profile: profile.into(),
            angle: "sweep".into(),
            direction: Positive,
        },
    };
    let suppress = Edit::Suppress {
        id: "bushing".into(),
        suppressed: true,
    };
    for (edits, code) in [
        (vec![suppress], "feature.suppressed"),
        (vec![rewire(Port::Target, source.clone())], "edit.port"),
        (vec![rewire(Port::Sketch, doc.root.clone())], "port.type"),
        (vec![select("alt_spindle", "alt_wall")], "edit.properties"),
        (
            vec![move_to_other.clone(), select("spindle", "alt_wall")],
            "revolve.axis",
        ),
        (
            vec![move_to_other.clone(), select("alt_spindle", "wall")],
            "revolve.profile",
        ),
    ] {
        assert_eq!(session.apply(batch(0, edits)).err().unwrap().code, code);
        assert_eq!(session.document(), &doc);
    }
    let change = session
        .apply(batch(
            0,
            vec![move_to_other, select("alt_spindle", "alt_wall")],
        ))
        .unwrap();
    assert_eq!(change.plan.active, ["other", "bushing"]);
    assert!(change.geometry_changed);
    check_plan(&change.plan, 7., 360.);
}

// Keep the example's constraints: a and c are pinned, the other four
// boundary vertices must follow the two driven dimensions and these pins.
fn sized([bore, upper, flange]: [f64; 3], [bottom, shoulder, top]: [f64; 3]) -> Document {
    let mut doc = bushing();
    let s = section(&mut doc);
    s.points[2].u = bore;
    s.points[2].v = bottom;
    s.points[4].u = flange;
    s.points[4].v = shoulder;
    set(&mut doc, "radius", Unit::Mm, upper);
    set(&mut doc, "height", Unit::Mm, top - bottom);
    doc
}

#[test]
fn chained_axis_drives_account_for_intermediate_rounding() {
    let mut doc = bushing();
    let s = section(&mut doc);
    s.constraints.remove(1);
    s.points[1].v = 0.1;
    let mut prev = "c".to_owned();
    for i in 0..8 {
        let id = format!("k{i}");
        s.points.push(Point {
            id: id.clone(),
            u: 0.,
            v: 5. + (i + 1) as f64 * 0.1,
        });
        s.constraints.push(Constraint {
            id: format!("d{i}"),
            rule: Rule::Distance {
                start: prev,
                end: id.clone(),
                axis: Direction::V,
                value: "step".into(),
            },
        });
        prev = id;
    }
    s.constraints.push(Constraint {
        id: "return".into(),
        rule: Rule::Distance {
            start: prev,
            end: "north".into(),
            axis: Direction::V,
            value: "delta".into(),
        },
    });
    for (name, value) in [("step", 0.1), ("delta", -5.7)] {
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
    let plan = doc.compile().unwrap();
    assert_eq!(plan.solutions["section"].revolve_axes().count(), 1);
    set(&mut doc, "delta", Unit::Mm, -5.700001);
    assert_eq!(doc.compile().unwrap_err().code, "revolve.collapsed");
}

#[test]
fn driven_maximum_diameter_is_inclusive() {
    let mut doc = bushing();
    let s = section(&mut doc);
    s.constraints.remove(3);
    s.points.push(Point {
        id: "g".into(),
        u: 900.2,
        v: 5.,
    });
    s.constraints.push(Constraint {
        id: "pin_g".into(),
        rule: Rule::Fixed { point: "g".into() },
    });
    s.constraints.push(Constraint {
        id: "offset".into(),
        rule: Rule::Distance {
            start: "c".into(),
            end: "g".into(),
            axis: Direction::U,
            value: "delta".into(),
        },
    });
    doc.parameters.push(Parameter {
        id: "delta".into(),
        symbol: "delta".into(),
        label: "Offset".into(),
        expr: Expr::Literal {
            unit: Unit::Mm,
            value: 400.2,
        },
    });
    let p = doc.compile().unwrap().revolves["bushing"];
    assert!((p.flange - 500.).abs() < 1e-12);
    set(&mut doc, "delta", Unit::Mm, 400.199999);
    assert_eq!(doc.compile().unwrap_err().code, "revolve.span");
}

#[test]
fn nominal_wall_from_a_larger_offset_survives_contour_checks() {
    let mut doc = sized([0.1, 0.2, 10.], [0., 0.1, 0.2]);
    let s = section(&mut doc);
    s.constraints
        .iter_mut()
        .find(|c| c.id == "drive")
        .unwrap()
        .rule = Rule::Distance {
        start: "d".into(),
        end: "c".into(),
        axis: Direction::U,
        value: "radius".into(),
    };
    // At the upper rim, (10 - 9.8) - 0.1 rounds below 0.1 mm.
    set(&mut doc, "radius", Unit::Mm, 9.8);
    let plan = doc.compile().unwrap();
    assert_eq!(plan.solutions["section"].contour().unwrap().len(), 6);
    assert!((plan.revolves["bushing"].upper - 0.2).abs() < 1e-14);
    set(&mut doc, "radius", Unit::Mm, 9.800001);
    let err = doc.compile().unwrap_err();
    assert_eq!(err.code, "revolve.profile");
    assert!(err.message.contains("contour.degenerate: ef"));
}

#[test]
fn radial_and_axial_limits_are_inclusive_and_apply_to_the_solved_section() {
    let radii = [4., 7., 10.];
    let heights = [0., 5., 20.];
    let small = sized([0.1, 0.2, 0.3], [0., 0.1, 0.2]);
    let plan = small.compile().unwrap();
    assert!((plan.revolves["bushing"].volume_mm3 - 0.011 * PI).abs() < 1e-12);
    let large = sized([4., 7., 500.], [-500., 0., 500.]);
    let plan = large.compile().unwrap();
    let p = &plan.revolves["bushing"];
    assert_eq!(
        [p.flange, p.bottom, p.shoulder, p.top],
        [500., -500., 0., 500.]
    );
    for bore in [-1., 0.] {
        let doc = sized([bore, 7., 10.], heights);
        assert_eq!(doc.compile().unwrap_err().code, "revolve.crossing");
    }
    for doc in [
        sized([0.099999, 7., 10.], heights),
        sized([4., 7., 500.000001], heights),
        sized(radii, [-500., 0., 500.000001]),
    ] {
        assert_eq!(doc.compile().unwrap_err().code, "revolve.span");
    }
    for doc in [
        sized([4., 4.099999, 10.], heights),
        sized([4., 9.900001, 10.], heights),
        sized(radii, [0., 0.099999, 20.]),
        sized(radii, [0., 5., 5.099999]),
    ] {
        let err = doc.compile().unwrap_err();
        assert_eq!(err.code, "revolve.profile");
        assert!(err.message.contains("contour.degenerate"));
    }
}

#[test]
fn reject_inverted_flange_sloped_wall_and_incomplete_boundary() {
    let inverted = sized([4., 10., 7.], [0., 5., 20.]);
    assert_eq!(inverted.compile().unwrap_err().code, "revolve.shape");
    let mut doc = bushing();
    let s = section(&mut doc);
    s.constraints.retain(|c| c.id != "shaft");
    s.points[6].u += 1e-8;
    assert_eq!(doc.compile().unwrap_err().code, "revolve.shape");
    let s = section(&mut doc);
    s.points[6].u = 7.;
    check_plan(&doc.compile().unwrap(), 7., 360.);
    section(&mut doc).profiles[0].edges.pop();
    let err = doc.compile().unwrap_err();
    assert_eq!(err.code, "revolve.profile");
    assert!(err.message.contains("contour.open"));
}

#[test]
fn a_closed_rectangle_in_the_same_sketch_is_not_a_stepped_section() {
    let mut doc = bushing();
    let s = section(&mut doc);
    s.points.push(Point {
        id: "g".into(),
        u: 10.,
        v: 20.,
    });
    for (id, start, end) in [("bg", "b", "g"), ("gf", "g", "f")] {
        s.lines.push(Line {
            id: id.into(),
            start: start.into(),
            end: end.into(),
            construction: false,
        });
    }
    s.profiles.push(Profile {
        id: "plain".into(),
        edges: ["ab", "bg", "gf", "fa"].map(String::from).into(),
    });
    s.profile_contour("plain").unwrap();
    check_plan(&doc.compile().unwrap(), 7., 360.);
    let Operation::Revolve { profile, .. } = &mut doc.history[1].op else {
        panic!()
    };
    *profile = "plain".into();
    assert_eq!(doc.compile().unwrap_err().code, "revolve.shape");
}

fn disconnected() -> Document {
    let mut doc = bushing();
    let block = Document::default();
    doc.history.extend(block.history);
    doc.parameters.extend(block.parameters);
    doc.root = block.root;
    doc
}

#[test]
fn disconnected_turns_still_require_validation_but_do_not_change_the_root_signature() {
    let mut doc = disconnected();
    assert!(doc.has_profiles());
    let initial = doc.compile().unwrap();
    assert_eq!(initial.active, ["block"]);
    assert!(!initial.can_reuse_evaluation());
    check_plan(&initial, 7., 360.);
    set(&mut doc, "radius", Unit::Mm, 8.);
    let changed = doc.compile().unwrap();
    check_plan(&changed, 8., 360.);
    assert_eq!(initial.signature, changed.signature);
    #[cfg(feature = "kernel")]
    assert_ne!(initial.assembly_signature(), changed.assembly_signature());
    section(&mut doc).lines.remove(0);
    assert_eq!(doc.compile().unwrap_err().code, "revolve.axis");
}

#[test]
fn budget_counts_every_turn_including_sector_clipping_and_disconnected_work() {
    for (angle, count, booleans) in [(360., 16, 32), (270., 10, 30)] {
        let mut doc = bushing();
        set(&mut doc, "sweep", Unit::Deg, angle);
        for i in 1..=count {
            let mut next = doc.history[1].clone();
            next.id = format!("copy{i}");
            doc.history.push(next);
        }
        let excess = doc.history.pop().unwrap();
        let plan = doc.compile().unwrap();
        assert_eq!(plan.revolves.len(), count);
        assert_eq!(plan.transforms, count * 3);
        assert_eq!(plan.booleans, booleans);
        doc.history.push(excess);
        assert_eq!(doc.compile().unwrap_err().code, "budget.work");
    }
}

#[test]
fn translation_budget_includes_the_revolved_body_and_tool_reach() {
    let mut doc = bushing();
    doc.parameters.push(Parameter {
        id: "offset".into(),
        symbol: "offset".into(),
        label: "Shift in X".into(),
        expr: Expr::Literal {
            unit: Unit::Mm,
            value: 1950.,
        },
    });
    doc.history.push(Feature {
        id: "moved".into(),
        label: "Shifted bushing".into(),
        suppressed: false,
        op: Operation::Translate {
            input: doc.root.clone(),
            x: "offset".into(),
            y: "radius".into(),
            z: "radius".into(),
        },
    });
    doc.root = link("moved", Role::Solid);
    // The clipping box reaches sqrt(2 * 11² + 21²) mm, just over 26 mm.
    set(&mut doc, "sweep", Unit::Deg, 270.);
    assert_eq!(doc.compile().unwrap().transforms, 4);
    set(&mut doc, "offset", Unit::Mm, 1960.);
    assert_eq!(doc.compile().unwrap_err().code, "budget.work");
}

#[cfg(feature = "kernel")]
mod geometry {
    use super::*;
    use cad_kit::Build;
    use cadrum::DVec3 as V;

    #[test]
    fn signed_quadrants_bore_and_shoulder_match_the_analytical_sweep() {
        let mut live = Evaluation::default();
        let mut doc = bushing();
        for degrees in [90., 180., 270., 360.] {
            set(&mut doc, "sweep", Unit::Deg, degrees);
            for (direction, sign) in [(Positive, 1.), (Negative, -1.)] {
                doc.history[1].op = turn("spindle", direction);
                let expected = 915. * PI * degrees / 360.;
                let (trace, result) = live.evaluate(&doc, false);
                assert!((result.unwrap() - expected).abs() < 0.001);
                assert!(trace.kernel_calls > 0);
                assert_eq!(trace.evaluated, ["section", "bushing"]);
                let assembly = doc.build().unwrap();
                assert_eq!(assembly.parts.len(), 1);
                let body = assembly.parts.into_iter().next().unwrap().into_solid();
                assert!((body.volume() - expected).abs() < 0.001);
                // Sample well inside each quadrant, away from radial cut faces.
                for (i, (x, y)) in [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)]
                    .into_iter()
                    .enumerate()
                {
                    let at = |r, z| V::new(x * r, sign * y * r, z);
                    let swept = (i as f64) * 90. < degrees;
                    assert_eq!(body.contains(at(4., 12.)), swept);
                    assert_eq!(body.contains(at(6., 2.)), swept);
                    assert!(!body.contains(at(6., 12.)));
                    assert!(!body.contains(at(2., 2.)));
                    assert!(!body.contains(at(2., 12.)));
                }
            }
        }
    }

    #[test]
    fn live_radius_edit_rebuilds_and_invalid_axis_evicts_the_previous_body() {
        let mut live = Evaluation::default();
        let mut doc = bushing();
        let original = live.evaluate(&doc, false).1.unwrap();
        assert!((original - 915. * PI).abs() < 0.001);
        doc.history[1].label = "Sleeve".into();
        let (trace, result) = live.evaluate(&doc, false);
        assert_eq!(result.unwrap(), original);
        assert_eq!(trace.kernel_calls, 0);
        set(&mut doc, "radius", Unit::Mm, 8.);
        let (trace, result) = live.evaluate(&doc, false);
        assert!(trace.kernel_calls > 0);
        assert!((result.unwrap() - 1140. * PI).abs() < 0.001);
        let spindle = section(&mut doc).lines.remove(0);
        let (trace, result) = live.evaluate(&doc, false);
        assert_eq!(result.unwrap_err().code, "revolve.axis");
        assert_eq!(trace.kernel_calls, 0);
        section(&mut doc).lines.insert(0, spindle);
        let (trace, result) = live.evaluate(&doc, false);
        assert!(trace.kernel_calls > 0);
        assert!((result.unwrap() - 1140. * PI).abs() < 0.001);
    }

    #[test]
    fn disconnected_turns_are_built_even_on_a_root_cache_hit() {
        let mut live = Evaluation::default();
        let mut doc = disconnected();
        for radius in [7., 8., 8.] {
            set(&mut doc, "radius", Unit::Mm, radius);
            let (trace, result) = live.evaluate(&doc, false);
            assert!((result.unwrap() - 1000.).abs() < 0.001);
            assert!(trace.evaluated.iter().any(|id| id == "bushing"));
            assert!(trace.kernel_calls > 1);
        }
    }
}
