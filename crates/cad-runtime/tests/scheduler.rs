use cad_runtime::*;
use parameters::{Design, Diagnostic};
use preview::{InstanceId, Scene};
use serde_json::json;
use std::{rc::Rc, sync::Arc};

fn design(model: &str, width: f64) -> Option<Design> {
    Some(Design {
        format_version: 1,
        model: model.into(),
        model_version: 2,
        parameters: json!({"width":width, "holes":[{"through":true}]}),
    })
}

fn run(s: &mut Scheduler, mock: &mut Mock, time: u64) -> Option<Artifact<Vec<u8>>> {
    let c = s.poll(time).unwrap();
    assert!(s.poll(time).is_none());
    s.receive(c.ticket, || mock.execute(c))
}

fn ready() -> (Scheduler, Mock) {
    let mut s = Scheduler::default();
    let mut mock = Mock::default();
    s.generate(design("box", 0.3), 0);
    run(&mut s, &mut mock, 0);
    run(&mut s, &mut mock, 0);
    assert!(s.can_export());
    assert_eq!(s.accepted(), Some(1));
    assert_eq!(s.wake_at(), None);
    (s, mock)
}

#[test]
fn retained_ticket_distinguishes_exports_restarts_and_stale_previews() {
    let (mut s, mut mock) = ready();
    let build = s.build_ticket().unwrap();
    assert!(s.export(ExportFormat::Step, None));
    assert!(s.build_ticket().is_none());
    let export = run(&mut s, &mut mock, 1).unwrap();
    assert_ne!(export.ticket, build);
    assert_eq!(s.build_ticket(), Some(build));
    s.set_draft(true);
    assert_eq!(s.build_ticket(), Some(build));
    assert!(!s.can_export());
    s.fault(build.epoch, FailureKind::Worker, "failed".into());
    assert!(s.preview().is_some() && s.build_ticket().is_none());
    s.set_draft(false);
    s.restart(2);
    assert!(s.build_ticket().is_none());
    run(&mut s, &mut mock, 2);
    run(&mut s, &mut mock, 2);
    assert_ne!(s.build_ticket().unwrap(), build);
    s.commit(design("box", 0.3).unwrap(), 3);
    assert!(s.preview().is_some() && s.build_ticket().is_none());
}

#[test]
fn identical_reopen_drops_fallback_and_late_success_after_rejection() {
    let (mut s, mut mock) = ready();
    let same = design("box", 0.3).unwrap();
    s.open(same.clone(), 1);
    let old = s.poll(1).unwrap();
    s.open(same.clone(), 2);
    s.open(same, 3);
    assert!(s.preview().is_none() && s.manifest().is_null());
    s.receive::<()>(old.ticket, || panic!("obsolete"));
    let current = s.poll(4).unwrap();
    s.receive::<()>(current.ticket, || Ok(Output::ModelingError(vec![])));
    s.receive(current.ticket, || mock.execute(current));
    assert!(!s.can_export() && s.preview().is_none());
    assert_eq!(s.failure(), Some(FailureKind::Modeling));
}

#[test]
fn committed_choice_skips_typing_delay_but_cannot_overtake_a_flight() {
    let (mut scheduler, mut backend) = ready();
    scheduler.generate(design("box", 1.), 10);
    assert!(scheduler.poll(11).is_none());
    scheduler.commit(design("box", 2.).unwrap(), 12);
    let first = scheduler.poll(12).unwrap();
    scheduler.commit(design("box", 3.).unwrap(), 13);
    assert!(scheduler.poll(13).is_none());
    scheduler.receive::<()>(first.ticket, || panic!("obsolete"));
    run(&mut scheduler, &mut backend, 14);
    assert_eq!(scheduler.accepted(), Some(4));
    assert_eq!(
        scheduler.manifest()["configuration"]["parameters"]["width"],
        3.
    );
}

