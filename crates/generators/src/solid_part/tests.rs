use super::*;
use crate::project::{Kind, Project};
use serde_json::json;

fn doc(raw: &str) -> Document {
    Document::open(&serde_json::from_str(raw).unwrap()).unwrap()
}
fn plate() -> Document {
    doc(include_str!("../../../../examples/solid/plate.json"))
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
    hole.bottom = true;
    hole.end = HoleEnd::Blind { depth: "b".into() };
    doc.history[0].op = Operation::SurfaceHole(hole.clone());
    assert_eq!(doc.frame("block.base").unwrap().axes()[2][2], -1.);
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
        r#"[1,"solid-part",1,{}]"#,
        r#"{"documents":[{"design":[]}]}"#,
    ] {
        assert_eq!(
            crate::preflight(raw.as_bytes(), 256).unwrap_err().code,
            "doc.object"
        );
    }
}

#[test]
fn strict_source_and_raw_members() {
    let mut d = Design::new(&plate());
    d.parameters["history"][1]["op"]["cylinder"]["unexpected"] = json!(2);
    assert_eq!(crate::validate(&d)[0].code, "value.type");
    let raw = br#"{"x":[{"a/b~":42,"a/b\u007e":0}]}"#;
    let dup = crate::preflight(raw, raw.len()).unwrap_err();
    assert_eq!(dup.path, "/x/0/a~1b~0");
    assert_eq!(dup.code, "doc.duplicate");
    assert_eq!(
        crate::preflight(raw, raw.len() - 1).unwrap_err().code,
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
    let base = doc(include_str!("../../../../examples/solid/bracket.json"));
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

#[test]
fn project_snapshot_is_independent() {
    let a = "a".repeat(32);
    let b = "b".repeat(32);
    let mut d = plate();
    let mut p = Project::new(
        "0".repeat(32),
        "Test",
        a.clone(),
        "Original",
        Design::new(&d),
    )
    .unwrap();
    p.derive(b.clone(), "Variant", Kind::Variant).unwrap();
    set(&mut d, "width", 120.);
    p.commit(Design::new(&d)).unwrap();
    assert_ne!(p.live(&a).unwrap().design, p.live(&b).unwrap().design);
    p.trash(&a, true).unwrap();
    let mut saved = serde_json::to_value(&p).unwrap();
    Project::parse(&serde_json::to_vec(&saved).unwrap()).unwrap();
    saved["documents"][0]["design"]["parameters"]["root"]["id"] = json!("missing");
    assert!(Project::parse(&serde_json::to_vec(&saved).unwrap()).is_err());
}

#[cfg(feature = "kernel")]
#[test]
fn live_replay_matches_fresh_and_blocks_empty_results() {
    let mut live = Evaluation::default();
    let mut s = Session::new(plate()).unwrap();
    live.evaluate(s.document(), false).1.unwrap();
    let cmds: Vec<Command> =
        serde_json::from_str(include_str!("../../../../examples/solid/plate.edits.json")).unwrap();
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
    let mut d = doc(include_str!("../../../../examples/solid/common.json"));
    set(&mut d, "shift", 20.);
    assert_eq!(live.evaluate(&d, false).1.unwrap_err().code, "build.empty");
    assert!(live.evaluate(s.document(), false).0.kernel_calls > 0);
    let mut d = doc(include_str!("../../../../examples/solid/key.json"));
    let v = live.evaluate(&d, false).1.unwrap();
    set(&mut d, "x", -11.);
    let (work, moved) = live.evaluate(&d, false);
    assert!(work.kernel_calls > 0 && (moved.unwrap() - v).abs() < 0.001);
}

#[cfg(feature = "kernel")]
#[test]
fn edit_and_undo_require_review() {
    use crate::prepare::{Plan, kernel::Material};
    let mut s = Session::new(plate()).unwrap();
    let mut p = Project::new(
        "1".repeat(32),
        "Study",
        "2".repeat(32),
        "Plate",
        Design::new(s.document()),
    )
    .unwrap();
    let measure = |p: &Project| {
        let j = crate::generate(
            &p.current().design,
            p.current().revision,
            cad_kit::Quality::Preview,
            || 0.,
        )
        .unwrap();
        Material::from_job(&j).unwrap().stock
    };
    let stock = measure(&p);
    let mut plan = Plan::seed(&stock, p.active.clone(), 1);
    plan.arrange(&stock, None).unwrap();
    p.save_plan(plan.clone()).unwrap();
    for c in [
        serde_json::from_str(include_str!("../../../../examples/solid/width.apply.json")).unwrap(),
        Command {
            expected_revision: 1,
            action: Action::Undo,
        },
    ] {
        s.apply(c).unwrap();
        p.commit(Design::new(s.document())).unwrap();
        let next = measure(&p);
        let rev = p.current().revision;
        assert!(!plan.matches(&next, &p.active, rev));
        assert!(p.save_plan(plan.clone()).is_err());
        let mut reviewed = plan.clone();
        reviewed.reconcile(&next, rev).unwrap();
        if rev == 2 {
            assert!(reviewed.copies[0].plate.is_none())
        }
        assert_eq!(
            Project::parse(&serde_json::to_vec(&p).unwrap())
                .unwrap()
                .project_version,
            2
        );
    }
}
