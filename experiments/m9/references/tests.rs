use super::*;

fn changed(edit: Edit) -> Plate {
    Plate { edit, ..BASE }
}

fn vertical(x: f64, y: f64) -> Line {
    Line {
        x,
        y,
        low: 0.0,
        high: 6.0,
    }
}

// Deliberately unsafe controls on the same small, valid fixture tables.
fn first_at(output: &Output, old: Line) -> Option<usize> {
    output.edges.iter().position(|e| e.line.matches(old))
}

fn nearest_midpoint(output: &Output, old: Line) -> usize {
    let distance = |line: Line| {
        let dx = line.x - old.x;
        let dy = line.y - old.y;
        let dz = (line.low + line.high - old.low - old.high) / 2.0;
        dx * dx + dy * dy + dz * dz
    };
    output
        .edges
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| distance(a.line).total_cmp(&distance(b.line)))
        .unwrap()
        .0
}

#[test]
fn width_edit_follows_c_even_when_the_ordinal_now_names_b() {
    let old = vertical(80.0, 50.0);
    let slot = first_at(&BASE.build(), old).unwrap();
    let wide = Plate {
        width: 100.0,
        ..BASE
    };
    let mut output = wide.build();
    output.edges.reverse();
    assert_eq!(output.edges[slot].line, vertical(100.0, 0.0)); // B
    assert_eq!(first_at(&output, old), None);
    let selected = output.resolve(BASE.key(C)).unwrap();
    assert_eq!(output.edges[selected].line, vertical(100.0, 50.0));

    for (plate, x) in [(BASE, 80.0), (wide, 100.0)] {
        let source = Design { plate, ..INITIAL };
        let expected = [vertical(0.0, 0.0), vertical(x, 50.0)];
        assert_eq!(source.replay(false), Ok(expected));
        assert_eq!(source.replay(true), Ok(expected));
    }
}

#[test]
fn nearest_retargets_deleted_c_and_breaks_split_ties_by_enumeration() {
    let old = vertical(80.0, 50.0);
    let gone = changed(Edit::RemoveCorner).build();
    assert_eq!(
        gone.edges[nearest_midpoint(&gone, old)].line,
        vertical(80.0, 0.0)
    );
    assert_eq!(gone.resolve(BASE.key(C)), Err(MissingEdge));

    let mut split = changed(Edit::Notch).build();
    for z in [0.0, 4.0] {
        assert_eq!(split.edges[nearest_midpoint(&split, old)].line.low, z);
        assert_eq!(split.resolve(BASE.key(C)), Err(Split));
        assert!(split.resolve(BASE.key(A)).is_ok());
        split.edges.reverse();
    }
}

#[test]
fn same_full_support_can_hide_a_merge_duplicate_or_suppression() {
    let old = vertical(80.0, 50.0);
    for (edit, why) in [
        (Edit::Refill, Merged),
        (Edit::Duplicate, Ambiguous(2)),
        (Edit::Suppress, Suppressed),
    ] {
        let plate = changed(edit);
        let mut output = plate.build();
        for _ in 0..2 {
            let first = first_at(&output, old).unwrap();
            assert_eq!(output.edges[first].line, old);
            assert_eq!(output.resolve(BASE.key(C)), Err(why));
            output.edges.reverse();
        }
    }
    let merged = changed(Edit::Refill).build();
    assert_eq!(merged.edges.iter().filter(|e| e.line == old).count(), 1);
    assert_eq!(
        merged.edges[first_at(&merged, old).unwrap()].parents.len(),
        3
    );
}

#[test]
fn a_full_match_cannot_mask_another_descendant_or_missing_history() {
    let mut output = BASE.build();
    let c = output.resolve(BASE.key(C)).unwrap();
    let mut fragment = output.edges[c].clone();
    fragment.line.high = 1.0;
    output.edges.push(fragment);
    assert_eq!(output.resolve(BASE.key(C)), Err(Ambiguous(2)));
    output.edges.last_mut().unwrap().parents.clear();
    assert_eq!(output.resolve(BASE.key(C)), Err(Unverified));
    output.edges.remove(c);
    output.edges.last_mut().unwrap().parents.push(Outside(C));
    assert_eq!(output.resolve(BASE.key(C)), Err(WrongSupport));
}

#[test]
fn same_coordinates_and_role_do_not_authorize_replacement() {
    let owner = BASE.producer;
    for (producer, why) in [
        (Producer { pocket: 9, ..owner }, MissingProducer),
        (
            Producer {
                profile: 9,
                ..owner
            },
            Replaced,
        ),
        (
            Producer {
                incarnation: 2,
                ..owner
            },
            Replaced,
        ),
    ] {
        let plate = Plate { producer, ..BASE };
        let output = plate.build();
        assert!(first_at(&output, vertical(80.0, 50.0)).is_some());
        assert_eq!(output.resolve(BASE.key(C)), Err(why));
        // Updating just one consumer cannot silently carry the other over.
        let partial = Design {
            plate,
            fillet: plate.key(A),
            ..INITIAL
        };
        assert_eq!(partial.replay(true), Err(("chamfer", why)));
        let repaired = Design {
            chamfer: plate.key(C),
            ..partial
        };
        assert_eq!(repaired.replay(true), INITIAL.replay(false));
    }
}

const LIVE: Ticket = Ticket {
    epoch: 5,
    request: 12,
    revision: 3,
};

fn scene(plate: Plate) -> Scene {
    Scene {
        ticket: LIVE,
        output: plate.build(),
        triangles: vec![Some(1), Some(2), None, Some(0)],
    }
}