#[test]
fn manufacturing_replies_after_a_b_a_are_discarded() {
    let (mut scheduler, mut mock) = ready();
    for (ext, name) in [
        (ExportFormat::Stock, "stock.json"),
        (ExportFormat::Interference, "interference.json"),
        (ExportFormat::Plate, "plate.3mf"),
        (ExportFormat::Plates, "plates.zip"),
    ] {
        let payload = matches!(ext, ExportFormat::Plate | ExportFormat::Plates)
            .then(|| "private55".to_string());
        assert!(scheduler.export(ext, payload.clone()));
        let old = scheduler.poll(10).unwrap();
        scheduler.commit(design("box", 1.).unwrap(), 11);
        scheduler.commit(design("box", 0.3).unwrap(), 12);
        assert!(
            scheduler
                .receive::<()>(old.ticket, || panic!("stale"))
                .is_none()
        );
        run(&mut scheduler, &mut mock, 13);
        assert!(scheduler.export(ext, payload));
        let a = run(&mut scheduler, &mut mock, 14).unwrap();
        assert_eq!(a.filename, name);
    }
}

#[test]
fn closing_measurement_discards_only_pending_stock() {
    let (mut scheduler, mut mock) = ready();
    assert!(scheduler.export(ExportFormat::Stock, None));
    scheduler.cancel_stock();
    assert!(scheduler.can_export());
    assert!(scheduler.export(ExportFormat::Stock, None));
    let old = scheduler.poll(10).unwrap();
    scheduler.cancel_stock();
    assert!(!scheduler.can_export());
    assert!(
        scheduler
            .receive::<()>(old.ticket, || panic!("cancelled stock"))
            .is_none()
    );
    assert_eq!(scheduler.accepted(), Some(1));
    for ext in [
        ExportFormat::Stock,
        ExportFormat::Interference,
        ExportFormat::Plate,
        ExportFormat::Plates,
    ] {
        assert!(scheduler.export(ext, None));
        let cmd = scheduler.poll(11).unwrap();
        if ext != ExportFormat::Stock {
            scheduler.cancel_stock();
        }
        assert!(
            scheduler
                .receive::<()>(old.ticket, || panic!("duplicate stock"))
                .is_none()
        );
        assert!(
            scheduler
                .receive(cmd.ticket, || mock.execute(cmd))
                .is_some()
        );
    }
}

#[test]
fn cancel_draft_never_revives_an_interrupted_download_or_rebuilds() {
    let (mut scheduler, _) = ready();
    assert!(scheduler.export(ExportFormat::Step, None));
    let stale = scheduler.poll(50).unwrap();
    scheduler.set_draft(true);
    assert!(!scheduler.can_export());
    scheduler.set_draft(false);
    assert!(
        scheduler
            .receive::<()>(stale.ticket, || panic!("stale export"))
            .is_none()
    );
    assert!(scheduler.can_export());
    assert!(scheduler.poll(500).is_none());
    assert_eq!(scheduler.accepted(), Some(1));
}

#[test]
fn edits_while_starting_only_send_the_latest_after_debounce() {
    let mut s = Scheduler::default();
    s.generate(design("box", 0.3), 0);
    let start = s.poll(0).unwrap();
    assert_eq!(start.operation, Operation::Start);
    for i in 1..=100 {
        s.generate(design("bracket", i as f64), i);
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
            "kind":"build", "design":design("bracket", 100.)
        })
    );
    assert!(!s.export(ExportFormat::Step, None));
}

#[test]
fn busy_build_coalesces_and_stale_error_cannot_abort_current_work() {
    let (mut s, mut mock) = ready();
    let previous = s.preview().unwrap();
    s.generate(design("box", 0.2), 1);
    let slow = s.poll(151).unwrap();
    s.generate(design("bracket", 0.3), 160);
    s.generate(design("bracket", 0.4), 180);
    assert!(s.poll(1000).is_none());
    assert_eq!(s.wake_at(), Some(151 + TIMEOUT_MS));
    s.receive::<()>(slow.ticket, || Err("obsolete build failed".into()));
    assert!(!s.failed());
    assert!(!s.can_export());
    assert!(Rc::ptr_eq(&previous, &s.preview().unwrap()));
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
    assert_eq!(s.accepted(), Some(4));
    assert_eq!(s.manifest()["configuration"], json!(design("bracket", 0.4)));
    assert!(s.can_export());
}

#[test]
fn incomplete_design_never_starts_or_replays_a_build() {
    let mut s = Scheduler::default();
    let mut mock = Mock::default();
    s.generate(None, 0);
    assert!(s.poll(0).is_none());
    assert_eq!(s.epoch(), 0);
    s.generate(design("box", 5.), 1);
    run(&mut s, &mut mock, 1);
    run(&mut s, &mut mock, 1);
    assert_eq!(s.accepted(), Some(2));
    s.generate(None, 2);
    s.restart(3);
    run(&mut s, &mut mock, 3);
    assert!(s.poll(500).is_none());
    assert_eq!(s.failure(), Some(FailureKind::InvalidParameters));
    assert_eq!(s.accepted(), Some(2));
    assert!(!s.can_export());
}

