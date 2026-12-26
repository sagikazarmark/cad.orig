use super::*;
use cad_kit::{BuildCache, Job, Quality};
use cadrum::{DVec3 as V, Solid};
use parameters::Rigid;
use preview::{Orientation, Pose, Projection, Scene};
use serde_json::Value;
use std::sync::Arc;

fn build(d: &Design, cache: &mut BuildCache) -> Job {
    crate::generate_cached(d, 1, Quality::Preview, || 0., cache).unwrap()
}

#[test]
fn selection_verification_is_local_to_the_exact_standalone_build() {
    let mut part: Design = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/sketch/mount.json"
    )))
    .unwrap();
    let mut cache = BuildCache::default();
    let plan = cad_solid::Document::open(&part).unwrap().compile().unwrap();
    let first = build(&part, &mut cache);
    assert_eq!(first.manifest["selection_source"], plan.source);
    let pick = json!({"id":"pick", "label":"Corner","suppressed":false,"op":{"selection":{
        "target":part.parameters["root"],"reference":{"lineage":plan.selectable["pocket"].lineage,"member":{"edge":"a"}}
    }}});
    part.parameters["history"]
        .as_array_mut()
        .unwrap()
        .push(pick);
    let selected = build(&part, &mut cache);
    assert_ne!(selected.manifest["selection_source"], plan.source);
    assert_eq!(first.scene.encode(), selected.scene.encode());
    let mut doc = Document::snapshot(part).unwrap();
    let assembly = build(&Design::new(&doc), &mut cache);
    assert!(assembly.manifest.get("selection_source").is_none());
    assert_eq!(assembly.manifest["cache"]["solid_builds"], 1);
    assert_eq!(
        build(&Design::new(&doc), &mut cache).manifest["cache"]["solid_hits"],
        1
    );
    let member = "/history/4/op/selection/reference/member/edge";
    *doc.definitions[0]
        .component
        .parameters
        .pointer_mut(member)
        .unwrap() = json!("c");
    let changed = build(&Design::new(&doc), &mut cache);
    assert_eq!(changed.manifest["cache"]["solid_builds"], 1);
    assert_eq!(assembly.scene.encode(), changed.scene.encode());
    *doc.definitions[0]
        .component
        .parameters
        .pointer_mut(member)
        .unwrap() = json!("ab");
    assert!(
        crate::generate_cached(&Design::new(&doc), 1, Quality::Preview, || 0., &mut cache).is_err()
    );
}

#[test]
fn inactive_profile_changes_invalidate_assembly_validation() {
    let mut part: Design = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/sketch/mount.json"
    )))
    .unwrap();
    part.parameters["root"]["id"] = json!("plate");
    let mut doc = Document::snapshot(part).unwrap();
    let mut cache = BuildCache::default();
    let first = build(&Design::new(&doc), &mut cache);
    assert_eq!(first.manifest["cache"]["solid_builds"], 1);
    let y = &mut doc.definitions[0].component.parameters["parameters"][4];
    assert_eq!(y["id"], "y");
    y["expr"]["literal"]["value"] = json!(19.);
    let changed = Design::new(&doc);
    let hot = build(&changed, &mut cache);
    assert_eq!(hot.manifest["cache"]["solid_builds"], 1);
    let cold = build(&changed, &mut BuildCache::default());
    assert_eq!(hot.scene.encode(), cold.scene.encode());
    assert_eq!(
        build(&changed, &mut cache).manifest["cache"]["solid_hits"],
        1
    );
}

#[test]
fn part_snapshot_cache_is_local_to_shape_and_export_matches_cold() {
    let part = Design::new(&cad_solid::Document::default());
    let mut doc = Document::snapshot(part.clone()).unwrap();
    let mut second = doc.instances[0].clone();
    second.id = "second".into();
    second.translation[0] = 20.;
    doc.instances.push(second);
    let mut cache = BuildCache::default();
    let first = build(&Design::new(&doc), &mut cache);
    assert_eq!(first.manifest["cache"]["solid_builds"], 1);
    doc.instances[1].rotation[2] = 90.;
    doc.definitions[0].component.parameters["parameters"][0]["label"] = json!("Renamed");
    let moved = build(&Design::new(&doc), &mut cache);
    assert_eq!(moved.manifest["cache"]["solid_hits"], 1);
    let mut other = part.clone();
    other.parameters["parameters"][0]["expr"]["literal"]["value"] = json!(12.);
    let d = Design::new(&doc.replaced("body", other).unwrap());
    let hot = build(&d, &mut cache);
    let cold = build(&d, &mut BuildCache::default());
    assert_eq!(hot.manifest["cache"]["solid_builds"], 1);
    assert_eq!(hot.scene.encode(), cold.scene.encode());
    assert!(hot.export("stl", None).unwrap() == cold.export("stl", None).unwrap());
    assert_eq!(
        doc.definitions[0].component.parameters["parameters"][0]["label"],
        "Renamed"
    );
    assert_eq!(part.parameters["parameters"][0]["label"], "Side");
}

