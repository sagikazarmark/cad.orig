use super::*;
use crate::LayoutRecipe;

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
