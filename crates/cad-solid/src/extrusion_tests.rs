use super::*;
use std::f64::consts::PI;

// History positions in the public example, independent of graph traversal order.
const OUTLINE: usize = 0;
const PLATE: usize = 1;
const BORE: usize = 2;
const POCKET: usize = 3;

fn mount() -> Document {
    let design = serde_json::from_str(include_str!("../../../examples/sketch/mount.json")).unwrap();
    Document::open(&design).unwrap()
}

fn link(id: &str, role: Role) -> Link {
    Link {
        id: id.into(),
        role,
    }
}

fn mm(value: f64) -> Expr {
    Expr::Literal {
        value,
        unit: Unit::Mm,
    }
}

fn set(doc: &mut Document, id: &str, expr: Expr) {
    doc.parameters.iter_mut().find(|p| p.id == id).unwrap().expr = expr;
}

fn sketch(doc: &mut Document, index: usize) -> &mut Sketch {
    let Operation::Sketch(s) = &mut doc.history[index].op else {
        panic!()
    };
    s
}

fn with_reach() -> Document {
    let mut doc = mount();
    doc.parameters.push(Parameter {
        id: "reach".into(),
        symbol: "reach".into(),
        label: "Feature depth".into(),
        expr: mm(3.),
    });
    doc
}

#[test]
fn solved_offset_scale_applies_to_clearance_and_contour_length() {
    for circle in [true, false] {
        let mut doc = mount();
        let (index, point, offset, driving, code) = if circle {
            set(&mut doc, "dia", mm(0.2));
            (BORE, "center", 9.8, "offset_u", "profile.clearance")
        } else {
            doc.history.truncate(2);
            doc.root = link("plate", Role::Solid);
            set(&mut doc, "height", mm(0.2));
            (OUTLINE, "b", 9.9, "drive", "contour.degenerate")
        };
        let s = sketch(&mut doc, index);
        s.points[1].u = 10. - offset;
        s.points.push(Point {
            id: "g".into(),
            u: 10.,
            v: 0.,
        });
        s.constraints.retain(|c| c.id != driving);
        s.constraints.push(Constraint {
            id: "pin_g".into(),
            rule: Rule::Fixed { point: "g".into() },
        });
        s.constraints.push(Constraint {
            id: driving.into(),
            rule: Rule::Distance {
                start: point.into(),
                end: "g".into(),
                axis: Direction::U,
                value: "x".into(),
            },
        });
        set(&mut doc, "x", mm(offset));
        let plan = doc.compile().unwrap();
        assert!(plan.solutions[&doc.history[index].id].contour().is_ok());
        set(&mut doc, "x", mm(offset + 1e-6));
        assert_eq!(doc.compile().unwrap_err().code, code);
    }
}

fn boss(direction: Normal) -> Operation {
    Operation::Additive {
        target: link("plate", Role::Solid),
        sketch: link("bore", Role::Sketch),
        profile: "cutout".into(),
        direction,
        depth: "reach".into(),
    }
}

fn cut(direction: Normal, depth: PocketDepth) -> Operation {
    Operation::Pocket {
        target: link("plate", Role::Solid),
        sketch: link("bore", Role::Sketch),
        profile: "cutout".into(),
        direction,
        depth,
    }
}

fn cylinder(direction: Normal) -> Operation {
    Operation::Extrude {
        sketch: link("bore", Role::Sketch),
        profile: "cutout".into(),
        direction,
        depth: "depth".into(),
    }
}

fn batch(expected_revision: u64, edits: Vec<Edit>) -> Command {
    Command {
        expected_revision,
        action: Action::Batch { edits },
    }
}

fn ids<const N: usize>(names: [&str; N]) -> BTreeSet<String> {
    names.map(String::from).into()
}

fn check_plate(plan: &Explanation, width: f64) {
    assert_eq!(plan.values["width"], (Unit::Mm, width));
    assert_eq!(plan.values["x"], (Unit::Mm, width - 12.));
    for id in ["outline", "bore"] {
        let solution = &plan.solutions[id];
        assert_eq!(solution.freedom, 0);
        assert!((0.0..=1e-7).contains(&solution.residual_mm));
    }
    let outline = &plan.solutions["outline"].sketch;
    let vertices: Vec<_> = outline.points.iter().map(|p| (p.u, p.v)).collect();
    assert_eq!(vertices, [(0., 0.), (width, 0.), (width, 50.), (0., 50.)]);
    let bore = &plan.solutions["bore"].sketch;
    assert_eq!((bore.points[1].u, bore.points[1].v), (width - 12., 15.));
    assert_eq!(bore.circles[0].radius, 4.);
    let pocket = &plan.extrusions["pocket"];
    assert_eq!(pocket.plane, Plane::Xy);
    assert_eq!(pocket.stock.range, [0., 6.]);
    assert_eq!(pocket.tool.unwrap().range, [-1., 7.]);
    assert!((pocket.volume_mm3 - 6. * (width * 50. - 16. * PI)).abs() <= 0.001);
}