#[test]
fn invalid_input_clears_pending_and_supersedes_active_even_after_revert() {
    let (mut s, mut mock) = ready();
    s.generate(design("bracket", 1.), 1);
    let build = s.poll(151).unwrap();
    s.generate(design("bracket", 0.), 160);
    for rev in 4..=10 {
        s.generate(None, 161);
        assert_eq!(s.revision(), rev);
        assert_eq!(s.failure(), Some(FailureKind::InvalidParameters));
        assert!(s.status().contains("Invalid"));
        assert!(!s.can_export());
    }
    s.receive(build.ticket, || mock.execute(build));
    assert!(s.poll(400).is_none());
    assert!(s.wake_at().is_none());
    assert_eq!(s.accepted(), Some(1));
    assert!(!s.export(ExportFormat::Glb, None));
    s.generate(design("box", 0.3), 401);
    assert!(!s.can_export());
    run(&mut s, &mut mock, 551);
    assert!(s.can_export());
}

#[test]
fn no_stale_download_before_or_after_dispatch() {
    let (mut s, mut mock) = ready();
    assert!(s.export(ExportFormat::Step, Some("wedge".into())));
    s.generate(design("bracket", 0.), 1);
    assert!(s.poll(1).is_none());
    run(&mut s, &mut mock, 151);
    assert!(s.export(ExportFormat::Step, Some("wedge".into())));
    let export = s.poll(152).unwrap();
    assert!(!s.export(ExportFormat::Stl, None));
    s.generate(design("bracket", 0.7), 153);
    assert!(s.poll(350).is_none());
    let delayed = mock.execute(export.clone());
    assert!(s.receive(export.ticket, || delayed).is_none());
    run(&mut s, &mut mock, 350);
    for (ext, suffix) in [
        (ExportFormat::Step, "step"),
        (ExportFormat::Stl, "stl"),
        (ExportFormat::Glb, "glb"),
        (ExportFormat::ThreeMf, "3mf"),
        (ExportFormat::Zip, "zip"),
        (ExportFormat::Manifest, "manifest.json"),
    ] {
        assert!(s.export(ext, None));
        let current = s.poll(351).unwrap();
        assert_eq!(json!(current)["ext"], ext.extension());
        s.receive::<()>(export.ticket, || panic!("late artifact"));
        let a = s.receive(current.ticket, || mock.execute(current)).unwrap();
        assert_eq!(a.filename, format!("bracket-r3.{suffix}"));
        assert_eq!(a.bytes, ext.extension().as_bytes());
        assert!(s.can_export());
    }
}

#[test]
fn same_revision_duplicate_export_and_wrong_format() {
    let (mut s, mut mock) = ready();
    s.export(ExportFormat::Stl, None);
    let first = run(&mut s, &mut mock, 1).unwrap();
    s.export(ExportFormat::Stl, None);
    let second = s.poll(2).unwrap();
    assert_ne!(first.ticket.request, second.ticket.request);
    s.receive::<()>(first.ticket, || panic!("duplicate"));
    let a = s.receive(second.ticket, || {
        Ok(Output::Artifact {
            ext: ExportFormat::Step,
            part: None,
            bytes: vec![1],
        })
    });
    assert!(a.is_none());
    assert!(s.failed());
    assert!(!s.can_export());
    assert!(s.preview().is_some());
}

#[test]
fn part_exports_require_a_matching_target() {
    let (mut s, mut mock) = ready();
    assert!(!s.export(ExportFormat::Step, Some("missing".into())));
    assert!(s.export(ExportFormat::Step, Some("wedge".into())));
    let file = run(&mut s, &mut mock, 1).unwrap();
    assert_eq!(file.filename, "box-wedge-r1.step");
    assert!(s.export(ExportFormat::Step, Some("wedge".into())));
    let next = s.poll(2).unwrap();
    assert_eq!(json!(next)["part"], "wedge");
    assert!(
        s.receive(next.ticket, || Ok(Output::Artifact {
            ext: ExportFormat::Step,
            part: None,
            bytes: vec![1],
        }))
        .is_none()
    );
    assert_eq!(s.failure(), Some(FailureKind::Serialization));
}

