use super::*;
use crate::project::{Kind, Project};

#[test]
fn comparison_keeps_identity_after_removal() {
    let mut l = Layout::default();
    let before = Design::new(&l);
    l.bins.remove(2);
    l.bins[2].bin.height = 5;
    let lines = crate::project::compare(&before, &Design::new(&l)).unwrap();
    assert!(
        lines.iter().any(|s| s == "/bins/d/bin/height: 3 → 5 U"),
        "{lines:?}"
    );
    assert!(!lines.iter().any(|s| s.starts_with("/bins/2/")));
}

#[test]
fn nested_inputs_are_strict() {
    let original = Design::new(&Layout::default());
    for (field, bad) in [
        ("profile", json!("PS2")),
        ("floor", json!(0.9)),
        ("rows", json!(0)),
        ("columns", json!(5)),
        ("width", json!(1.5)),
        ("wall", json!("2")),
        ("height", json!(37)),
        ("magnets", json!(true)),
    ] {
        let mut d = original.clone();
        d.parameters["bins"][2]["bin"][field] = bad;
        assert!(
            crate::validate(&d)
                .iter()
                .any(|e| !e.warning && e.path.starts_with("/bins/2/bin")),
            "{d:?}"
        );
        assert!(crate::materialize(&d).is_err());
    }
    let mut l = Layout::default();
    l.bins[0].bin.height = 2;
    l.bins[0].bin.floor = 3.;
    assert!(l.expand().is_err());
    l.bins[0].bin.lip = false;
    assert!(l.expand().is_ok());
    l.bins[0].turns = 4;
    assert!(l.expand().is_err());
    l.bins[0].turns = 0;
    for id in ["b", "", "plate", "../c", "Bin", "🤖"] {
        l.bins[0].id = id.into();
        assert!(l.expand().is_err());
    }
}

#[cfg(feature = "kernel")]
#[test]
fn extremes_and_cached_edits() {
    use cad_kit::{BuildCache, Quality};
    let mut cache = BuildCache::default();
    let mut build = |d| {
        crate::generate_cached(&d, 1, Quality::Preview, || 0., &mut cache)
            .unwrap()
            .manifest
    };
    let mut l = Layout::default();
    let m = build(Design::new(&l));
    assert_eq!(m["cache"]["solid_builds"], 4);
    l.bins.swap(2, 3);
    l.bins[2].turns = 3;
    let m = build(Design::new(&l));
    assert_eq!(m["cache"]["solid_builds"], 0);
    assert_eq!(m["cache"]["mesh_misses"], 0);
    assert_eq!(m["instances"][3]["id"], "d");
    l.bins[2].bin.height = 4;
    let m = build(Design::new(&l));
    assert_eq!(m["cache"]["solid_builds"], 1);
    assert_eq!(m["gridfinity"]["bom"].as_array().unwrap().len(), 5);
    for bin in [
        Bin {
            height: 2,
            lip: false,
            floor: 3.,
            wall: 2.,
            rows: 4,
            columns: 4,
            ..Default::default()
        },
        Bin {
            width: 3,
            depth: 3,
            height: 36,
            ..Default::default()
        },
    ] {
        let m = build(Design::new(&bin));
        assert_eq!(m["parts"].as_array().unwrap().len(), 1);
        assert!(m["parts"][0]["volume_mm3"].as_f64().unwrap() > 0.);
    }
}

#[test]
fn rotate_asymmetric_footprint() {
    let mut l = Layout::default();
    l.bins.truncate(1);
    for (turn, centre, tip) in [
        (0, [42., 21., 2.], [63., 21., 2.]),
        (1, [21., 42., 2.], [21., 63., 2.]),
        (2, [42., 21., 2.], [21., 21., 2.]),
        (3, [21., 42., 2.], [21., 21., 2.]),
    ] {
        l.bins[0].turns = turn;
        let pose = l.expand().unwrap().document.resolve().unwrap()[1];
        assert_eq!(pose.translation(), centre);
        for (x, y) in pose.point([21., 0., 0.]).iter().zip(tip) {
            assert!((x - y).abs() < 1e-8);
        }
        l.bins[0].x = 2;
        assert_eq!(l.expand().is_ok(), turn % 2 == 1);
        l.bins[0].x = 0;
    }
}
#[test]
fn limits_and_occupancy() {
    let l = Layout::default();
    let e = l.expand().unwrap();
    assert_eq!(
        (e.document.definitions.len(), e.document.instances.len()),
        (4, 5)
    );
    assert_eq!(e.report["bom"][3]["quantity"], 2);
    for x in [i32::MIN, -1, 1, 2, 3, i32::MAX] {
        let mut invalid = l.clone();
        invalid.bins[2].x = x;
        assert!(invalid.expand().is_err());
    }
    let mut d = Design::new(&l);
    d.parameters["plate"]["width"] = json!(u64::MAX);
    assert!(crate::materialize(&d).is_err());
    let mut l = Layout {
        plate: Baseplate {
            width: 6,
            depth: 6,
            ..Baseplate::default()
        },
        bins: vec![],
    };
    for i in 0..32 {
        l.bins.push(Placed {
            x: i % 6,
            y: i / 6,
            id: format!("p{i}"),
            turns: 0,
            bin: Bin::default(),
        });
    }
    assert!(l.expand().is_err());
    l.bins.pop();
    assert!(l.expand().is_ok());
    for (i, p) in l.bins.iter_mut().take(15).enumerate() {
        p.bin.height = 4 + i as u8;
    }
    assert!(l.expand().is_err());
    l.bins[0].bin = Bin::default();
    assert!(l.expand().is_ok());
    l.bins[0].bin.profile = "PS2".into();
    assert!(l.expand().is_err());
}
#[test]
fn independent_project() {
    let id = |i| format!("{i:032x}");
    let mut p = Project::new(
        id(0),
        "Grid",
        id(1),
        "Rack",
        Design::new(&crate::subrack::Subrack::default()),
    )
    .unwrap();
    let mut l = Layout::default();
    p.add(id(2), "Grid", Design::new(&l)).unwrap();
    p.derive(id(3), "Tall", Kind::Variant).unwrap();
    l.bins[2].bin.height = 5;
    p.commit(Design::new(&l)).unwrap();
    assert_eq!(
        p.live(&id(2)).unwrap().design,
        Design::new(&Layout::default())
    );
    p.derive(id(4), "Fork", Kind::Fork).unwrap();
    let fork = p.current().design.clone();
    p.activate(&id(3)).unwrap();
    p.commit(Design::new(&Layout::default())).unwrap();
    p.activate(&id(4)).unwrap();
    for removed in [true, false] {
        p.trash(&id(3), removed).unwrap();
        p = Project::parse(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(p.current().design, fork);
    }
}
