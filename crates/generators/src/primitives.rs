//! The bounded set of components available to layout builders.
use crate::washer::Washer;
use cad_assembly::{Anchored, Anchors, Component, Resolver};
use parameters::{Design, Diagnostic, Parameters, Rigid, Spec};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq)]
pub struct Primitives;

pub type Document = cad_assembly::v2::Document<Primitives>;

#[cfg(feature = "kernel")]
use cad_kit::Build as Registered;
#[cfg(not(feature = "kernel"))]
use parameters::Parameters as Registered;

fn component<T: Anchored + Registered>() -> Component {
    #[cfg(feature = "kernel")]
    {
        Component::buildable::<T>()
    }
    #[cfg(not(feature = "kernel"))]
    {
        Component::of::<T>()
    }
}

static ADD: LazyLock<[Component; 2]> =
    LazyLock::new(|| [component::<Plate>(), component::<Washer>()]);

pub fn components() -> Vec<Spec> {
    ADD.iter().map(|c| c.spec().clone()).collect()
}

#[cfg(feature = "kernel")]
impl cad_assembly::BuildResolver for Primitives {}

impl Resolver for Primitives {
    fn default_document() -> cad_assembly::Document<Self> {
        let mount: Design = serde_json::from_str(include_str!("../../../examples/mount.json"))
            .expect("bundled mounting example");
        parameters::decode(&mount.parameters).expect("mounting example parameters")
    }

    fn lookup(model: &str) -> Option<&'static Component> {
        static INTERNAL: LazyLock<[Component; 3]> = LazyLock::new(|| {
            [
                component::<crate::subrack::Shape>(),
                component::<crate::gridfinity::Bin>(),
                component::<crate::gridfinity::Baseplate>(),
            ]
        });
        ADD.iter()
            .chain(INTERNAL.iter())
            .find(|c| c.spec().id == model)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Plate {
    /// Overall length along X.
    #[schemars(range(min = 36, max = 200), extend("x-unit"="mm", "x-step"=1))]
    width: f64,
    /// Overall depth along Y.
    #[schemars(range(min = 24, max = 120), extend("x-unit"="mm", "x-step"=1))]
    depth: f64,
    #[schemars(range(min = 1, max = 12), extend("x-unit"="mm", "x-step"=0.1))]
    thickness: f64,
    /// Centre distance of the two holes.
    #[schemars(range(min = 12, max = 190), extend("x-unit"="mm", "x-step"=1))]
    spacing: f64,
    /// Through-hole diameter.
    #[schemars(range(min = 2, max = 10), extend("x-unit"="mm", "x-step"=0.1))]
    bore: f64,
}

impl Default for Plate {
    fn default() -> Self {
        Self {
            width: 72.,
            depth: 30.,
            thickness: 4.,
            spacing: 48.,
            bore: 5.4,
        }
    }
}

impl Parameters for Plate {
    const ID: &str = "plate";
    const NAME: &str = "Mounting plate";
    const DESCRIPTION: &str = "Two through holes and an orientation notch at the +X, +Y corner.";

    fn validate(&self) -> Vec<Diagnostic> {
        // Minimum depth 24 and maximum bore 10 also leave 2 mm to the notch.
        if self.spacing + self.bore + 4. > self.width {
            return vec![Diagnostic::error(
                "/spacing",
                "plate.margin",
                "Leave at least 2 mm from each hole to the end of the plate.",
            )];
        }
        vec![]
    }
}

fn frame(name: &str, x: f64, z: f64) -> (String, Rigid) {
    (
        name.into(),
        Rigid::from_xyz([x, 0., z], [0.; 3]).expect("validated dimensions"),
    )
}

impl Anchored for Plate {
    fn anchors(&self) -> Anchors {
        vec![
            frame("left_hole", -self.spacing / 2., self.thickness),
            frame("right_hole", self.spacing / 2., self.thickness),
        ]
    }
}

impl Anchored for Washer {
    fn anchors(&self) -> Anchors {
        vec![
            frame("bottom_center", 0., 0.),
            frame("top_center", 0., self.thickness),
        ]
    }
}

#[cfg(feature = "kernel")]
mod kernel {
    use super::*;
    use anyhow::Result;
    use cad_kit::{Assembly, Build, Part};
    use cadrum::{DVec3 as V, Solid};

    impl Build for Plate {
        fn build(&self) -> Result<Assembly> {
            let (x, y, z) = (self.width / 2., self.depth / 2., self.thickness);
            let blank = Solid::cube(V::new(-x, -y, 0.), V::new(x, y, z));
            let notch = Solid::cube(V::new(x - 9., y - 5., -1.), V::new(x + 1., y + 1., z + 1.));
            let holes = [-0.5, 0.5].map(|side| {
                Solid::cylinder(self.bore / 2., V::Z * (z + 2.)).translate(V::new(
                    side * self.spacing,
                    0.,
                    -1.,
                ))
            });
            let solid = (&blank - &notch - &holes[0] - &holes[1]).build()?;
            Ok(Assembly::single(Part::new(
                Self::ID,
                Self::NAME,
                solid,
                [0.27, 0.43, 0.62],
            )))
        }
    }
}
