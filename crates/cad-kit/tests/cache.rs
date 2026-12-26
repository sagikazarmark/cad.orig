use anyhow::Result;
use cad_kit::{Assembly, Build, BuildCache, Job, Part, Pose, Quality, features::ring};
use cadrum::{DVec3 as V, Solid};
use parameters::{Design, Parameters};
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, schemars::JsonSchema)]
struct Collar {
    extra_height: u32,
    moved: bool,
    invalid_color: bool,
}

impl Parameters for Collar {
    const ID: &str = "collar";
    const NAME: &str = "Collar";
    const DESCRIPTION: &str = "";
}

impl Build for Collar {
    fn build(&self) -> Result<Assembly> {
        self.build_cached(&mut BuildCache::default())
    }

    fn build_cached(&self, cache: &mut BuildCache) -> Result<Assembly> {
        let height = 3. + self.extra_height as f64;
        let mut part = cache.part(format!("collar:v1:{height}"), || {
            Ok(Part::new("ring", "Ring", ring(12., 4., height)?, [0.5; 3]))
        })?;
        if self.invalid_color {
            part.color[0] = 2.; // fail in Scene::new, after meshing
        }
        let mut assembly = Assembly::default();
        let mut pose = Pose::default();
        if self.moved {
            part.name = "Moved ring".into();
            part.id = "moved".into();
            pose.rotation = [90., 0., 0.];
            pose.translation = [10., 20., 30.];
        }
        let index = assembly.add(part);
        assembly.place(index, pose);
        Ok(assembly)
    }
}

fn generate(cache: &mut BuildCache, design: &Design, revision: u32, quality: Quality) -> Job {
    let job = Job::generate_cached::<Collar>(design, revision, quality, || 0., cache).unwrap();
    for (index, part) in job.assembly.parts.iter().enumerate() {
        assert_eq!(
            job.manifest["parts"][index]["volume_mm3"],
            part.solid.volume()
        );
    }
    job
}

fn probe(solid: &Solid, height: f64, pose: Pose) {
    let volume = std::f64::consts::PI * (36. - 4.) * height;
    assert!((solid.volume() - volume).abs() < 1e-6);
    assert!(solid.center().distance(pose.point(V::Z * height / 2.)) < 1e-6);
    for (r, inside) in [(1.99, false), (2.01, true), (5.99, true), (6.01, false)] {
        assert_eq!(solid.contains(pose.point(V::new(r, 0., 1.))), inside);
    }
}

#[test]
fn builders_without_a_manufacturing_policy_cannot_grant_one_through_metadata() {
    let mut job = generate(
        &mut BuildCache::default(),
        &Design::new(&Collar::default()),
        1,
        Quality::Preview,
    );
    assert!(job.manufacturing().is_err());
    job.manifest["prototype_parts"] = serde_json::json!(["ring"]);
    assert!(job.manufacturing().is_err());
    assert!(job.export("prototype", None).is_err());
}

