use crate::{campaign::PLATE, document::*, engine::*};

#[test]
fn round_trip_and_invalid_files() {
    for file in ["plate", "pair", "key", "empty"] {
        let s = std::fs::read_to_string(format!("fixtures/{file}.json")).unwrap();
        let doc = read(&s).unwrap();
        assert_eq!(doc, read(&serde_json::to_string(&doc).unwrap()).unwrap());
    }
    for (name, code) in [
        ("cycle", "param.cycle"),
        ("duplicate", "doc.duplicate"),
        ("version", "doc.version"),
        ("missing", "ref.missing"),
        ("units", "param.units"),
    ] {
        let s = std::fs::read_to_string(format!("fixtures/invalid/{name}.json")).unwrap();
        assert!(read(&s).unwrap_err().starts_with(code));
    }
    assert!(read(&PLATE.replace("\"label\"", "\"color\"")).is_err());
    assert!(read(&" ".repeat(1048577)).unwrap_err().contains("budget"));
}

#[test]
fn units_bounds_and_cycles() {
    for (id, expr, code) in [
        ("two", Expr::Scalar(0.), "param.zero"),
        ("two", Expr::Scalar(1e-310), "param.range"),
        ("r", Expr::Mm(32.), "shape.radius"),
        ("inset", Expr::Mm(29.), "shape.holes"),
        ("dia", Expr::Mm(f64::NAN), "param.range"),
        ("dia", Expr::Deg(4.), "param.units"),
        ("dia", Expr::Mul("x".into(), "w".into()), "param.units"),
        (
            "dia",
            Expr::Add("x".into(), "removed".into()),
            "param.missing",
        ),
    ] {
        let mut d = read(PLATE).unwrap();
        d.parameters.iter_mut().find(|p| p.id == id).unwrap().expr = expr;
        assert!(d.compile(false).unwrap_err().starts_with(code));
    }
    let mut d = read(PLATE).unwrap();
    d.history[0].op = Op::Turn("cut".into(), "h".into());
    assert!(d.compile(false).unwrap_err().starts_with("feature.cycle"));
    let mut d = read(PLATE).unwrap();
    d.history[2].op = Op::Bore("tool".into(), "base".into(), "x".into(), "y".into());
    assert!(d.compile(false).unwrap_err().starts_with("port.type"));
    d.history = vec![d.history[0].clone(); 129];
    assert_eq!(d.compile(false).unwrap_err(), "doc.budget");
}

#[test]
fn order_and_deletion() {
    let mut d = read(PLATE).unwrap();
    d.history.reverse();
    assert_eq!(d.compile(false).unwrap().last().unwrap().f.id, "cut");
    assert!(d.compile(true).unwrap_err().starts_with("history.forward"));
    d.history.remove(1);
    assert_eq!(d.compile(false).unwrap_err(), "ref.missing cut tool");
}

// Model the compare-and-swap and completion rules without any production scheduler.
struct Trial {
    rev: u64,
    current: Doc,
    prior: Vec<Doc>,
    shown: Option<(u64, Output)>,
}
impl Trial {
    fn batch(&mut self, expected: u64, change: impl FnOnce(&mut Doc)) -> Result<()> {
        if expected != self.rev {
            return Err("edit.stale".into());
        }
        let mut d = self.current.clone();
        change(&mut d);
        d.compile(false)?;
        self.prior.push(std::mem::replace(&mut self.current, d));
        self.rev += 1;
        Ok(())
    }
    fn complete(&mut self, ticket: u64, out: Result<Output>) {
        if ticket == self.rev
            && let Ok(v) = out
        {
            self.shown = Some((ticket, v))
        }
    }
    fn exportable(&self) -> bool {
        self.shown.as_ref().is_some_and(|(r, _)| *r == self.rev)
    }
}
#[test]
fn atomic_batch_late_result_undo_and_failure() {
    let mut t = Trial {
        rev: 1,
        current: read(PLATE).unwrap(),
        prior: vec![],
        shown: None,
    };
    let mut cache = Cache::default();
    let mut build = |d: &Doc| run(d, "graph", &mut cache, &mut Work::default());
    let initial = build(&t.current);
    t.complete(1, initial.clone());
    assert!(t.exportable());
    assert!(
        t.batch(1, |d| {
            d.history[0].label = "changed".into();
            d.history.remove(1);
        })
        .is_err()
    );
    assert_eq!(t.current, read(PLATE).unwrap());
    assert!(t.prior.is_empty());
    t.batch(1, |d| d.history.swap(0, 1)).unwrap();
    assert_eq!(t.batch(1, |_| {}).unwrap_err(), "edit.stale");
    t.complete(2, build(&t.current));
    t.complete(1, initial);
    assert!(t.exportable());
    let prior = t.prior.last().unwrap().clone();
    t.batch(2, |d| *d = prior).unwrap();
    let pending = build(&t.current);
    t.batch(3, |d| {
        *d = read(include_str!("../fixtures/empty.json")).unwrap()
    })
    .unwrap();
    t.complete(3, pending);
    t.complete(4, build(&t.current));
    assert!(!t.exportable());
    assert_eq!(t.shown.as_ref().unwrap().0, 2);
    let prior = t.prior.last().unwrap().clone();
    assert_eq!(prior, read(PLATE).unwrap());
    t.batch(4, |d| *d = prior).unwrap();
    t.complete(5, build(&t.current));
    assert!(t.exportable());
}