#[test]
fn mount_graph_drives_both_sketches_and_restores_history() {
    let doc = mount();
    let initial = doc.compile().unwrap();
    check_plate(&initial, 80.);
    assert_eq!(initial.values["depth"], (Unit::Mm, 6.));
    assert_eq!(initial.dependencies["outline"], ids(["width", "height"]));
    assert_eq!(initial.dependencies["plate"], ids(["outline", "depth"]));
    assert_eq!(initial.dependencies["bore"], ids(["x", "y", "dia"]));
    assert_eq!(initial.dependencies["pocket"], ids(["plate", "bore"]));
    assert_eq!(
        doc.history[PLATE].op.links(),
        [&link("outline", Role::Sketch)]
    );
    assert_eq!(
        doc.history[POCKET].op,
        cut(Normal::Negative, PocketDepth::ThroughAll)
    );
    assert_eq!(
        doc.history[POCKET].op.links(),
        [&link("plate", Role::Solid), &link("bore", Role::Sketch)]
    );
    assert_eq!(initial.active.last().unwrap(), "pocket");
    assert!(initial.active.contains(&"plate".into()));

    let mut session = Session::new(doc.clone()).unwrap();
    let change = session
        .apply(batch(
            0,
            vec![Edit::Formula {
                id: "width".into(),
                text: "100mm".into(),
            }],
        ))
        .unwrap();
    let affected = ids(["width", "outline", "plate", "x", "bore", "pocket"]);
    let mut preview = ids(["width"]);
    initial.include_consumers(&mut preview);
    assert_eq!(preview, affected);
    assert_eq!(change.affected, affected);
    assert!(change.geometry_changed);
    check_plate(&change.plan, 100.);
    assert_eq!(change.plan.sketches, initial.sketches);
    let wide = session.document().clone();
    assert_eq!(Document::open(&Design::new(&wide)).unwrap(), wide);

    let undo = session
        .apply(Command {
            expected_revision: 1,
            action: Action::Undo,
        })
        .unwrap();
    assert_eq!(undo.affected, affected);
    assert_eq!(undo.plan.signature, initial.signature);
    assert_eq!(session.document(), &doc);
    // At 16 mm the solved circle touches the left edge. A rejected edit
    // must not consume the redo or retain an earlier edit in the batch.
    assert!(
        session
            .apply(batch(
                2,
                vec![
                    Edit::Rename {
                        id: "plate".into(),
                        label: "Discard".into()
                    },
                    Edit::Set {
                        id: "width".into(),
                        expr: mm(16.)
                    },
                ]
            ))
            .is_err()
    );
    assert_eq!(session.document(), &doc);
    assert_eq!(session.history_lengths(), (0, 1));
    assert_eq!(session.revision(), 2);
    let redo = session
        .apply(Command {
            expected_revision: 2,
            action: Action::Redo,
        })
        .unwrap();
    assert_eq!(redo.affected, affected);
    assert_eq!(redo.plan.signature, change.plan.signature);
    assert_eq!(session.document(), &wide);
    assert_eq!(session.history_lengths(), (1, 0));
}

#[test]
fn rounding_along_a_constrained_edge_is_not_a_sloped_profile() {
    let mut doc = mount();
    set(&mut doc, "width", mm(80.1));
    let s = sketch(&mut doc, OUTLINE);
    s.points[0].u = 0.1;
    s.points[2].u = 80.2;
    s.constraints.insert(
        1,
        Constraint {
            id: "pin_c".into(),
            rule: Rule::Fixed { point: "c".into() },
        },
    );
    doc.compile().unwrap();
    let s = sketch(&mut doc, OUTLINE);
    let right = s.constraints.remove(4);
    assert_eq!(right.id, "right_side");
    s.constraints.push(right);
    doc.compile().unwrap();
    let s = sketch(&mut doc, OUTLINE);
    s.points[2].u += 1e-8;
    assert_eq!(doc.compile().unwrap_err().code, "profile.shape");
}

