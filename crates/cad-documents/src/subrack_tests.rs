use generators::subrack::{Frame, Subrack};
use parameters::Design;
use serde_json::json;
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
