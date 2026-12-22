use crate::{document::*, engine::*, now};
use serde_json::{Value, json};

pub const PLATE: &str = include_str!("../fixtures/plate.json");
fn param(d: &mut Doc, id: &str, v: f64) {
    d.parameters.iter_mut().find(|p| p.id == id).unwrap().expr = Expr::Mm(v)
}
fn plate(base: &Doc, fillet: bool) -> Vec<(&'static str, Doc)> {
    let mut d = base.clone();
    if fillet {
        d.history[0].op = Op::Fillet("stock".into(), "r".into());
        d.history.insert(
            0,
            Feature {
                id: "stock".into(),
                label: "Stock".into(),
                op: Op::Box("w".into(), "d".into(), "h".into()),
            },
        );
    }
    let mut out = vec![("start", d.clone())];
    param(&mut d, "w", 120.);
    out.push(("width", d.clone()));
    param(&mut d, "dia", 6.);
    out.push(("diameter", d.clone()));
    for (name, value) in [("suppress", true), ("restore", false)] {
        let Op::Pattern(_, _, _, _, off) = &mut d.history.last_mut().unwrap().op else {
            unreachable!()
        };
        *off = value;
        out.push((name, d.clone()));
    }
    let n = d.history.len();
    d.history.swap(n - 3, n - 2);
    out.push(("swap", d.clone()));
    d = out.last().unwrap().1.clone();
    d.history.swap(n - 3, n - 2);
    out.push(("undo", d.clone()));
    param(&mut d, "dia", 60.);
    out.push(("invalid", d.clone()));
    param(&mut d, "dia", 6.);
    out.push(("recover", d));
    out
}
fn fan(n: usize) -> Vec<(&'static str, Doc)> {
    let mut d = read(include_str!("../fixtures/pair.json")).unwrap();
    for i in 2..n {
        let mut f = d.history[4].clone();
        f.id = format!("lug{i}");
        d.roots.push(f.id.clone());
        d.history.push(f);
    }
    let before = d.clone();
    param(&mut d, "a", 5.);
    vec![("start", before), ("branch", d)]
}
fn chain(n: usize) -> Vec<(&'static str, Doc)> {
    let mut d = read(include_str!("../fixtures/key.json")).unwrap();
    for i in 0..n {
        let id = format!("turn{i}");
        d.history.push(Feature {
            id: id.clone(),
            label: "rotate".into(),
            op: Op::Turn(d.roots[0].clone(), "angle".into()),
        });
        d.roots[0] = id;
    }
    let before = d.clone();
    param(&mut d, "x", 10.);
    vec![("start", before), ("offset", d)]
}
fn failure() -> Vec<(&'static str, Doc)> {
    let bad = read(include_str!("../fixtures/empty.json")).unwrap();
    let mut good = bad.clone();
    param(&mut good, "gap", 5.);
    vec![("start", good.clone()), ("fail", bad), ("recover", good)]
}

pub fn samples(base: &Doc, repeats: usize, mut save: impl FnMut(&str, Vec<u8>)) -> Vec<Value> {
    let mut rows = vec![];
    let cases = [
        ("plate", plate(base, false), repeats),
        ("fillet", plate(base, true), repeats),
        ("key", chain(0), repeats),
        ("pair", fan(2), repeats),
        ("empty", failure(), 1),
        ("fan8", fan(8), 3.min(repeats)),
        ("fan24", fan(24), 3.min(repeats)),
        ("chain16", chain(16), 3.min(repeats)),
        ("chain96", chain(96), 3.min(repeats)),
    ];
    for (case, edits, count) in cases {
        let mut caches = [Cache::default(), Cache::default(), Cache::default()];
        for i in 0..count {
            for (edit, d) in &edits {
                let bytes = serde_json::to_vec(d).unwrap().len();
                let mut outcomes = [None, None, None];
                for j in 0..3 {
                    let k = (i + j) % 3;
                    let mode = ["full", "graph", "tape"][k];
                    let mut work = Work::default();
                    let t = now();
                    let out = run(d, mode, &mut caches[k], &mut work);
                    let us = ((now() - t) * 1e3).round() as u64;
                    work.handles = caches[k].len();
                    match *edit {
                        "fail" => assert!(out.as_ref().err().unwrap().contains("NotOne(0)")),
                        "invalid" => assert!(out.as_ref().err().unwrap().contains("shape.holes")),
                        _ => assert!(out.is_ok(), "{case} {edit}: {:?}", out.as_ref().err()),
                    }
                    rows.push(json!([
                        case,
                        i,
                        edit,
                        mode,
                        us,
                        bytes,
                        work,
                        out.as_ref().err()
                    ]));
                    outcomes[k] = Some(out);
                }
                for k in 1..=2 {
                    compare(outcomes[0].as_ref().unwrap(), outcomes[k].as_ref().unwrap());
                }
                if i == 0
                    && matches!(case, "plate" | "fillet" | "key" | "pair")
                    && matches!(
                        *edit,
                        "start" | "width" | "diameter" | "suppress" | "undo" | "branch" | "offset"
                    )
                {
                    for (id, e) in outcomes[1].as_ref().unwrap().as_ref().unwrap() {
                        for ext in ["step", "stl"] {
                            save(&format!("{case}-{edit}-{id}.{ext}"), e.export(ext == "stl"));
                        }
                    }
                }
            }
        }
    }
    rows
}
pub fn saved(base: &Doc) -> String {
    serde_json::to_string(&plate(base, false)[6].1).unwrap()
}
pub fn first(s: &str) -> Vec<u8> {
    let d = read(s).unwrap();
    run(&d, "full", &mut Cache::default(), &mut Work::default()).unwrap()[0]
        .1
        .export(true)
}