#[test]
fn legacy_job_preserves_config_and_matches_migrated_job() -> anyhow::Result<()> {
    let mut legacy = Design::new(&crate::assembly::Document::default());
    legacy.parameters["instances"][0]["rotation"] = json!(-315.125);
    let current = Document::migrate(&legacy).unwrap();
    let mut cache = BuildCache::default();
    let before = build(&legacy, &mut cache);
    let after = build(&current, &mut cache);
    assert_eq!(before.design, legacy);
    assert_eq!(after.design, current);
    assert_eq!(after.manifest["cache"]["solid_builds"], 0);
    assert_eq!(before.manifest["instances"], after.manifest["instances"]);
    assert_eq!(before.scene.encode(), after.scene.encode());
    for ext in ["stl", "3mf", "glb"] {
        assert!(
            before.export(ext, None)? == after.export(ext, None)?,
            "{ext}"
        );
    }
    Ok(())
}

#[test]
fn rotated_assembly_matches_scene_picking_and_exports() -> anyhow::Result<()> {
    let mut doc = sample(ATTACHED);
    let mut cache = BuildCache::default();
    build(&Design::new(&doc), &mut cache);
    let plate = &mut doc.definitions[0].component.parameters;
    plate["spacing"] = json!(52.);
    plate["thickness"] = json!(5.);
    let flat = build(&Design::new(&doc), &mut cache);
    assert_eq!(flat.manifest["cache"]["solid_builds"], 1);
    doc.instances[0].translation = [10., 20., 30.];
    doc.instances[0].rotation = [-270., 360., -270.];
    doc.instances[3].translation = [100., 20., 30.];
    doc.instances[3].rotation = [90., 0., 90.];
    let design = Design::new(&doc);
    let job = build(&design, &mut cache);
    assert_eq!(job.manifest["cache"]["solid_builds"], 0);
    assert_eq!(job.manifest["cache"]["mesh_hits"], 3);
    assert_eq!(job.manifest["configuration"], json!(design));
    assert_eq!(
        job.manifest["instances"][0]["pose"]["rotation"],
        json!([-270., 360., -270.])
    );

    // Independent analytic transform (x,y,z) -> (10+z,20+x,30+y).
    // The reference is deliberately far away and still expands preview bounds.
    let scene = Scene::decode(&job.scene.encode()).unwrap();
    assert_eq!(scene.bounds(), [[10., -16., 15.], [106., 56., 45.]]);
    assert_eq!(job.manifest["bounds"], json!(scene.bounds()));
    assert!(Arc::ptr_eq(
        &scene.bodies()[1].mesh,
        &scene.bodies()[2].mesh
    ));
    let cam = Pose::oriented(Orientation::Side).view(&scene, 1., Projection::Orthographic);
    let pick = |y: f32, z: f32| {
        let u = 0.5 + (y - cam.center[1]) / cam.height;
        let v = 0.5 - (z - cam.center[2]) / cam.height;
        let hit = scene.pick(&cam, u, v);
        assert_eq!(hit, scene.pick_linear(&cam, u, v));
        hit
    };
    let step = job.export("step", None)?;
    let solids = Solid::read_step(&mut step.as_slice(), Default::default())?;
    assert_eq!(solids.len(), 3);
    let plate = solids.iter().find(|s| s.volume() > 1000.).unwrap();
    // Checking only centres and hole axes would miss a flipped notch.
    assert!(!plate.contains(V::new(12., 52., 42.)));
    assert!(plate.contains(V::new(12., -12., 42.)));
    assert!(pick(52., 42.).is_none());
    assert_eq!(pick(-12., 42.).unwrap().instance.0, 0);
    for (i, y) in [(1, -6.), (2, 46.)] {
        let pose = &job.manifest["instances"][i]["pose"];
        near(
            serde_json::from_value(pose["translation"].clone())?,
            [15., y, 30.],
        );
        let rot =
            Rigid::from_xyz([0.; 3], serde_json::from_value(pose["rotation"].clone())?).unwrap();
        near(rot.vector([0., 0., 1.]), [1., 0., 0.]);
        assert!(pick(y as f32, 30.).is_none());
        let hit = pick(y as f32, 34.).unwrap();
        assert_eq!(hit.instance.0 as usize, i);
        assert!((hit.position[0] - 17.).abs() < 1e-4);
        assert!(!plate.contains(V::new(12., y, 30.)));
        assert!(plate.contains(V::new(12., y, 34.)));
        let washer = solids
            .iter()
            .find(|s| s.center().distance(V::new(16., y, 30.)) < 1e-6)
            .unwrap();
        assert!(washer.contains(V::new(16., y, 34.)));
        assert!(!washer.contains(V::new(16., y, 30.)));
    }
    check_glb(&job.export("glb", None)?)?;
    for ext in ["3mf", "stl"] {
        assert!(
            job.export(ext, None)? == flat.export(ext, None)?,
            "{ext} changed after rotation"
        );
    }
    let manifest: Value = serde_json::from_slice(&job.export("manifest", None)?)?;
    let items = manifest["export"]["build"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0]["part"], "plate");
    for item in &items[1..] {
        assert_eq!(item["part"], "spacer");
        assert_eq!(item["objectid"], 2);
        let matrix = item["transform"].as_array().unwrap();
        assert_eq!(matrix[..9], [1., 0., 0., 0., 1., 0., 0., 0., 1.]);
        assert_eq!(matrix[11], 0.);
    }
    Ok(())
}