#[test]
fn picks_expire_with_the_scene_even_if_old_preview_is_still_visible() {
    let old = scene(BASE);
    assert_eq!(old.pick(LIVE, LIVE, 1), Ok(BASE.key(C)));
    for current in [
        Ticket {
            epoch: LIVE.epoch + 1,
            ..LIVE
        },
        Ticket {
            request: LIVE.request + 1,
            ..LIVE
        },
        Ticket {
            revision: LIVE.revision + 1,
            ..LIVE
        },
    ] {
        assert_eq!(old.pick(current, LIVE, 1), Err(StalePick));
        let mut next = scene(BASE);
        next.ticket = current;
        next.triangles.swap(0, 1);
        assert_eq!(next.pick(current, LIVE, 1), Err(StalePick));
        assert_eq!(next.pick(current, current, 1), Ok(BASE.key(B)));
    }
}

#[test]
fn a_live_hit_still_needs_a_verified_join_and_a_unique_replayable_rule() {
    let mut broken = scene(BASE);
    broken.triangles.push(Some(99));
    for index in [2, 4, usize::MAX] {
        assert_eq!(broken.pick(LIVE, LIVE, index), Err(BadJoin));
    }
    for (edit, why) in [
        (Edit::Duplicate, Ambiguous(2)),
        (Edit::Notch, Split),
        (Edit::Refill, Merged),
        (Edit::Suppress, Suppressed),
    ] {
        assert_eq!(scene(changed(edit)).pick(LIVE, LIVE, 1), Err(why));
    }
}

#[test]
fn cancel_then_reselect_b_commit_undo_and_replay_from_source() {
    let initial = Accepted {
        revision: LIVE.revision,
        design: INITIAL,
    };
    let mut accepted = initial;
    let draft = Design {
        plate: changed(Edit::Notch),
        ..INITIAL
    };
    assert_eq!(accepted.apply(3, draft), Err(("chamfer", Split)));
    assert_eq!(accepted, initial);

    let mut preview = scene(draft.plate);
    {
        let reselect = |triangle| Design {
            chamfer: preview.pick(LIVE, LIVE, triangle).unwrap(),
            ..draft
        };
        assert_eq!(accepted.apply(3, reselect(3)), Err(("chamfer", ReusedEdge)));
        let proposal = reselect(0);
        assert_eq!(proposal.replay(true).unwrap()[1], vertical(80.0, 0.0));
        // Cancel: discard the staged proposal and retire its request.
    }
    assert_eq!(accepted, initial);

    let current = Ticket {
        request: LIVE.request + 1,
        ..LIVE
    };
    assert_eq!(preview.pick(current, LIVE, 0), Err(StalePick));
    preview.ticket = current;
    let confirmed = Design {
        chamfer: preview.pick(current, current, 0).unwrap(),
        ..draft
    };
    let before = accepted.apply(3, confirmed).unwrap();
    assert_eq!(before, INITIAL);
    assert_eq!(accepted.revision, 4);
    assert_eq!(accepted.design.chamfer, BASE.key(B));
    assert_eq!(accepted.design.plate.edit, Edit::Notch);
    let saved = accepted.design;
    assert_eq!(
        saved.replay(true),
        Ok([vertical(0.0, 0.0), vertical(80.0, 0.0)])
    );
    assert_eq!(accepted.apply(4, before), Ok(saved)); // undo both changes
    assert_eq!(
        accepted,
        Accepted {
            revision: 5,
            design: INITIAL
        }
    );
    assert_eq!(
        accepted.design.replay(true).unwrap()[1],
        vertical(80.0, 50.0)
    );
    assert_eq!(accepted.apply(3, saved), Err(("batch", StaleCommand)));
    assert_eq!(accepted.apply(5, saved), Ok(INITIAL)); // replay the same edit
    assert_eq!(accepted.design.replay(false), saved.replay(true));
}

#[test]
fn support_tolerance_is_fixed_and_bad_numbers_fail_closed() {
    let mut output = BASE.build();
    let c = output.resolve(BASE.key(C)).unwrap();
    output.edges[c].line.x += EPS_MM / 2.0;
    assert_eq!(output.resolve(BASE.key(C)), Ok(c));
    output.edges[c].line.x += EPS_MM;
    assert_eq!(output.resolve(BASE.key(C)), Err(WrongSupport));
    output.edges[c].line.x = f64::NAN;
    assert_eq!(output.resolve(BASE.key(A)), Err(InvalidGeometry));
    for width in [f64::INFINITY, f64::NAN, 0.0, 1001.0] {
        let output = Plate { width, ..BASE }.build();
        assert_eq!(output.resolve(BASE.key(C)), Err(InvalidGeometry));
    }
}

#[test]
fn reject_excess_work_without_truncating_the_candidate_table() {
    let mut output = BASE.build();
    let filler = Edge {
        line: vertical(1.0, 1.0),
        parents: vec![Parent::Filler; MAX_PARENTS],
    };
    output.edges.resize(MAX_EDGES, filler.clone());
    assert!(output.resolve(BASE.key(C)).is_ok());
    output.edges.push(filler);
    assert_eq!(output.resolve(BASE.key(C)), Err(Limit));
    output.edges.pop();
    output
        .edges
        .last_mut()
        .unwrap()
        .parents
        .push(Parent::Filler);
    assert_eq!(output.resolve(BASE.key(C)), Err(Limit));

    let mut accepted = Accepted {
        revision: u64::MAX,
        design: INITIAL,
    };
    let before = accepted;
    let wide = Design {
        plate: Plate {
            width: 100.0,
            ..BASE
        },
        ..INITIAL
    };
    assert_eq!(accepted.apply(u64::MAX, wide), Err(("batch", Limit)));
    assert_eq!(accepted, before);
}
