use super::*;
use serde_json::json;

#[cfg(feature = "kernel")]
#[test]
fn reuse_and_contact_controls() {
    use cad_kit::{Quality, interference::Finding};
    let mut cache = Default::default();
    let mut job =
        |d: &Design| crate::generate_cached(d, 1, Quality::Preview, || 0., &mut cache).unwrap();
    let mut rack = Subrack::default();
    let cold = job(&Design::new(&rack));
    let pairs = cold.interference();
    assert!(
        pairs
            .pairs
            .iter()
            .all(|p| !matches!(p.finding, Finding::Overlap { .. }))
    );
    for pair in [[0, 3], [0, 4], [1, 4], [4, 5]] {
        assert_eq!(
            pairs
                .pairs
                .iter()
                .find(|p| p.instances == pair)
                .unwrap()
                .finding,
            Finding::Contact
        );
    }
    rack.bays[1].slot += 1;
    let warm = job(&Design::new(&rack));
    assert_eq!(warm.manifest["cache"]["solid_builds"], 0);
    assert_eq!(warm.manifest["cache"]["mesh_hits"], 8);
    let mut fork = rack.layout().unwrap().document;
    fork.instances[6].translation = [0.; 3];
    let bad = job(&Design::new(&fork));
    assert!(
        bad.interference()
            .pairs
            .iter()
            .any(|p| p.instances == [3, 6] && matches!(p.finding, Finding::Overlap { .. }))
    );
    rack.fit.channel_dmm = 29;
    assert_eq!(
        job(&Design::new(&rack)).manifest["cache"]["solid_builds"],
        2
    );
    rack.frame = Frame::Printed4U;
    let taller = job(&Design::new(&rack));
    assert_eq!(taller.manifest["cache"]["solid_builds"], 2);
    assert_eq!(
        taller.manifest["bounds"],
        json!([[0., -2., -34.], [420., 150., 143.]])
    );
}

fn point(doc: &Document, id: &str) -> [f64; 3] {
    doc.resolve().unwrap()[doc.instances.iter().position(|o| o.id == id).unwrap()].translation()
}

#[test]
fn identity_reuse_and_transforms() {
    let mut rack = Subrack::default();
    let layout = rack.layout().unwrap();
    assert_eq!(layout, rack.layout().unwrap());
    assert_eq!(layout.report.allocations[0].interval_mm, [0, 25]);
    assert_eq!(layout.report.allocations[1].interval_mm, [25, 55]);
    let doc = layout.document;
    assert_eq!(point(&doc, "a-guide"), [7.5, 0., 0.]);
    assert_eq!(point(&doc, "b-guide"), [32.5, 0., 0.]);
    assert_eq!(doc.definitions.len(), 8);
    rack.bays[1].slot += 1;
    let moved = rack.layout().unwrap().document;
    assert_eq!(moved.definitions, doc.definitions);
    for o in &doc.instances {
        let mut p = point(&doc, &o.id);
        if o.id.starts_with("b-") {
            p[0] += 5.;
        }
        assert_eq!(point(&moved, &o.id), p);
    }
    rack.bays[1].label = "renamed".into();
    rack.bays.reverse();
    assert_eq!(point(&rack.layout().unwrap().document, "b-guide")[0], 37.5);
    rack.bays.reverse();
    rack.swap_pack(0, 1);
    let mut fork = rack.layout().unwrap().document;
    assert_eq!(point(&fork, "b-guide")[0], 7.5);
    assert_eq!(point(&fork, "a-guide")[0], 37.5);
    for id in ["a-device", "b-device"] {
        let find = |d: &Document| d.instances.iter().find(|o| o.id == id).unwrap().clone();
        assert_eq!(find(&doc).attachment, find(&fork).attachment);
        assert_eq!(find(&doc).definition, find(&fork).definition);
    }
    fork.instances[0].rotation = [0., 0., 90.];
    let [x, y, z] = point(&fork, "a-device");
    assert!((x + 5.).abs() + (y - 42.5).abs() + (z - 5.).abs() < 1e-8);
    let design = Design::new(&fork);
    assert_eq!(crate::assembly::v2::migrate(&design).unwrap(), design);
    let mut c = rack.bays[0].clone();
    c.id = "c".into();
    c.slot = 42;
    rack.bays.push(c);
    assert_eq!(rack.layout().unwrap().document.definitions.len(), 8);
    rack.bays[2].slots += 1;
    assert_eq!(rack.layout().unwrap().document.definitions.len(), 9);
    rack.bays[2].slots -= 1;
    assert_eq!(rack.layout().unwrap().document.definitions.len(), 8);
}

