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
    pub(super) thickness: f64,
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
        // Compare diameters directly. Subtracting two rounded inputs can
        // move an inclusive decimal boundary down by one representable step.
        if self.outside_diameter < self.bore + 2. {
            return vec![Diagnostic::error(
                "/bore",
                "washer.wall",
                "Leave at least 1 mm of radial wall.",
            )];
        }
        vec![]
    }
}

impl Washer {
    /// Inline repair for a `washer.wall` diagnostic on an in-range draft.
    pub fn wall_guidance(&self) -> String {
        // Round suggested limits inward so copying a displayed value
        // always satisfies the same inclusive check as the validator.
        let mut max_bore = ((self.outside_diameter - 2.) * 1000.).round() / 1000.;
        if max_bore + 2. > self.outside_diameter {
            max_bore -= 0.001;
        }
        let mut min_outside = ((self.bore + 2.) * 1000.).round() / 1000.;
        if min_outside < self.bore + 2. {
            min_outside += 0.001;
        }
        let mm = |value: f64| {
            format!("{value:.3}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        };
        let wall = (self.outside_diameter - self.bore) / 2.;
        let detail = if wall <= 0. {
            "No wall remains (minimum 1 mm).".to_owned()
        } else if wall >= 0.9995 {
            "Wall is just under 1 mm.".to_owned()
        } else if wall < 0.0005 {
            "Wall is under 0.001 mm (minimum 1 mm).".to_owned()
        } else {
            format!("Wall: {} mm (minimum 1 mm).", mm(wall))
        };
        format!(
            "{detail} Use a bore of {} mm or less, or increase the outside diameter to at least {} mm.",
            mm(max_bore),
            mm(min_outside)
        )
    }
}
#[test]
fn wall_error_offers_both_repairs() {
    let w = Washer {
        bore: 11.,
        ..Washer::default()
    };
    let message = w.wall_guidance();
    assert!(message.contains("0.5 mm"));
    assert!(message.contains("10 mm or less"));
    assert!(message.contains("at least 13 mm"));
    assert!(Washer { bore: 10., ..w }.validate().is_empty());
    assert!(
        Washer {
            outside_diameter: 13.,
            ..w
        }
        .validate()
        .is_empty()
    );
}
#[test]
fn inclusive_radial_wall() {
    let limit = 4.1_f64;
    for (outside_diameter, valid) in [
        (3.9, false),
        (4.099999, false),
        (limit.next_down(), false),
        (limit, true),
        (limit.next_up(), true),
        (4.100001, true),
    ] {
        let w = Washer {
            outside_diameter,
            bore: 2.1,
            ..Default::default()
        };
        assert_eq!(w.validate().is_empty(), valid);
    }
}
#[cfg(feature = "kernel")]
impl cad_kit::Build for Washer {
    const MANUFACTURING: Option<cad_kit::ManufacturingPolicy> =
        Some(cad_kit::Manufacturing::standalone);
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
