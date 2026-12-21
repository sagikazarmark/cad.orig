use super::*;
fn stock(dims: &[[i64; 3]]) -> Stock {
    Stock {
        source: "a".repeat(64),
        coupon: false,
        parts: dims
            .iter()
            .enumerate()
            .map(|(i, &size)| Part {
                occurrence: format!("o{i}"),
                definition: format!("d{i}"),
                geometry: "b".repeat(64),
                instance: i,
                size,
                low: [-3., 1., -2.],
                high: [15., 13., 3.],
                basis: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
                restricted: false,
            })
            .collect(),
    }
}
#[test]
fn feasibility_oracle_and_conservation() {
    let s = stock(&[
        [126000, 84000, 6250],
        [41500, 83500, 24800],
        [83500, 41500, 24800],
        [41500, 41500, 24800],
        [41500, 41500, 24800],
    ]);
    let mut p = Plan::seed(&s, "source".into(), 1);
    for (c, [x, y]) in p.copies.iter_mut().zip([
        [0, 0],
        [131000, 0],
        [0, 89000],
        [88500, 89000],
        [135000, 89000],
    ]) {
        c.xy = [5000 + x, 5000 + y];
        c.plate = Some(1);
    }
    p.profile.bed = [186500, 140500, 256000];
    p.profile.name = "Custom".into();
    p.profile.printable = [0, 0, 186500, 140500];
    assert!(p.errors(&s, None).is_empty());
    p.profile = Profile::default();
    p.arrange(&s, None).unwrap();
    let saved = p.clone();
    assert_eq!(p.plates, [1]);
    assert!(p.errors(&s, None).is_empty());
    p.copies.reverse();
    p.arrange(&s, None).unwrap();
    p.copies.reverse();
    assert_eq!(p, saved);
    p.duplicate(4).unwrap();
    assert!(!p.errors(&s, None).is_empty());
    p = saved.clone();
    p.copies[4].xy = p.copies[3].xy;
    assert!(!p.errors(&s, None).is_empty());
    p = saved.clone();
    p.copies.pop();
    assert!(!p.errors(&s, None).is_empty());
    p = saved;
    p.copies[1].id = 1;
    assert!(p.check().is_err());
}
#[test]
fn bounds_obstacles_and_partial() {
    let s = stock(&[
        [130000, 130000, 1],
        [130000, 130000, 1],
        [420000, 2000, 8500],
        [1000, 1000, 256001],
    ]);
    let mut p = Plan::seed(&s, "source".into(), 1);
    p.arrange(&s, None).unwrap();
    assert_eq!(p.plates, [1, 2]);
    assert_eq!(p.errors(&s, None).len(), 2);
    assert!(p.errors(&s, Some(1)).is_empty());
    p.copies[0].locked = true;
    let pinned = p.copies[0].clone();
    p.profile.keepouts.push([88000, 88000, 10000, 10000]);
    p.arrange(&s, None).unwrap();
    assert_eq!(p.copies[0], pinned);
    assert!(!p.errors(&s, Some(1)).is_empty());
    assert_eq!(ticks(80.00001, true), Some(80001));
    assert_eq!(ticks(80.00001, false), Some(80000));
    for n in [1001, 1003, 252005, 1024001] {
        assert_eq!(ticks(mm(n), false), Some(n));
        assert_eq!(ticks(mm(n), true), Some(n));
    }
    assert!(ticks(f64::NAN, true).is_none());
    p.profile.gap = i64::MAX;
    assert!(p.arrange(&s, None).is_err());
}
#[test]
fn current_plate_preserves_others_and_rejects_insufficient_gaps() {
    let s = stock(&[[10000; 3]; 3]);
    let mut p = Plan::seed(&s, "source".into(), 1);
    let other = p.add_plate().unwrap();
    p.copies[1].plate = Some(other);
    p.copies[1].xy = [11000, 11000];
    p.copies[0].plate = Some(1);
    p.copies[0].xy = [5000; 2];
    p.copies[0].locked = true;
    let saved = p.copies.clone();
    p.arrange(&s, Some(1)).unwrap();
    assert_eq!(p.copies[..2], saved[..2]);
    assert_eq!(p.copies[2].plate, Some(1));
    assert!(p.errors(&s, None).is_empty());
    p.copies[2].xy = [19999, 5000];
    assert!(!p.errors(&s, None).is_empty());
    assert!(p.errors(&s, Some(other)).is_empty());
    p.copies[2].xy[0] += 1;
    assert!(p.errors(&s, None).is_empty());
    p.profile.keepouts.push([20000, 5000, 100, 100]);
    assert!(!p.errors(&s, None).is_empty());
    p.arrange(&s, Some(1)).unwrap();
    assert!(p.errors(&s, None).is_empty());
    p.copies[2].xy = [-1, 5000];
    assert!(!p.errors(&s, None).is_empty());
}
#[test]
fn asymmetric_turn_and_source_review() {
    let mut s = stock(&[[18000, 12000, 5000]]);
    let mut p = Plan::seed(&s, "source".into(), 1);
    p.profile = Profile::rectangular("Custom", [22000, 28000, 5000]);
    p.arrange(&s, None).unwrap();
    assert_eq!(p.copies[0].turn, 1);
    assert_eq!(
        s.parts[0].matrix(&p.copies[0]),
        [0., 1., 0., -1., 0., 0., 0., 0., 1., 18., 8., 2.]
    );
    let mut locked = p.clone();
    locked.copies[0].turn = 0;
    locked.copies[0].allowed = 1;
    locked.arrange(&s, None).unwrap();
    assert!(locked.copies[0].plate.is_none());
    assert!(!p.matches(&s, "source", 3)); // A -> B -> A
    s.parts[0].definition = "renumbered".into();
    p.reconcile(&s, 3).unwrap();
    assert_eq!(p.copies[0].plate, Some(1));
    s.parts[0].geometry = "c".repeat(64);
    assert!(!p.errors(&s, None).is_empty());
    p.reconcile(&s, 4).unwrap();
    assert_eq!(p.copies[0].plate, None);
}