#[test]
fn bounds() {
    let mut r = Subrack::default();
    for (field, v) in [
        ("slot", json!(-1)),
        ("slot", json!(6.5)),
        ("slot", json!(79)),
        ("slot", json!(4)),
        ("slots", json!(5)),
        ("slots", json!(0)),
        ("slots", json!(i32::MAX)),
        ("id", json!("a")),
        ("retention", json!("P")),
    ] {
        let mut d = Design::new(&r);
        d.parameters["bays"][1][field] = v;
        assert!(materialize(&d).is_err(), "{field}");
    }
    r.bays[1].slot = 78;
    assert_eq!(
        r.layout().unwrap().report.allocations[1].interval_mm,
        [390, 420]
    );
    r.bays[0].slot = 37;
    r.bays[1].slot = 42;
    let a = r.layout().unwrap().report.allocations;
    assert_eq!(a[0].interval_mm[1], 210);
    assert_eq!(a[1].interval_mm[0], 210);
    r.bays[0].slots = 3;
    r.bays[0].device = Device::Slim12;
    r.layout().unwrap();
    r.bays[0].retention = Retention::Q;
    assert!(r.layout().unwrap_err()[0].message.contains("25"));
    r.bays[0].slots = 5;
    assert!(r.layout().unwrap_err()[0].message.contains("unavailable"));
    r.bays[0].slots = 2;
    r.bays[0].device = Device::Empty;
    r.bays[0].retention = Retention::S;
    assert!(r.layout().is_err());
    r.bays[0].retention = Retention::Filler;
    assert_eq!(r.layout().unwrap().report.allocations[0].guide_x_mm, None);
}

#[test]
fn inclusive_limits_and_stack() {
    let mut r = Subrack::default();
    for (frame, height) in [(Frame::Reinforced3U, 132.5), (Frame::Printed4U, 177.)] {
        r.frame = frame;
        let l = r.layout().unwrap();
        assert_eq!(l.report.stack_mm.iter().sum::<f64>(), height);
        assert_eq!(l.report.stack_mm[1], 120.);
        assert_eq!(point(&l.document, "a-deck"), [7.5, 0., 0.]);
    }
    r.bays = (0..10)
        .map(|i| Bay {
            id: i.to_string(),
            label: i.to_string(),
            slots: 5,
            slot: i * 5,
            device: Device::Standard20,
            retention: Retention::S,
        })
        .collect();
    assert!(
        r.layout().unwrap_err()[0]
            .message
            .contains("33 occurrences")
    );
    r.bays[9].device = Device::Empty;
    assert_eq!(r.layout().unwrap().document.instances.len(), 32);
    for (i, b) in r.bays.iter_mut().enumerate() {
        b.slots = i as i32 + 3;
        b.device = Device::Empty;
    }
    r.swap_pack(0, 0);
    r.bays[0].device = Device::Slim12;
    r.bays[2].device = Device::Standard20;
    assert_eq!(r.layout().unwrap().document.definitions.len(), 16);
    r.bays[3].device = Device::Wide26;
    assert!(
        r.layout().unwrap_err()[0]
            .message
            .contains("16 definitions")
    );
}