#[test]
fn dimensions_crossing_zero_and_translated_diameters_use_the_operand_scale() {
    let mut doc = mount();
    doc.history.truncate(2);
    doc.root = link("plate", Role::Solid);
    let s = sketch(&mut doc, OUTLINE);
    for (p, u) in s.points.iter_mut().zip([-79.9, 0.1, 0.1, -79.9]) {
        p.u = u;
    }
    s.constraints.insert(
        1,
        Constraint {
            id: "pin_c".into(),
            rule: Rule::Fixed { point: "c".into() },
        },
    );
    let right = s.constraints.remove(4);
    s.constraints.push(right);
    doc.compile().unwrap();

    let mut doc = mount();
    doc.root = link("plate", Role::Solid);
    doc.history.pop();
    doc.history[PLATE].op = cylinder(Normal::Positive);
    let s = sketch(&mut doc, BORE);
    s.constraints.clear();
    s.points[1].u = 524.07;
    s.points[1].v = 0.;
    s.circles[0].radius = 500.;
    doc.compile().unwrap();
    sketch(&mut doc, BORE).circles[0].radius = 500.000001;
    assert_eq!(doc.compile().unwrap_err().code, "profile.span");
}

#[test]
fn nominal_minimum_wall_and_floor_survive_subtraction() {
    let mut doc = with_reach();
    doc.history[POCKET].op = cut(Normal::Negative, PocketDepth::Blind("reach".into()));
    set(&mut doc, "dia", mm(23.8));
    set(&mut doc, "reach", mm(5.9));
    doc.compile().unwrap();
    set(&mut doc, "reach", mm(5.900001));
    assert_eq!(doc.compile().err().unwrap().code, "profile.floor");
    set(&mut doc, "reach", mm(5.9));
    set(&mut doc, "dia", mm(23.800001));
    assert_eq!(doc.compile().err().unwrap().code, "profile.clearance");
}

#[test]
fn signatures_follow_live_profiles_direction_and_depth() {
    let mut doc = with_reach();
    let through = doc.compile().unwrap().signature;
    doc.history[BORE].label = "New name".into();
    set(&mut doc, "reach", mm(2.));
    assert_eq!(doc.compile().unwrap().signature, through);
    set(&mut doc, "y", mm(19.));
    assert_ne!(doc.compile().unwrap().signature, through);
    doc.root = link("plate", Role::Solid);
    let blank = doc.compile().unwrap().signature;
    set(&mut doc, "y", mm(15.));
    assert_eq!(doc.compile().unwrap().signature, blank);
    set(&mut doc, "depth", mm(7.));
    assert_ne!(doc.compile().unwrap().signature, blank);

    doc.root = link("pocket", Role::Solid);
    let mut signatures = BTreeSet::new();
    for op in [
        cut(Normal::Negative, PocketDepth::Blind("reach".into())),
        cut(Normal::Positive, PocketDepth::Blind("reach".into())),
        boss(Normal::Positive),
        boss(Normal::Negative),
    ] {
        doc.history[POCKET].op = op;
        let feature = &doc.history[POCKET].op;
        assert_eq!(feature.role(), Role::Solid);
        assert_eq!(
            feature.links(),
            [&link("plate", Role::Solid), &link("bore", Role::Sketch)]
        );
        assert_eq!(feature.properties(), [("reach", Unit::Mm)]);
        for depth in [2., 3.] {
            set(&mut doc, "reach", mm(depth));
            let plan = doc.compile().unwrap();
            assert_eq!(plan.dependencies["pocket"], ids(["plate", "bore", "reach"]));
            assert!(signatures.insert(plan.signature));
        }
    }
}

fn add_pilot(s: &mut Sketch) {
    s.points.push(Point {
        id: "site".into(),
        u: 20.,
        v: 20.,
    });
    s.constraints.push(Constraint {
        id: "fix_site".into(),
        rule: Rule::Fixed {
            point: "site".into(),
        },
    });
    s.circles.push(Circle {
        id: "pilot".into(),
        center: "site".into(),
        radius: 3.,
        construction: false,
    });
    s.constraints.push(Constraint {
        id: "pilot_size".into(),
        rule: Rule::Diameter {
            circle: "pilot".into(),
            value: "depth".into(),
        },
    });
    s.profiles.push(Profile {
        id: "small".into(),
        edges: vec!["pilot".into()],
    });
}

