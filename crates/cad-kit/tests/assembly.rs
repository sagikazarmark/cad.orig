use cad_kit::{Assembly, Build, Job, Part, Pose, Quality};
use cadrum::{DVec3 as V, Solid};
use parameters::{Design, Parameters};
use preview::{Orientation, Projection, Scene};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Default, Serialize, Deserialize, schemars::JsonSchema)]
struct Example {}
impl Parameters for Example {
    const ID: &str = "test";
    const NAME: &str = "Test";
    const DESCRIPTION: &str = "";
}
impl Build for Example {
    fn build(&self) -> anyhow::Result<Assembly> {
        let mut a = Assembly::default();
        let i = a.add(Part::new(
            "plate",
            "Plate",
            Solid::cube(V::ZERO, V::new(4., 2., 1.)),
            [0.2; 3],
        ));
        for x in [0., 10.] {
            a.place(
                i,
                Pose {
                    rotation: [0., 0., 90.],
                    translation: [x, 0., 0.],
                },
            );
        }
        a.place(i, Pose::at(20., 0., 0.));
        Ok(a)
    }
}
#[test]
fn placed_bounds_pick_and_sharing() {
    let d = Design::new(&Example {});
    let j = Job::generate::<Example>(&d, 9, Quality::Preview, || 0.).unwrap();
    // Three occurrences, one uncached definition.
    let stats = &j.manifest["cache"];
    assert_eq!(stats["solid_misses"], 1);
    assert_eq!(stats["solid_builds"], 1);
    assert_eq!(stats["mesh_misses"], 1);
    assert_eq!(stats["entries"], 0);
    assert_eq!(stats["mesh_bytes"], 0);
    let scene = Scene::decode(&j.scene.encode()).unwrap();
    let b = scene.bodies();
    assert!(Arc::ptr_eq(&b[0].mesh, &b[1].mesh));
    assert!(Arc::ptr_eq(&b[0].mesh, &b[2].mesh));
    assert_ne!(b[0].rotation, b[2].rotation);
    let legacy = preview::Packet::decode(&b[0].encode_legacy_packet()).unwrap();
    assert_eq!(legacy.bounds[0], [-2., 0., 0.]);
    assert!(legacy.bounds[1][0].abs() < 1e-6);
    assert_eq!(legacy.bounds[1][1..], [4., 1.]);
    assert_eq!(legacy.encode(), b[1].encode_legacy_packet());
    assert_eq!(b[2].mesh.encode(), b[2].encode_legacy_packet());
    let t = b[0].tessellation.unwrap();
    assert_eq!((t.linear, t.angular, t.relative_linear), (0.1, 0.3, false));
    assert_eq!(scene.bounds(), [[-2., 0., 0.], [24., 4., 1.]]);
    let cam = preview::Pose::oriented(Orientation::Top).view(&scene, 1., Projection::Orthographic);
    for (i, x) in [-1., 9., 22.].into_iter().enumerate() {
        let h = scene.pick(&cam, 0.5 + (x - 11.) / cam.height, 0.5).unwrap();
        assert_eq!(h.instance.0 as usize, i);
        assert_eq!(h.revision, 9);
    }
    let pose = Pose {
        rotation: [90., 0., 90.],
        translation: [7., 1., 2.],
    };
    let solid = pose.apply(j.assembly.parts[0].solid.clone());
    assert!(solid.contains(pose.point(V::new(2., 1., 0.5))));
}
