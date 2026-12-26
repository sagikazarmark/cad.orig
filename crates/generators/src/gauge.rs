use parameters::Parameters;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Device {
    Nuc7,
    Nuc8,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Gauge {
    device: Device,
    /// Gap on each side. Total added width is twice this value.
    #[schemars(title="Side clearance",range(min=0,max=1),extend("x-unit"="mm","x-step"=0.05,"x-slider"=true))]
    clearance: f64,
}
impl Default for Gauge {
    fn default() -> Self {
        Self {
            device: Device::Nuc7,
            clearance: 0.3,
        }
    }
}
impl Parameters for Gauge {
    const ID: &str = "nuc-gauge";
    const NAME: &str = "NUC fit gauge";
    const DESCRIPTION: &str =
        "Legacy v2 clearance sample. Use the v3.4 tray for current fit checks.";
    fn presets() -> Vec<(&'static str, Self)> {
        vec![
            ("NUC7", Self::default()),
            (
                "NUC8",
                Self {
                    device: Device::Nuc8,
                    ..Self::default()
                },
            ),
        ]
    }
}
#[cfg(feature = "kernel")]
impl cad_kit::Build for Gauge {
    const MANUFACTURING: Option<cad_kit::ManufacturingPolicy> =
        Some(cad_kit::Manufacturing::standalone);
    const PREVIEW: cad_kit::Quality = cad_kit::Quality::Manufacturing;
    fn build(&self) -> anyhow::Result<cad_kit::Assembly> {
        let device = match self.device {
            Device::Nuc7 => "nuc7",
            Device::Nuc8 => "nuc8",
        };
        let solid = model::Inputs::parse(device, &self.clearance.to_string())?.build()?;
        Ok(cad_kit::Assembly::single(cad_kit::Part::new(
            "gauge",
            "Fit gauge",
            solid,
            [0.09, 0.57, 0.58],
        )))
    }
}