#[test]
fn profile_selection_is_explicit_and_local_to_the_linked_sketch() {
    let mut doc = mount();
    add_pilot(sketch(&mut doc, BORE));
    let mut session = Session::new(doc.clone()).unwrap();
    let select = |name: &str| {
        let mut op = doc.history[POCKET].op.clone();
        let Operation::Pocket { profile, .. } = &mut op else {
            panic!()
        };
        *profile = name.into();
        Edit::Properties {
            id: "pocket".into(),
            op,
        }
    };
    for name in ["rim", "hole", "missing"] {
        assert!(session.apply(batch(0, vec![select(name)])).is_err());
    }
    let change = session.apply(batch(0, vec![select("small")])).unwrap();
    assert!(change.geometry_changed);
    assert_eq!(change.affected, ids(["pocket"]));
    assert_eq!(change.plan.dependencies["pocket"], ids(["plate", "bore"]));
    let volume = change.plan.extrusions["pocket"].volume_mm3;
    assert!((volume - 6. * (80. * 50. - 9. * PI)).abs() <= 0.001);
}

#[test]
fn typed_ports_require_explicit_rewiring() {
    let mut doc = with_reach();
    add_pilot(sketch(&mut doc, OUTLINE));
    let mut spare = doc.history[PLATE].clone();
    spare.id = "spare".into();
    doc.history.push(spare);
    let rewire = |id: &str, port, source| Edit::Rewire {
        id: id.into(),
        port,
        source,
    };
    let spare = link("spare", Role::Solid);
    for op in [doc.history[POCKET].op.clone(), boss(Normal::Positive)] {
        doc.history[POCKET].op = op.clone();
        let mut session = Session::new(doc.clone()).unwrap();
        let mut swapped = op;
        let (target, sketch, profile) = match &mut swapped {
            Operation::Additive {
                target,
                sketch,
                profile,
                ..
            }
            | Operation::Pocket {
                target,
                sketch,
                profile,
                ..
            } => (target, sketch, profile),
            _ => panic!(),
        };
        *target = spare.clone();
        *sketch = link("outline", Role::Sketch);
        *profile = "small".into();
        let select = Edit::Properties {
            id: "pocket".into(),
            op: swapped,
        };
        let move_sketch = rewire("pocket", Port::Sketch, link("outline", Role::Sketch));
        for edit in [
            select.clone(),
            move_sketch.clone(),
            Edit::Suppress {
                id: "pocket".into(),
                suppressed: true,
            },
            rewire("pocket", Port::Target, link("plate", Role::Sketch)),
            rewire("pocket", Port::Target, link("bore", Role::Sketch)),
            rewire("pocket", Port::Target, link("pocket", Role::Solid)),
            rewire("pocket", Port::Sketch, link("bore", Role::Solid)),
            rewire("pocket", Port::Sketch, spare.clone()),
            rewire("plate", Port::Sketch, spare.clone()),
            rewire("plate", Port::Target, spare.clone()),
        ] {
            assert!(
                session.apply(batch(0, vec![edit.clone()])).is_err(),
                "{edit:?}"
            );
            assert_eq!(session.document(), &doc);
        }
        let change = session
            .apply(batch(
                0,
                vec![rewire("pocket", Port::Target, spare.clone())],
            ))
            .unwrap();
        assert!(change.plan.active.contains(&spare.id));
        assert!(!change.plan.active.contains(&"plate".into()));
        assert!(change.geometry_changed);
        assert!(session.apply(batch(1, vec![select.clone()])).is_err());
        let change = session.apply(batch(1, vec![move_sketch, select])).unwrap();
        assert!(change.plan.dependencies["pocket"].contains("outline"));
        assert!(!change.plan.dependencies["pocket"].contains("bore"));
        assert!(change.geometry_changed);
    }

    // Profile IDs are globally unique. Rewire and select the new sketch's
    // own profile in one batch; neither change is valid on its own.
    let mut session = Session::new(doc).unwrap();
    let edits = vec![
        Edit::Root {
            source: link("plate", Role::Solid),
        },
        Edit::Delete {
            id: "pocket".into(),
        },
        rewire("plate", Port::Sketch, link("bore", Role::Sketch)),
        Edit::Properties {
            id: "plate".into(),
            op: cylinder(Normal::Positive),
        },
    ];
    let change = session.apply(batch(0, edits)).unwrap();
    assert_eq!(change.plan.dependencies["plate"], ids(["bore", "depth"]));
    assert!(!change.plan.active.contains(&"outline".into()));
}