#[test]
fn timeout_during_start_build_or_export_requires_explicit_retry() {
    for count in 0..=2 {
        let mut s = Scheduler::default();
        let mut mock = Mock::default();
        s.generate(design("box", 0.3), 0);
        for _ in 0..count {
            run(&mut s, &mut mock, 0);
        }
        if count == 2 {
            assert!(s.export(ExportFormat::Glb, None));
        }
        let old = s.poll(0).unwrap();
        let timeout = if count == 2 {
            EXPORT_TIMEOUT_MS
        } else {
            TIMEOUT_MS
        };
        s.generate(design("bracket", 0.5), 1);
        assert!(s.poll(timeout - 1).is_none());
        assert!(!s.failed());
        assert!(s.poll(timeout).is_none());
        assert!(s.status().contains("timeout"));
        assert!(!s.can_export());
        assert_eq!(s.wake_at(), None);
        s.generate(design("bracket", 0.6), timeout);
        assert!(s.poll(2 * timeout).is_none());
        assert_eq!(s.preview().is_some(), count == 2);
        s.restart(2 * timeout);
        let new = s.poll(2 * timeout).unwrap();
        assert!(new.ticket.epoch > old.ticket.epoch);
        s.fault(
            old.ticket.epoch,
            FailureKind::Trap,
            "old worker trap".into(),
        );
        s.receive::<()>(old.ticket, || panic!("late completion"));
        assert_eq!(s.active(), Some(&new));
        s.receive(new.ticket, || mock.execute(new));
        run(&mut s, &mut mock, 2 * timeout);
        assert_eq!(s.manifest()["configuration"], json!(design("bracket", 0.6)));
        assert!(s.can_export());
    }
}

#[test]
fn rejected_build_can_be_corrected_in_place_but_traps_require_new_worker() {
    let (mut s, mut mock) = ready();
    s.generate(design("box", 0.1), 1);
    let active = s.poll(151).unwrap();
    s.receive::<()>(active.ticket, || {
        Ok(Output::ModelingError(vec![Diagnostic::error(
            "/width",
            "boolean",
            "boolean failed",
        )]))
    });
    assert_eq!(s.failure(), Some(FailureKind::Modeling));
    assert_eq!(s.diagnostics()[0].path, "/width");
    assert!(s.status().contains("boolean failed"));
    assert!(!s.failed() && !s.can_export());
    assert!(s.poll(5000).is_none());
    assert_eq!(s.accepted(), Some(1));
    s.generate(design("box", 0.2), 5000);
    assert!(s.diagnostics().is_empty());
    run(&mut s, &mut mock, 5150);
    assert!(s.can_export());
    assert_eq!(s.epoch(), active.ticket.epoch);
    s.generate(design("bracket", 0.25), 6000);
    let old = s.poll(6150).unwrap();
    s.generate(design("bracket", 0.35), 6200);
    s.fault(old.ticket.epoch, FailureKind::Trap, "trap".into());
    assert_eq!(s.failure(), Some(FailureKind::Trap));
    assert!(s.poll(7000).is_none());
    s.restart(7000);
    run(&mut s, &mut mock, 7000);
    run(&mut s, &mut mock, 7000);
    assert_eq!(
        s.manifest()["configuration"],
        json!(design("bracket", 0.35))
    );
}

#[test]
fn last_good_survives_malformed_and_failed_builds_and_retry() {
    let (mut s, mut mock) = ready();
    let good = s.preview().unwrap();
    let manifest = s.manifest().clone();
    for case in 0..8 {
        s.generate(design("bracket", 0.75), 1);
        let build = s.poll(151).unwrap();
        s.receive::<()>(build.ticket, || {
            let Output::Preview {
                scene,
                mut manifest,
            } = mock.execute(build)?
            else {
                unreachable!()
            };
            let mut bodies = scene.bodies().to_vec();
            match case {
                0 => return Err("boolean failed".into()),
                1 => Arc::make_mut(&mut bodies[0].mesh).revision -= 1,
                2 => Arc::make_mut(&mut bodies[0].mesh).faces.clear(),
                3 => manifest["configuration"]["model"] = json!("foreign"),
                4 => manifest["instances"][0]["part"] = json!(1),
                5 => manifest["revision"] = json!(1),
                6 => bodies.clear(),
                _ => return Ok(Output::Ready),
            }
            Ok(Output::Preview {
                scene: Scene::new(bodies)?,
                manifest,
            })
        });
        assert!(s.failed());
        assert!(Rc::ptr_eq(&good, &s.preview().unwrap()));
        assert_eq!(s.manifest(), &manifest);
        assert!(s.status().contains("last valid build 1"));
        s.restart(151);
        run(&mut s, &mut mock, 151);
        assert!(!s.can_export());
    }
    run(&mut s, &mut mock, 151);
    assert!(s.can_export());
    assert_eq!(s.manifest()["configuration"]["model"], "bracket");
}