#[test]
fn rewire_same_envelope_and_volume() {
    let mut d = read(include_str!("../fixtures/key.json")).unwrap();
    let mut c = Cache::default();
    let mut build = |d: &Doc| {
        let mut w = Work::default();
        let o = run(d, "graph", &mut c, &mut w);
        compare(
            &run(d, "full", &mut Cache::default(), &mut Work::default()),
            &o,
        );
        (o.unwrap()[0].1.export(true), w.evaluated)
    };
    let (a, _) = build(&d);
    d.history[0].label = "Renamed".into();
    assert_eq!(build(&d), (a.clone(), vec![]));
    d.parameters.push(Parameter {
        id: "other".into(),
        expr: Expr::Mm(-11.),
    });
    let Op::Bore(_, _, x, _) = &mut d.history[2].op else {
        unreachable!()
    };
    *x = "other".into();
    let (b, ids) = build(&d);
    assert_ne!(a, b);
    assert_eq!(ids, ["off", "key"]);
}
#[test]
fn probes() {
    let p = crate::probe();
    assert_eq!(p["slot_history"], 2);
    assert_eq!(p["clean_history"], 3);
}

#[test]
fn shared_blank_reaches_both_roots() {
    let mut d = read(include_str!("../fixtures/pair.json")).unwrap();
    let mut cache = Cache::default();
    let mut work = Work::default();
    let before = run(&d, "graph", &mut cache, &mut work);
    compare(
        &before,
        &run(&d, "full", &mut Cache::default(), &mut Work::default()),
    );
    d.parameters.iter_mut().find(|p| p.id == "w").unwrap().expr = Expr::Mm(34.);
    work = Work::default();
    let after = run(&d, "graph", &mut cache, &mut work);
    compare(
        &after,
        &run(&d, "full", &mut Cache::default(), &mut Work::default()),
    );
    assert_eq!(work.evaluated, ["blank", "left", "right"]);
    assert_eq!((work.hits, work.meshes), (2, 2));
}

#[test]
fn semantic_reorder_changes_axis_while_display_reorder_preserves_it() {
    // Observe the named bore by its measured analytic cylinder, never by ordinal.
    let mut d = read(include_str!("../fixtures/key.json")).unwrap();
    let mut cache = Cache::default();
    let mut axis = |d: &Doc| {
        let out = run(d, "graph", &mut cache, &mut Work::default());
        compare(
            &out,
            &run(d, "full", &mut Cache::default(), &mut Work::default()),
        );
        let bytes = out.unwrap()[0].1.export(false);
        let solids = cadrum::Solid::read_step(&mut bytes.as_slice(), Default::default()).unwrap();
        let axes: Vec<_> = solids[0]
            .iter_face()
            .filter_map(|f| f.surface())
            .filter(|s| matches!(s.kind, cadrum::SurfaceKind::Cylinder { .. }))
            .map(|s| s.origin.truncate())
            .collect();
        assert_eq!(axes.len(), 1);
        axes[0]
    };
    d.history.push(Feature {
        id: "shift".into(),
        label: "Shift".into(),
        op: Op::Move("key".into(), "y".into()),
    });
    d.roots[0] = "shift".into();
    let xy = axis(&d);
    assert!(xy.distance(cadrum::DVec2::new(0., 11.)) < 1e-6);
    d.history.swap(3, 4);
    assert_eq!(axis(&d), xy);
    d.history[3].op = Op::Move("off".into(), "y".into());
    d.history[4].op = Op::Turn("shift".into(), "angle".into());
    d.roots[0] = "key".into();
    assert!(axis(&d).distance(cadrum::DVec2::new(-5., 16.)) < 1e-6);
}
