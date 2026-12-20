use cad_runtime::*;
use preview::Packet;
use serde_json::json;
use std::sync::Arc;

fn run(s: &mut Scheduler, mock: &mut Mock, time: u64) -> Option<Artifact<Vec<u8>>> {
    let c = s.poll(time).unwrap();
    assert!(s.poll(time).is_none());
    s.receive(c.ticket, || mock.execute(c))
}

fn ready() -> (Scheduler, Mock) {
    let mut s = Scheduler::default();
    let mut mock = Mock::default();
    s.generate("nuc7", "0.30", 0);
    run(&mut s, &mut mock, 0);
    run(&mut s, &mut mock, 0);
    assert!(s.can_export());
    assert_eq!(s.preview().unwrap().revision, 1);
    assert_eq!(s.wake_at(), None);
    (s, mock)
}

#[test]
fn edits_while_starting_only_send_the_latest_after_debounce() {
    let mut s = Scheduler::default();
    s.generate("nuc7", "0.30", 0);
    let start = s.poll(0).unwrap();
    assert_eq!(start.operation, Operation::Start);
    for i in 1..=100 {
        s.generate("nuc8", &format!("{}", i as f64 / 100.), i);
        assert!(s.poll(i).is_none());
    }
    s.receive::<()>(start.ticket, || Ok(Output::Ready));
    assert_eq!(s.wake_at(), Some(250));
    assert!(s.poll(249).is_none());
    let build = s.poll(250).unwrap();
    assert_eq!(
        json!(build),
        json!({
            "epoch":1, "revision":101, "request":2,
            "kind":"build", "model":"nuc8", "gap":"1"
        })
    );
    assert!(!s.export(ExportFormat::Step));
}

#[test]
fn busy_build_coalesces_and_stale_error_cannot_abort_current_work() {
    let (mut s, mut mock) = ready();
    let previous = s.preview().unwrap();
    s.generate("nuc7", ".2", 1);
    let slow = s.poll(151).unwrap();
    s.generate("nuc8", ".3", 160);
    s.generate("nuc8", ".4", 180);
    assert!(s.poll(1000).is_none());
    assert_eq!(s.wake_at(), Some(151 + TIMEOUT_MS));
    s.receive::<()>(slow.ticket, || Err("obsolete build failed".into()));
    assert!(!s.failed());
    assert!(!s.can_export());
    assert!(Arc::ptr_eq(&previous, &s.preview().unwrap()));
    let latest = s.poll(1000).unwrap();
    for bad in [
        slow.ticket,
        Ticket {
            epoch: 0,
            ..latest.ticket
        },
        Ticket {
            revision: 3,
            ..latest.ticket
        },
        Ticket {
            request: 500,
            ..latest.ticket
        },
    ] {
        s.receive::<()>(bad, || panic!("decoded stale payload"));
        assert_eq!(s.active(), Some(&latest));
    }
    s.receive(latest.ticket, || mock.execute(latest));
    assert_eq!(s.preview().unwrap().revision, 4);
    assert_eq!(s.manifest()["inputs"]["gap_mm"], 0.4);
    assert!(s.can_export());
}

#[test]
fn invalid_input_clears_pending_and_supersedes_active_even_after_revert() {
    let (mut s, mut mock) = ready();
    s.generate("nuc8", "1", 1);
    let build = s.poll(151).unwrap();
    s.generate("nuc8", "0", 160);
    for gap in ["", "NaN", "inf", "1.01", "-1", "2mm"] {
        s.generate("nuc8", gap, 161);
        assert!(s.status().contains("Invalid"));
        assert!(!s.can_export());
    }
    s.generate("nuc9", "0", 170);
    s.receive(build.ticket, || mock.execute(build));
    assert!(s.poll(400).is_none());
    assert!(s.wake_at().is_none());
    assert_eq!(s.preview().unwrap().revision, 1);
    assert!(!s.export(ExportFormat::Glb));
    s.generate("nuc7", "0.30", 401);
    assert!(!s.can_export());
    run(&mut s, &mut mock, 551);
    assert!(s.can_export());
}