fn check_glb(bytes: &[u8]) -> anyhow::Result<()> {
    let len = u32::from_le_bytes(bytes[12..16].try_into()?) as usize;
    let doc: Value = serde_json::from_slice(&bytes[20..20 + len])?;
    let pos = &doc["accessors"][0];
    assert_eq!(pos["min"], json!([0.010, 0.015, -0.056]));
    assert_eq!(pos["max"], json!([0.017, 0.045, 0.016]));
    let view = &doc["bufferViews"][pos["bufferView"].as_u64().unwrap() as usize];
    let start = 28 + len + view["byteOffset"].as_u64().unwrap_or(0) as usize;
    let size = view["byteLength"].as_u64().unwrap() as usize;
    let mut rims = [0; 2];
    for vertex in bytes[start..start + size].as_chunks::<12>().0 {
        let [x, z, neg_y] = std::array::from_fn(|i| {
            f32::from_le_bytes(vertex[4 * i..4 * i + 4].try_into().unwrap()) * 1000.
        });
        if (x - 17.).abs() < 1e-4 {
            let side = usize::from(-neg_y > 20.);
            let radius = (-neg_y - [-6., 46.][side]).hypot(z - 30.);
            assert!((radius - 6.).abs() < 1e-4 || (radius - 2.7).abs() < 1e-4);
            rims[side] += 1;
        }
    }
    assert!(rims.into_iter().all(|n| n > 8));
    Ok(())
}

#[test]
fn chain_resolves_before_kernel_even_near_gimbal_lock() {
    let mut doc = sample(CHAIN);
    doc.instances[0].rotation = [-33., 89.999999999, 112.];
    let poses = doc.resolve().unwrap();
    let mut cache = BuildCache::default();
    let job = build(&Design::new(&doc), &mut cache);
    for (instance, world) in job.assembly.instances.iter().zip(poses) {
        let p = [32., 12., 2.];
        near(instance.pose.point(p.into()).to_array(), world.point(p));
    }
    doc.instances[1].attachment.as_mut().unwrap().parent = "missing".into();
    let errors = crate::generate_cached(&Design::new(&doc), 2, Quality::Preview, || 0., &mut cache)
        .err()
        .unwrap();
    assert_eq!(errors[0].path, "/instances/1/attachment/parent");
}
