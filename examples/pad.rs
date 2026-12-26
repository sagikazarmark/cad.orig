//! Tutorial component: copy to crates/generators/src/primitives/pad.rs.
use parameters::Parameters;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Pad {
    /// Width and depth of the square foot.
    #[schemars(range(min = 5, max = 40), extend("x-unit"="mm","x-step"=1))]
    side: f64,
    #[schemars(range(min = 1, max = 15), extend("x-unit"="mm","x-step"=0.5))]
    height: f64,
}

impl Default for Pad {
    fn default() -> Self {
        Self {
            side: 10.,
            height: 3.,
        }
    }
}

impl Parameters for Pad {
    const ID: &str = "pad";
    const NAME: &str = "Square foot";
    const DESCRIPTION: &str = "Rectangular pad centred on the Z axis.";
}

impl super::Anchored for Pad {
    fn anchors(&self) -> super::Anchors {
        vec![
            super::frame("bottom_center", 0., 0.),
            super::frame("top_center", 0., self.height),
        ]
    }
}

#[cfg(feature = "kernel")]
impl cad_kit::Build for Pad {
    fn build(&self) -> anyhow::Result<cad_kit::Assembly> {
        use cad_kit::{Assembly, Part};
        use cadrum::{DVec3 as V, Solid};
        let r = self.side / 2.;
        let solid = Solid::cube(V::new(-r, -r, 0.), V::new(r, r, self.height));
        Ok(Assembly::single(Part::new(
            Self::ID,
            Self::NAME,
            solid,
            [0.6, 0.3, 0.7],
        )))
    }
}