#[test]
fn reject_unsupported_profiles_targets_and_depths_before_evaluation() {
    let doc = with_reach();
    for (x, diameter) in [(92., 8.), (40., 120.)] {
        let mut bad = doc.clone();
        set(&mut bad, "x", mm(x));
        set(&mut bad, "dia", mm(diameter));
        assert!(
            bad.compile().is_err(),
            "through cut outside or covering stock"
        );
    }
    let mut nested = doc.clone();
    let mut second = nested.history[POCKET].clone();
    second.id = "second".into();
    let Operation::Pocket { target, .. } = &mut second.op else {
        panic!()
    };
    *target = nested.root.clone();
    nested.history.push(second);
    nested.root = link("second", Role::Solid);
    assert!(
        nested.compile().is_err(),
        "accepted an already modified target"
    );

    let mut open = doc.clone();
    sketch(&mut open, OUTLINE).profiles[0].edges.pop();
    assert!(open.compile().is_err());
    let mut trapezoid = doc.clone();
    let outline = sketch(&mut trapezoid, OUTLINE);
    outline.points[3].u = 6.;
    let left = outline
        .constraints
        .iter_mut()
        .find(|c| c.id == "left_side")
        .unwrap();
    left.rule = Rule::Distance {
        start: "a".into(),
        end: "d".into(),
        axis: Direction::U,
        value: "depth".into(),
    };
    assert!(trapezoid.compile().is_err());
    for index in [PLATE, POCKET] {
        let mut suppressed = doc.clone();
        suppressed.history[index].suppressed = true;
        assert!(suppressed.compile().is_err());
    }
    for op in [
        boss(Normal::Positive),
        cut(Normal::Negative, PocketDepth::Blind("reach".into())),
    ] {
        let mut base = doc.clone();
        base.history[POCKET].op = op;
        base.compile().unwrap();
        for id in ["depth", "reach"] {
            for expr in [
                mm(0.),
                mm(-1.),
                Expr::Literal {
                    unit: Unit::Deg,
                    value: 3.,
                },
            ] {
                let mut bad = base.clone();
                set(&mut bad, id, expr);
                assert!(bad.compile().is_err(), "{id}: {bad:?}");
            }
        }
        for x in [4., 76., 78., 92.] {
            let mut bad = base.clone();
            set(&mut bad, "x", mm(x));
            assert!(bad.compile().is_err(), "accepted center U={x}");
        }
        let block = Operation::Box {
            width: "width".into(),
            depth: "height".into(),
            height: "depth".into(),
        };
        for target in [block, cylinder(Normal::Positive)] {
            let mut bad = base.clone();
            bad.history[PLATE].op = target;
            assert!(bad.compile().is_err());
        }
        sketch(&mut base, BORE).plane = Plane::Xz;
        assert!(base.compile().is_err());
    }
    for depth in ["depth", "dia", "missing"] {
        let mut bad = doc.clone();
        bad.history[POCKET].op = cut(Normal::Negative, PocketDepth::Blind(depth.into()));
        assert!(bad.compile().is_err(), "accepted blind depth {depth}");
    }
}

#[cfg(feature = "kernel")]
mod geometry {
    use super::*;
    use cad_kit::Build;
    use cadrum::{DVec3 as V, Solid};

    // Evaluation checks the live cache; a fresh build exposes the exact body
    // for independent orientation, location and material checks.
    fn body(live: &mut Evaluation, doc: &Document, volume: f64, a: V, b: V) -> Solid {
        let (trace, result) = live.evaluate(doc, false);
        let actual = result.unwrap();
        assert!(trace.kernel_calls > 0);
        assert!((actual - volume).abs() <= 0.001, "{actual} vs {volume}");
        let assembly = doc.build().unwrap();
        assert_eq!(assembly.instances.len(), 1);
        assert_eq!(assembly.parts.len(), 1);
        let solid = assembly.parts.into_iter().next().unwrap().into_solid();
        assert!((solid.volume() - volume).abs() <= 0.001);
        let [lo, hi] = solid.bounding_box();
        for (got, want) in [(lo, a.min(b)), (hi, a.max(b))] {
            assert!(
                got.is_finite() && (got - want).abs().max_element() <= 0.0001,
                "{got:?} vs {want:?}"
            );
        }
        solid
    }