#[test]
fn all_scene_instances_belong_to_one_revision() {
    for stale_second in [false, true] {
        let (mut s, mut mock) = ready();
        s.generate(design("assembly", 4.), 1);
        let build = s.poll(151).unwrap();
        s.receive::<()>(build.ticket, || {
            let Output::Preview {
                scene,
                mut manifest,
            } = mock.execute(build)?
            else {
                unreachable!()
            };
            let mut bodies = scene.bodies().to_vec();
            let mut copy = bodies[0].clone();
            copy.instance = InstanceId(1);
            copy.translation[0] = 100.;
            if stale_second {
                Arc::make_mut(&mut copy.mesh).revision -= 1;
            }
            bodies.push(copy);
            manifest["instances"] = json!([{"part":0},{"part":0}]);
            Ok(Output::Preview {
                scene: Scene::decode(&Scene::new(bodies)?.encode())?,
                manifest,
            })
        });
        if stale_second {
            assert_eq!(s.failure(), Some(FailureKind::Serialization));
            assert_eq!(s.accepted(), Some(1));
        } else {
            assert_eq!(s.accepted(), Some(2));
            let scene = s.preview().unwrap();
            assert!(Arc::ptr_eq(
                &scene.bodies()[0].mesh,
                &scene.bodies()[1].mesh
            ));
        }
    }
}