#[test]
fn no_stale_download_before_or_after_dispatch() {
    let (mut s, mut mock) = ready();
    assert!(s.export(ExportFormat::Step));
    s.generate("nuc8", "0", 1);
    assert!(s.poll(1).is_none());
    run(&mut s, &mut mock, 151);
    assert!(s.export(ExportFormat::Step));
    let export = s.poll(152).unwrap();
    assert!(!s.export(ExportFormat::Stl));
    s.generate("nuc8", ".7", 153);
    assert!(s.poll(350).is_none());
    let delayed = mock.execute(export.clone());
    assert!(s.receive(export.ticket, || delayed).is_none());
    run(&mut s, &mut mock, 350);
    for ext in [ExportFormat::Step, ExportFormat::Stl, ExportFormat::Glb] {
        assert!(s.export(ext));
        let current = s.poll(351).unwrap();
        s.receive::<()>(export.ticket, || panic!("late artifact"));
        let a = s.receive(current.ticket, || mock.execute(current)).unwrap();
        assert_eq!(a.filename, format!("nuc8-r3.{}", ext.extension()));
        assert_eq!(a.bytes, ext.extension().as_bytes());
        assert!(s.can_export());
    }
}

#[test]
fn same_revision_duplicate_export_and_wrong_format() {
    let (mut s, mut mock) = ready();
    s.export(ExportFormat::Stl);
    let first = run(&mut s, &mut mock, 1).unwrap();
    s.export(ExportFormat::Stl);
    let second = s.poll(2).unwrap();
    assert_ne!(first.ticket.request, second.ticket.request);
    s.receive::<()>(first.ticket, || panic!("duplicate"));
    let a = s.receive(second.ticket, || {
        Ok(Output::Artifact {
            ext: ExportFormat::Step,
            bytes: vec![1],
        })
    });
    assert!(a.is_none());
    assert!(s.failed());
    assert!(!s.can_export());
    assert!(s.preview().is_some());
}

#[test]
fn timeout_during_start_build_or_export_requires_explicit_retry() {
    for count in 0..=2 {
        let mut s = Scheduler::default();
        let mut mock = Mock::default();
        s.generate("nuc7", ".3", 0);
        for _ in 0..count {
            run(&mut s, &mut mock, 0);
        }
        if count == 2 {
            assert!(s.export(ExportFormat::Glb));
        }
        let old = s.poll(0).unwrap();
        s.generate("nuc8", ".5", 1);
        assert!(s.poll(TIMEOUT_MS - 1).is_none());
        assert!(!s.failed());
        assert!(s.poll(TIMEOUT_MS).is_none());
        assert!(s.status().contains("timeout"));
        assert!(!s.can_export());
        assert_eq!(s.wake_at(), None);
        s.generate("nuc8", ".6", TIMEOUT_MS);
        assert!(s.poll(2 * TIMEOUT_MS).is_none());
        assert_eq!(s.preview().is_some(), count == 2);
        s.restart(2 * TIMEOUT_MS);
        let new = s.poll(2 * TIMEOUT_MS).unwrap();
        assert!(new.ticket.epoch > old.ticket.epoch);
        s.fault(
            old.ticket.epoch,
            FailureKind::Trap,
            "old worker trap".into(),
        );
        s.receive::<()>(old.ticket, || panic!("late completion"));
        assert_eq!(s.active(), Some(&new));
        s.receive(new.ticket, || mock.execute(new));
        run(&mut s, &mut mock, 2 * TIMEOUT_MS);
        assert_eq!(s.manifest()["inputs"]["gap_mm"], 0.6);
        assert!(s.can_export());
    }
}

