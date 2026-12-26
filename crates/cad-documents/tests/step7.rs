use cad_assembly::reference::Reference;
use cad_documents::{assembly::v2::Document, validate};
use parameters::{Design, Parameters};
use serde_json::json;
use sha2::{Digest, Sha256};

fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

fn sample() -> Design {
    serde_json::from_str(include_str!("../../../examples/reference.json")).unwrap()
}

#[test]
fn embedded_source_and_manual_frame_round_trip() {
    let d = sample();
    let document = Document::migrate(&d).unwrap();
    assert_eq!(document, d);
    let doc = parameters::decode::<Document>(&d.parameters).unwrap();
    let r = parameters::decode::<Reference>(&doc.definitions[0].component.parameters).unwrap();
    assert_eq!(r.step, Reference::default().step);
    assert_eq!(r.sha256, digest(&r.step));
    let worlds = doc.resolve().unwrap();
    // On z = 9 + x/4, the upward normal is (-1,0,4)/sqrt(17).
    // The entire wedge is then rotated 90 degrees about Z and translated.
    let s = 17_f64.sqrt();
    for (got, expected) in [
        (worlds[1].translation(), [12., 24., 15.]),
        (worlds[1].vector([0., 0., 1.]), [0., -1. / s, 4. / s]),
    ] {
        for (a, b) in got.into_iter().zip(expected) {
            assert!((a - b).abs() < 1e-12);
        }
    }
}

#[test]
fn invalid_reference_fails_at_its_field() {
    let base = "/definitions/0/component/parameters";
    for (path, value) in [
        (format!("{base}/sha256"), json!("0".repeat(64))),
        (format!("{base}/translation/1"), json!(-1000.01)),
        (format!("{base}/rotation/2"), json!(360.01)),
        ("/definitions/0/reference".into(), json!(false)),
    ] {
        let mut d = sample();
        *d.parameters.pointer_mut(&path).unwrap() = value;
        assert!(
            validate(&d).iter().any(|e| !e.warning && e.path == path),
            "{path}"
        );
    }
    let mut d = sample();
    let p = d
        .parameters
        .pointer_mut(base)
        .unwrap()
        .as_object_mut()
        .unwrap();
    p.remove("step");
    assert_eq!(validate(&d)[0].path, format!("{base}/step"));
    let mut r = Reference::default();
    r.step.push('\n');
    assert_eq!(r.validate()[0].path, "/sha256");
    r = Reference::import(r.step);
    r.rotation[2] = f64::NAN;
    r.translation[0] = f64::INFINITY;
    assert_eq!(r.validate().len(), 2);
}

#[cfg(feature = "kernel")]
mod kernel {
    use super::*;
    use cad_documents::generate;
    use cad_kit::Quality;
    use cadrum::{DVec3 as V, Solid};

    #[test]
    fn cold_replay_keeps_reference_out_of_manufacturing() -> anyhow::Result<()> {
        let preview = generate(&sample(), 1, Quality::Preview, || 0.).unwrap();
        assert_eq!(preview.scene.bodies().len(), 2);
        let saved = serde_json::from_slice(&preview.export("json", None)?)?;
        let job = generate(&saved, 2, Quality::Manufacturing, || 0.).unwrap();
        let wedge = &job.assembly.parts[0];
        assert!(wedge.reference);
        assert!((wedge.solid.volume() - 24800. / 3.).abs() < 1e-6);
        assert!(!wedge.solid.contains(V::new(19., 11., 2.)));
        assert!(wedge.solid.contains(V::new(19., -11., 2.)));
        for ext in ["step", "3mf", "glb", "stl", "zip"] {
            assert!(job.export(ext, Some("fixture")).is_err());
        }
        for ext in ["stl", "3mf"] {
            assert!(job.export(ext, None)? == job.export(ext, Some("washer"))?);
        }
        let step = job.export("step", None)?;
        let solids = Solid::read_step(&mut step.as_slice(), Default::default())?;
        assert_eq!(solids.len(), 1);
        let center = V::new(12., 24., 15.) + V::new(0., -1., 4.).normalize();
        assert!(solids[0].center().distance(center) < 1e-6);
        let manifest: serde_json::Value = serde_json::from_slice(&job.export("manifest", None)?)?;
        let build = manifest["export"]["build"].as_array().unwrap();
        assert_eq!(build.len(), 1);
        assert_eq!(build[0]["part"], "washer");
        let glb = job.export("glb", None)?;
        let len = u32::from_le_bytes(glb[12..16].try_into()?) as usize;
        let gltf: serde_json::Value = serde_json::from_slice(&glb[20..20 + len])?;
        // The ring spans [6,18] mm in X. The fixture extends past both ends.
        let pos = &gltf["accessors"][0];
        for (bound, x) in [("min", 6.), ("max", 18.)] {
            assert!((pos[bound][0].as_f64().unwrap() * 1000. - x).abs() < 0.025);
        }
        Ok(())
    }
}