#[test]
fn return_to_a_and_move_without_rebuilding() {
    let mut cache = BuildCache::default();
    let a = Design::new(&Collar::default());
    let b = Design::new(&Collar {
        extra_height: 2,
        ..Default::default()
    });
    let first = generate(&mut cache, &a, 1, Quality::Preview);
    let other = generate(&mut cache, &b, 2, Quality::Preview);
    assert_eq!(other.manifest["cache"]["solid_misses"], 1);
    assert_eq!(other.manifest["cache"]["mesh_misses"], 1);
    probe(&other.assembly.parts[0].solid, 5., Pose::default());

    let moved = Design::new(&Collar {
        moved: true,
        ..Default::default()
    });
    for (rev, design) in [(3, &a), (4, &moved), (5, &a)] {
        let cached = generate(&mut cache, design, rev, Quality::Preview);
        let cold = Job::generate::<Collar>(design, rev, Quality::Preview, || 0.).unwrap();
        let stats = &cached.manifest["cache"];
        assert_eq!(stats["entries"], 2);
        assert_eq!(stats["solid_hits"], 1);
        assert_eq!(stats["solid_builds"], 0);
        assert_eq!(stats["mesh_hits"], 1);
        assert_eq!(stats["mesh_misses"], 0);
        assert_eq!(cold.manifest["cache"]["solid_builds"], 1);
        assert_eq!(cached.manifest["parts"], cold.manifest["parts"]);
        assert_eq!(cached.scene.bodies()[0].mesh.revision, rev);
        assert_eq!(cached.scene.encode(), cold.scene.encode());
        let solid = &cached.assembly.parts[0].solid;
        probe(solid, 3., Pose::default());
        // Live jobs must not alias OCCT topology, even on a hit.
        let original = &first.assembly.parts[0].solid;
        assert_ne!(original.id(), solid.id());
        for face in solid.iter_face() {
            assert!(original.iter_face().all(|other| other.id() != face.id()));
        }
    }
}

#[test]
fn quality_is_separate_and_export_uses_exact_geometry() -> Result<()> {
    let mut cache = BuildCache::default();
    let design = Design::new(&Collar {
        moved: true,
        ..Default::default()
    });
    let mut counts = Vec::new();
    for quality in [
        Quality::Interactive,
        Quality::Preview,
        Quality::Manufacturing,
    ] {
        let job = generate(&mut cache, &design, 1, quality);
        let stats = &job.manifest["cache"];
        assert_eq!(stats["solid_builds"], usize::from(counts.is_empty()));
        assert_eq!(stats["mesh_misses"], 1);
        assert_eq!(stats["mesh_entries"], counts.len() + 1);
        assert!(stats["mesh_bytes"].as_u64().unwrap() > 0);
        counts.push(job.scene.bodies()[0].mesh.triangles.len());
    }
    assert!(counts[0] < counts[1] && counts[1] < counts[2]);
    let preview = generate(&mut cache, &design, 2, Quality::Interactive);
    assert_eq!(preview.manifest["cache"]["mesh_hits"], 1);
    assert_eq!(preview.scene.bodies()[0].mesh.triangles.len(), counts[0]);
    drop(cache);

    let fresh = Job::generate::<Collar>(&design, 3, Quality::Manufacturing, || 0.).unwrap();
    let stl = preview.export("stl", None)?;
    assert_eq!(stl.len(), 84 + 50 * counts[2]);
    assert_eq!(stl, fresh.export("stl", None)?);
    for id in [None, Some("moved")] {
        let step = preview.export("step", id)?;
        let solids = Solid::read_step(&mut step.as_slice(), Default::default())?;
        assert_eq!(solids.len(), 1);
        let pose = if id.is_none() {
            preview.assembly.instances[0].pose
        } else {
            Pose::default()
        };
        probe(&solids[0], 3., pose);
    }
    Ok(())
}

#[test]
fn failed_job_does_not_publish_pending_entries() {
    let mut cache = BuildCache::default();
    let a = Design::new(&Collar::default());
    generate(&mut cache, &a, 1, Quality::Preview);
    let mut b = Collar {
        extra_height: 1,
        invalid_color: true,
        ..Default::default()
    };
    let result =
        Job::generate_cached::<Collar>(&Design::new(&b), 2, Quality::Preview, || 0., &mut cache);
    assert_eq!(result.err().unwrap()[0].code, "geometry.build");
    let again = generate(&mut cache, &a, 3, Quality::Preview);
    assert_eq!(again.manifest["cache"]["entries"], 1);
    assert_eq!(again.manifest["cache"]["mesh_hits"], 1);
    b.invalid_color = false;
    let retry = generate(&mut cache, &Design::new(&b), 4, Quality::Preview);
    assert_eq!(retry.manifest["cache"]["solid_builds"], 1);
    assert_eq!(retry.manifest["cache"]["mesh_misses"], 1);
}