    #[test]
    fn six_orientations_at_both_widths() {
        use Normal::{Negative, Positive};
        let mut live = Evaluation::default();
        for plane in [Plane::Xy, Plane::Xz, Plane::Yz] {
            for (outward, inward, sign) in [(Positive, Negative, 1.), (Negative, Positive, -1.)] {
                // h measures distance from the datum toward the end of the base.
                let point = |u, v, h| match plane {
                    Plane::Xy => V::new(u, v, sign * h),
                    Plane::Xz => V::new(u, -sign * h, v),
                    Plane::Yz => V::new(sign * h, u, v),
                };
                for width in [80., 100.] {
                    let mut doc = with_reach();
                    set(&mut doc, "width", mm(width));
                    sketch(&mut doc, OUTLINE).plane = plane;
                    sketch(&mut doc, BORE).plane = plane;
                    let Operation::Extrude { direction, .. } = &mut doc.history[PLATE].op else {
                        panic!()
                    };
                    *direction = outward;
                    let x = width - 12.;
                    let center = |h| point(x, 15., h);
                    let stock = width * 50. * 6.;
                    let area = 16. * PI;
                    let far = point(width, 50., 6.);

                    doc.root = link("plate", Role::Solid);
                    let plate = body(&mut live, &doc, stock, V::ZERO, far);
                    assert!(plate.contains(center(3.)));

                    doc.root = link("pocket", Role::Solid);
                    doc.history[POCKET].op = cut(inward, PocketDepth::ThroughAll);
                    let through = body(&mut live, &doc, stock - 6. * area, V::ZERO, far);
                    for h in [0.1, 3., 5.9] {
                        assert!(!through.contains(center(h)));
                    }
                    for u in [width - 7., 12.] {
                        assert!(through.contains(point(u, 15., 3.)));
                    }
                    if width == 100. {
                        assert!(through.contains(point(68., 15., 3.)));
                    }

                    for (entry, floor, drill) in [(5., 1., inward), (1., 5., outward)] {
                        doc.history[POCKET].op = cut(drill, PocketDepth::Blind("reach".into()));
                        let blind = body(&mut live, &doc, stock - 3. * area, V::ZERO, far);
                        assert!(!blind.contains(center(entry)));
                        assert!(blind.contains(center(floor)));
                    }
                    for (grow, start, end, tip) in [(outward, 0., 9., 8.), (inward, -3., 6., -2.)] {
                        doc.history[POCKET].op = boss(grow);
                        let added = body(
                            &mut live,
                            &doc,
                            stock + 3. * area,
                            point(0., 0., start),
                            point(width, 50., end),
                        );
                        assert!(added.contains(center(tip)));
                        assert!(!added.contains(point(width - 7., 15., tip)));
                    }

                    doc.history.pop();
                    doc.root = link("plate", Role::Solid);
                    doc.history[PLATE].op = cylinder(outward);
                    let post = body(
                        &mut live,
                        &doc,
                        6. * area,
                        point(x - 4., 11., 0.),
                        point(x + 4., 19., 6.),
                    );
                    assert!(post.contains(center(3.)));
                    assert!(!post.contains(point(width - 7., 15., 3.)));
                }
            }
        }
    }

    #[test]
    fn moving_a_bore_rebuilds_even_at_equal_volume_and_disjoint_cuts_fail_closed() {
        let mut live = Evaluation::default();
        let mut doc = mount();
        let original = live.evaluate(&doc, false).1.unwrap();
        doc.history[POCKET].label = "Drilled".into();
        let (cached, result) = live.evaluate(&doc, false);
        assert_eq!(result.unwrap(), original);
        assert_eq!(cached.kernel_calls, 0);

        set(&mut doc, "x", mm(30.));
        let moved = body(&mut live, &doc, original, V::ZERO, V::new(80., 50., 6.));
        assert!(!moved.contains(V::new(30., 15., 3.)));
        assert!(moved.contains(V::new(68., 15., 3.)));
        set(&mut doc, "x", mm(92.));
        let (rejected, result) = live.evaluate(&doc, false);
        assert!(result.is_err());
        assert_eq!(rejected.kernel_calls, 0);
        set(&mut doc, "x", mm(30.));
        let (retry, result) = live.evaluate(&doc, false);
        assert!(retry.kernel_calls > 0);
        assert!((result.unwrap() - original).abs() <= 0.001);
    }
}