#[test]
fn rejected_build_can_be_corrected_in_place_but_traps_require_new_worker() {
    let (mut s, mut mock) = ready();
    s.generate("nuc7", "0.1", 1);
    let active = s.poll(151).unwrap();
    s.receive::<()>(active.ticket, || {
        Ok(Output::ModelingError("boolean failed".into()))
    });
    assert_eq!(s.failure(), Some(FailureKind::Modeling));
    assert!(!s.failed() && !s.can_export());
    assert!(s.poll(5000).is_none());
    assert_eq!(s.preview().unwrap().revision, 1);
    s.generate("nuc7", "0.2", 5000);
    run(&mut s, &mut mock, 5150);
    assert!(s.can_export());
    assert_eq!(s.epoch(), active.ticket.epoch);
    s.generate("nuc8", ".25", 6000);
    let old = s.poll(6150).unwrap();
    s.generate("nuc8", ".35", 6200);
    s.fault(old.ticket.epoch, FailureKind::Trap, "trap".into());
    assert_eq!(s.failure(), Some(FailureKind::Trap));
    assert!(s.poll(7000).is_none());
    s.restart(7000);
    run(&mut s, &mut mock, 7000);
    run(&mut s, &mut mock, 7000);
    assert_eq!(s.manifest()["inputs"]["gap_mm"], 0.35);
}

#[test]
fn last_good_survives_malformed_and_failed_builds_and_retry() {
    let (mut s, mut mock) = ready();
    let good = s.preview().unwrap();
    let manifest = s.manifest().clone();
    for case in 0..4 {
        s.generate("nuc8", "0.75", 1);
        let build = s.poll(151).unwrap();
        let mut packet = Packet::fixed();
        packet.revision = build.ticket.revision;
        s.receive::<()>(build.ticket, || {
            match case {
                0 => return Err("boolean failed".into()),
                1 => packet.revision -= 1,
                2 => packet.faces.clear(),
                _ => return Ok(Output::Ready),
            }
            Ok(Output::Preview {
                packet: Arc::new(packet),
                manifest: json!({}),
            })
        });
        assert!(s.failed());
        assert!(Arc::ptr_eq(&good, &s.preview().unwrap()));
        assert_eq!(s.manifest(), &manifest);
        assert!(s.status().contains("last valid r1"));
        s.restart(151);
        run(&mut s, &mut mock, 151);
        assert!(!s.can_export());
    }
    run(&mut s, &mut mock, 151);
    assert!(s.can_export());
    assert_eq!(s.manifest()["inputs"]["model"], "nuc8");
}

#[test]
fn restart_during_export_never_replays_download() {
    let (mut s, mut mock) = ready();
    s.export(ExportFormat::Glb);
    let export = s.poll(1).unwrap();
    s.restart(2);
    assert!(s.receive(export.ticket, || mock.execute(export)).is_none());
    run(&mut s, &mut mock, 2);
    run(&mut s, &mut mock, 2);
    assert!(s.poll(3).is_none());
    assert_eq!(s.preview().unwrap().revision, 2);
    assert!(s.can_export());
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
#[test]
fn threaded_native_build_and_exports() {
    use std::time::Duration;
    let (tx, rx) = native::worker::<native::Native>().unwrap();
    let mut s = Scheduler::default();
    s.generate("nuc8", "0.60", 0);
    for i in 0usize..5 {
        if i >= 2 {
            assert!(s.export([ExportFormat::Step, ExportFormat::Stl, ExportFormat::Glb][i - 2]));
        }
        tx.send(s.poll(0).unwrap()).unwrap();
        let (ticket, result) = rx.recv_timeout(Duration::from_secs(15)).unwrap();
        let artifact = s.receive(ticket, || result);
        assert!(!s.failed(), "{}", s.status());
        if let Some(a) = artifact {
            assert!(a.bytes.len() > 84);
            match i {
                2 => assert!(a.bytes.starts_with(b"ISO-10303-21")),
                3 => assert!(Packet::binary_stl(&a.bytes).is_ok()),
                4 => assert!(a.bytes.starts_with(b"glTF")),
                _ => unreachable!(),
            }
        } else {
            assert!(i < 2);
        }
    }
    assert!((s.manifest()["dimensions"][0].as_f64().unwrap() - 126.2).abs() < 0.01);
}
