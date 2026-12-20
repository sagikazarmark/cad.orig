use parameters::{Diagnostic, Parameters};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Washer {
    #[schemars(range(min=3,max=80),extend("x-unit"="mm","x-step"=0.1))]
    outside_diameter: f64,
    #[schemars(range(min=1,max=75),extend("x-unit"="mm","x-step"=0.1))]
    bore: f64,
    #[schemars(range(min=0.4,max=15),extend("x-unit"="mm","x-step"=0.1))]
    thickness: f64,
}
impl Default for Washer {
    fn default() -> Self {
        Self {
            outside_diameter: 12.,
            bore: 5.4,
            thickness: 2.,
        }
    }
}
impl Parameters for Washer {
    const ID: &str = "washer";
    const NAME: &str = "Flat washer";
    const DESCRIPTION: &str = "A simple spacing ring. Enter diameters, not radii.";
    fn validate(&self) -> Vec<Diagnostic> {
        if self.outside_diameter - self.bore < 2. {
            return vec![Diagnostic::error(
                "/bore",
                "washer.wall",
                "Leave at least 1 mm of radial wall.",
            )];
        }
        vec![]
    }
}
#[cfg(feature = "kernel")]
impl cad_kit::Build for Washer {
    fn build(&self) -> anyhow::Result<cad_kit::Assembly> {
        let ring = cad_kit::features::ring(self.outside_diameter, self.bore, self.thickness)?;
        Ok(cad_kit::Assembly::single(cad_kit::Part::new(
            "washer",
            "Washer",
            ring,
            [0.09, 0.6, 0.61],
        )))
    }
}