#[test]
fn restart_during_export_never_replays_download() {
    let (mut s, mut mock) = ready();
    s.export(ExportFormat::Glb, None);
    let export = s.poll(1).unwrap();
    s.restart(2);
    assert!(s.receive(export.ticket, || mock.execute(export)).is_none());
    run(&mut s, &mut mock, 2);
    run(&mut s, &mut mock, 2);
    assert!(s.poll(3).is_none());
    assert_eq!(s.accepted(), Some(2));
    assert!(s.can_export());
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
#[test]
fn threaded_native_build_and_exports() {
    use std::time::Duration;
    let (tx, rx) = native::worker::<native::Native>().unwrap();
    let mut s = Scheduler::default();
    s.generate(
        Some(Design {
            format_version: 1,
            model: "nuc-gauge".into(),
            model_version: 1,
            parameters: json!({"device":"nuc8","clearance":0.60}),
        }),
        0,
    );
    for _ in 0..2 {
        tx.send(s.poll(0).unwrap()).unwrap();
        let (ticket, result) = rx.recv_timeout(Duration::from_secs(15)).unwrap();
        assert!(s.receive(ticket, || result).is_none());
        assert!(s.failure().is_none(), "{}", s.status());
    }
    assert!((s.manifest()["dimensions"][0].as_f64().unwrap() - 126.2).abs() < 0.01);
    for (ext, part) in [
        (ExportFormat::Step, None),
        (ExportFormat::Stl, None),
        (ExportFormat::Glb, None),
        (ExportFormat::ThreeMf, None),
        (ExportFormat::Zip, None),
        (ExportFormat::Manifest, None),
        (ExportFormat::Stock, None),
        (ExportFormat::Step, Some("gauge".into())),
    ] {
        assert!(s.export(ext, part));
        tx.send(s.poll(0).unwrap()).unwrap();
        let (ticket, result) = rx.recv_timeout(Duration::from_secs(15)).unwrap();
        let a = s
            .receive(ticket, || result)
            .unwrap_or_else(|| panic!("{}", s.status()));
        assert_eq!(a.ticket.revision, 1);
        assert!(a.bytes.len() > 84);
        match ext {
            ExportFormat::Interference => unreachable!("the gauge is not an assembly"),
            ExportFormat::Step => assert!(a.bytes.starts_with(b"ISO-10303-21")),
            ExportFormat::Stl => assert!(preview::Packet::binary_stl(&a.bytes).is_ok()),
            ExportFormat::Glb => assert!(a.bytes.starts_with(b"glTF")),
            ExportFormat::ThreeMf
            | ExportFormat::Zip
            | ExportFormat::Prototype
            | ExportFormat::Plate
            | ExportFormat::Plates => {
                assert!(a.bytes.starts_with(b"PK"))
            }
            ExportFormat::Stock => {
                let stock: cad_prepare::Stock = serde_json::from_slice(&a.bytes).unwrap();
                assert_eq!(stock.parts.len(), 1);
                let mut plan = cad_prepare::Plan::seed(&stock, "test".into(), 1);
                plan.arrange(&stock, None).unwrap();
                for (format, plate) in [
                    (ExportFormat::Plate, Some(1u32)),
                    (ExportFormat::Plates, None),
                ] {
                    let request = serde_json::to_string(&(&plan, plate)).unwrap();
                    assert!(s.export(format, Some(request)));
                    tx.send(s.poll(0).unwrap()).unwrap();
                    let (ticket, result) = rx.recv_timeout(Duration::from_secs(15)).unwrap();
                    assert!(
                        s.receive(ticket, || result)
                            .unwrap()
                            .bytes
                            .starts_with(b"PK")
                    );
                }
            }
            ExportFormat::Manifest => {
                let exported: serde_json::Value = serde_json::from_slice(&a.bytes).unwrap();
                assert_eq!(exported["configuration"], s.manifest()["configuration"]);
                assert_eq!(exported["revision"], 1);
                assert_eq!(exported["export"]["build"][0]["part"], "gauge");
            }
        }
    }
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
#[test]
fn native_pair_check_returns_every_pair_for_the_accepted_assembly() {
    let mut backend = native::Native::default();
    let mut s = Scheduler::default();
    let design = cad_documents::catalog()
        .into_iter()
        .find(|spec| spec.id == "assembly")
        .unwrap()
        .defaults;
    s.generate(Some(design.clone()), 0);
    for _ in 0..2 {
        let c = s.poll(0).unwrap();
        s.receive(c.ticket, || backend.execute(c));
    }
    assert!(s.export(ExportFormat::Interference, None));
    let c = s.poll(0).unwrap();
    let file = s.receive(c.ticket, || backend.execute(c)).unwrap();
    assert_eq!(file.filename, "interference.json");
    let pairs = serde_json::from_slice(&file.bytes).unwrap();
    assert_eq!(
        cad_documents::fit::assembly(&design, &pairs),
        cad_documents::fit::Fit::Clear
    );
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
#[test]
fn native_replaces_job_and_rejects_stale_part_requests() {
    let mut backend = native::Native::default();
    let mut s = Scheduler::default();
    let config = cad_documents::catalog()
        .into_iter()
        .find(|spec| spec.id == "enclosure")
        .unwrap()
        .defaults;
    s.generate(Some(config.clone()), 0);
    for _ in 0..2 {
        let c = s.poll(0).unwrap();
        s.receive(c.ticket, || backend.execute(c));
    }
    assert_eq!(s.preview().unwrap().bodies().len(), 2);
    assert!(s.export(ExportFormat::Manifest, Some("lid".into())));
    let export = s.poll(0).unwrap();
    let file = s
        .receive(export.ticket, || backend.execute(export.clone()))
        .unwrap();
    let manifest: serde_json::Value = serde_json::from_slice(&file.bytes).unwrap();
    let printed = manifest["export"]["build"].as_array().unwrap();
    assert_eq!(printed.len(), 1);
    assert_eq!(printed[0]["part"], "lid");

    s.generate(design("unknown", 1.), 1);
    let c = s.poll(151).unwrap();
    s.receive(c.ticket, || backend.execute(c));
    assert_eq!(s.failure(), Some(FailureKind::Modeling));
    assert_eq!(s.diagnostics()[0].path, "/model");
    assert_eq!(s.accepted(), Some(1));
    assert!(!s.can_export());
    assert!(backend.execute(export.clone()).is_err());

    s.generate(Some(config), 200);
    let c = s.poll(350).unwrap();
    s.receive(c.ticket, || backend.execute(c));
    assert_eq!(s.accepted(), Some(3));
    assert!(s.can_export());
    assert!(backend.execute(export).is_err());
}
