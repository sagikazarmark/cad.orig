//! A two-piece electronics enclosure. All distances are in millimetres.
use parameters::{Diagnostic, Parameters};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const LIP_WALL: f64 = 1.6;
pub const BOSS_RADIUS: f64 = 4.;
const WEB: f64 = 1.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BossPattern {
    None,
    Diagonal,
    FourCorners,
}

/// Rounded project box with a removable, self-locating lid.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Enclosure {
    /// Outside size along the front edge (X).
    #[schemars(range(min = 30, max = 300), extend("x-unit"="mm", "x-step"=1))]
    pub width: f64,
    /// Outside size from front to back (Y).
    #[schemars(range(min = 30, max = 240), extend("x-unit"="mm", "x-step"=1))]
    pub depth: f64,
    /// Overall height with the lid seated (Z).
    #[schemars(range(min = 12, max = 150), extend("x-unit"="mm", "x-step"=1))]
    pub height: f64,
    /// Thickness of sides, floor and lid plate.
    #[schemars(range(min = 1.2, max = 6), extend("x-unit"="mm", "x-step"=0.1))]
    pub wall: f64,
    /// Outside radius on all four vertical corners.
    #[schemars(range(min = 3, max = 40), extend("x-unit"="mm", "x-step"=0.5))]
    pub corner_radius: f64,
    /// Per-side gap between the base and the lid lip.
    #[schemars(range(min = 0.05, max = 1), extend("x-unit"="mm", "x-step"=0.05, "x-slider"=true))]
    pub clearance: f64,
    /// How far the lip extends below the rim.
    #[schemars(range(min = 1, max = 8), extend("x-unit"="mm", "x-step"=0.5, "x-advanced"=true))]
    pub lip_depth: f64,
    /// Lid mounting posts with 2.5 mm pilot holes and matching 3.4 mm lid holes.
    pub boss_pattern: BossPattern,
    /// Cut a row of rounded slots through the lid.
    pub ventilation: bool,
    /// Number of slots across the lid.
    #[schemars(range(min = 1, max = 24), extend("x-step"=1, "x-visible-if"={"ventilation":true}))]
    pub vent_count: u8,
    /// Slot width and gap between adjacent slots.
    #[schemars(range(min = 1, max = 6), extend("x-unit"="mm", "x-step"=0.5, "x-visible-if"={"ventilation":true}))]
    pub vent_width: f64,
    /// End-to-end slot length along Y.
    #[schemars(range(min = 8, max = 220), extend("x-unit"="mm", "x-step"=1, "x-visible-if"={"ventilation":true}))]
    pub vent_length: f64,
    /// Open a rectangular connector window in the front wall.
    pub cutout: bool,
    /// Opening along X.
    #[schemars(range(min = 3, max = 280), extend("x-unit"="mm", "x-step"=0.5, "x-visible-if"={"cutout":true}))]
    pub cutout_width: f64,
    /// Opening centred vertically between the floor and lip.
    #[schemars(range(min = 3, max = 140), extend("x-unit"="mm", "x-step"=0.5, "x-visible-if"={"cutout":true}))]
    pub cutout_height: f64,
    /// Horizontal shift from the centre of the front wall, positive towards +X.
    #[schemars(range(min = -140, max = 140), extend("x-unit"="mm", "x-step"=0.5, "x-visible-if"={"cutout":true}))]
    pub cutout_offset: f64,
}

impl Default for Enclosure {
    fn default() -> Self {
        Self {
            width: 96.,
            depth: 64.,
            height: 32.,
            wall: 2.4,
            corner_radius: 7.,
            clearance: 0.25,
            lip_depth: 3.,
            boss_pattern: BossPattern::FourCorners,
            ventilation: true,
            vent_count: 9,
            vent_width: 3.,
            vent_length: 32.,
            cutout: false,
            cutout_width: 16.,
            cutout_height: 9.,
            cutout_offset: 0.,
        }
    }
}

impl Enclosure {
    pub fn lip_inside(&self) -> f64 {
        self.wall + self.clearance + LIP_WALL
    }

    // At or beyond the arc centres, the circular posts clear both straight
    // sides and the curved corners of the lip by at least WEB.
    pub fn boss_inset(&self) -> f64 {
        self.corner_radius
            .max(self.lip_inside() + WEB + BOSS_RADIUS)
    }

    pub fn free_height(&self) -> f64 {
        self.height - 2. * self.wall - self.lip_depth
    }

    pub fn posts(&self) -> Vec<(f64, f64)> {
        let a = self.boss_inset();
        let (b, c) = (self.width - a, self.depth - a);
        match self.boss_pattern {
            BossPattern::None => vec![],
            BossPattern::Diagonal => vec![(a, a), (b, c)],
            BossPattern::FourCorners => vec![(a, a), (b, c), (a, c), (b, a)],
        }
    }

    /// Axis-aligned rectangular envelope centred on the floor, no allowances.
    pub fn obstruction(&self, [w, d, h]: [f64; 3]) -> Option<&'static str> {
        let x = (self.width - w) / 2.;
        let y = (self.depth - d) / 2.;
        let radius = self.corner_radius;
        if h >= self.height - 2. * self.wall {
            return Some("lid");
        }
        if x <= self.wall || y <= self.wall {
            return Some("side wall");
        }
        let corner = (radius - x).max(0.).hypot((radius - y).max(0.));
        if corner >= radius - self.wall {
            return Some("rounded corner");
        }
        if h >= self.free_height()
            && (x <= self.lip_inside()
                || y <= self.lip_inside()
                || corner >= radius - self.lip_inside())
        {
            return Some("lid lip");
        }
        let a = self.boss_inset();
        if self.boss_pattern != BossPattern::None
            && (x - a).max(0.).hypot((y - a).max(0.)) <= BOSS_RADIUS
        {
            return Some("screw posts");
        }
        None
    }
}

impl Parameters for Enclosure {
    const ID: &'static str = "enclosure";
    const NAME: &'static str = "Electronics enclosure";
    const DESCRIPTION: &'static str = "Base and fitted lid with optional screw posts, ventilation slots and front connector opening.";

    fn presets() -> Vec<(&'static str, Self)> {
        vec![
            (
                "Pocket",
                Self {
                    width: 56.,
                    depth: 38.,
                    height: 20.,
                    wall: 1.8,
                    corner_radius: 5.,
                    boss_pattern: BossPattern::None,
                    ventilation: false,
                    vent_count: 5,
                    vent_length: 18.,
                    ..Self::default()
                },
            ),
            (
                "Controller",
                Self {
                    boss_pattern: BossPattern::Diagonal,
                    cutout: true,
                    cutout_offset: -12.,
                    ..Self::default()
                },
            ),
            (
                "Instrument",
                Self {
                    width: 156.,
                    depth: 108.,
                    height: 56.,
                    wall: 3.,
                    corner_radius: 10.,
                    vent_count: 18,
                    vent_length: 64.,
                    cutout: true,
                    cutout_width: 44.,
                    cutout_height: 20.,
                    ..Self::default()
                },
            ),
        ]
    }

    fn validate(&self) -> Vec<Diagnostic> {
        let mut issues = Vec::new();
        let short = self.width.min(self.depth);
        let min_radius = self.lip_inside() + 0.5;
        if self.corner_radius < min_radius || self.corner_radius > short / 2. - WEB {
            issues.push(Diagnostic::error(
                "/corner_radius",
                "enclosure.radius",
                format!(
                    "Use {min_radius:.2}–{:.2} mm to leave a rounded lip and straight sides.",
                    short / 2. - WEB
                ),
            ));
        }
        if self.free_height() < 2. * WEB {
            issues.push(Diagnostic::error(
                "/height",
                "enclosure.height",
                "Leave at least 2 mm between the floor and the bottom of the lip.",
            ));
        }
        let margin = if self.boss_pattern == BossPattern::None {
            self.corner_radius + WEB
        } else {
            let edge = self.boss_inset() + BOSS_RADIUS;
            if short < 2. * edge + WEB {
                issues.push(Diagnostic::error(
                    "/boss_pattern",
                    "enclosure.posts",
                    "Increase the smaller outside dimension or disable the screw posts.",
                ));
            }
            edge + WEB
        };
        // Keep slots and ports in the unobstructed central span, including
        // space for the screw heads and the curved ends of the lip.
        let span = self.width - 2. * margin;
        if self.ventilation {
            if (2. * f64::from(self.vent_count) - 1.) * self.vent_width > span {
                issues.push(Diagnostic::error(
                    "/vent_count",
                    "enclosure.vent_span",
                    "Use fewer or narrower slots to clear the lip and screw positions.",
                ));
            }
            if self.vent_length > self.depth - 2. * (self.lip_inside() + WEB) {
                issues.push(Diagnostic::error(
                    "/vent_length",
                    "enclosure.vent_length",
                    "Shorten the slots to leave at least 1 mm to the lip.",
                ));
            }
        }
        if self.cutout {
            if self.cutout_width > span {
                issues.push(Diagnostic::error(
                    "/cutout_width",
                    "enclosure.window_width",
                    "Narrow the window to clear the posts and rounded corners.",
                ));
            } else if self.cutout_width + 2. * self.cutout_offset.abs() > span {
                issues.push(Diagnostic::error(
                    "/cutout_offset",
                    "enclosure.window_offset",
                    "Move the window closer to the centre to clear the posts and corners.",
                ));
            }
            if self.cutout_height > self.free_height() - 2. * WEB {
                issues.push(Diagnostic::error(
                    "/cutout_height",
                    "enclosure.window_height",
                    "Leave at least 1 mm to the floor and lid lip.",
                ));
            }
        }
        if self.clearance < 0.2 {
            issues.push(Diagnostic::warning(
                "/clearance",
                "enclosure.fit",
                "A tight lip may bind after printing. Check a fit sample first.",
            ));
        }
        issues
    }
}

#[cfg(feature = "kernel")]
mod kernel {
    use super::*;
    use anyhow::{Context, Result};
    use cad_kit::{Assembly, Build, Part, Pose};
    use cadrum::{Boolean, DVec3 as V, Edge, Solid};

    impl Enclosure {
        // Concentric corner arcs keep the specified gap through each bend.
        fn rounded(&self, inset: f64, bottom: f64, top: f64) -> Result<Solid> {
            let block = Solid::cube(
                V::new(inset, inset, bottom),
                V::new(self.width - inset, self.depth - inset, top),
            );
            let vertical = block
                .iter_edge()
                .filter(|e| (e.start_point().z - e.end_point().z).abs() > 0.1);
            block
                .fillet_edges(self.corner_radius - inset, vertical)
                .context("round enclosure corners")
        }

        fn slot(&self, x: f64) -> Result<Solid> {
            let r = self.vent_width / 2.;
            let a = V::new(x, (self.depth - self.vent_length) / 2. + r, -1.);
            let b = a + (self.vent_length - self.vent_width) * V::Y;
            let dx = r * V::X;
            let edges = [
                Edge::arc_3pts(a - dx, a - r * V::Y, a + dx)?,
                Edge::line(a + dx, b + dx)?,
                Edge::arc_3pts(b + dx, b + r * V::Y, b - dx)?,
                Edge::line(b - dx, a - dx)?,
            ];
            Ok(Solid::extrude(&edges, (self.wall + 2.) * V::Z)?)
        }
    }

    impl Build for Enclosure {
        const MANUFACTURING: Option<cad_kit::ManufacturingPolicy> =
            Some(cad_kit::Manufacturing::standalone);
        fn build(&self) -> Result<Assembly> {
            let t = self.wall;
            let rim = self.height - t;
            let outside = self.rounded(0., 0., rim)?;
            let cavity = self.rounded(t, t, rim + 1.)?;
            let shell = (&outside - &cavity).build().context("hollow base")?;

            // Lid coordinates are relative to its seating plane. Overlap the
            // lip with the plate and the posts with the floor before union.
            let plate = self.rounded(0., 0., t)?;
            let skirt = self.rounded(t + self.clearance, -self.lip_depth, 0.5)?;
            let hollow = self.rounded(self.lip_inside(), -self.lip_depth - 1., 0.)?;
            let mut posts = Vec::new();
            let mut base_cuts = Vec::new();
            let mut lid_cuts = Vec::new();
            for (x, y) in self.posts() {
                let column =
                    |r, z, end| Solid::cylinder(r, V::Z * (end - z)).translate(V::new(x, y, z));
                posts.push(column(BOSS_RADIUS, t - 0.5, rim));
                base_cuts.push(column(1.25, t, rim + 1.));
                lid_cuts.push(column(1.7, -1., t + 1.));
            }
            if self.cutout {
                let left = (self.width - self.cutout_width) / 2. + self.cutout_offset;
                let bottom = t + (self.free_height() - self.cutout_height) / 2.;
                base_cuts.push(Solid::cube(
                    V::new(left, -1., bottom),
                    V::new(
                        left + self.cutout_width,
                        t + 1.,
                        bottom + self.cutout_height,
                    ),
                ));
            }
            if self.ventilation {
                for i in 0..self.vent_count {
                    let offset = 2. * f64::from(i) + 1. - f64::from(self.vent_count);
                    lid_cuts.push(self.slot(self.width / 2. + offset * self.vent_width)?);
                }
            }
            let base = if posts.is_empty() && base_cuts.is_empty() {
                shell
            } else {
                let stock = posts.iter().fold(Boolean::from(&shell), |b, p| b + p);
                base_cuts
                    .iter()
                    .fold(stock, |b, c| b - c)
                    .build()
                    .context("base posts and cutouts")?
                    .clean()?
            };
            let lid = lid_cuts
                .iter()
                .fold(&plate + &skirt - &hollow, |b, c| b - c)
                .build()
                .context("lid lip and openings")?
                .clean()?;

            let mut assembly = Assembly::default();
            let base = assembly.add(Part::new("base", "Base", base, [0.19, 0.39, 0.49]));
            let lid = assembly.add(
                Part::new("lid", "Lid", lid, [0.64, 0.80, 0.83]).print(Pose {
                    rotation: [180., 0., 0.],
                    translation: [0., self.depth, t],
                }),
            );
            assembly.place(base, Pose::default());
            assembly.place(lid, Pose::at(0., 0., rim));
            Ok(assembly)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parameters::{Design, Spec};
    use serde_json::json;

    #[test]
    fn centred_envelope_checks_real_obstructions() {
        let mut p = Enclosure::default();
        assert_eq!(p.obstruction([60., 40., 18.]), None);
        assert_eq!(p.obstruction([80., 48., 18.]), Some("screw posts"));
        p.boss_pattern = BossPattern::None;
        assert_eq!(p.obstruction([91., 59., 18.]), Some("rounded corner"));
        assert_eq!(p.obstruction([90., 30., 26.]), Some("lid lip"));
        assert_eq!(p.obstruction([90., 30., 18.]), None);
        p.wall = 3.4;
        assert_eq!(p.obstruction([90., 30., 18.]), Some("side wall"));
    }

    #[test]
    fn configurations_and_field_diagnostics() {
        let spec = Spec::of::<Enclosure>();
        assert_eq!(spec.id, "enclosure");
        for design in std::iter::once(&spec.defaults).chain(spec.presets.iter().map(|(_, d)| d)) {
            let d: Design = serde_json::from_slice(&serde_json::to_vec(design).unwrap()).unwrap();
            assert_eq!(design, &d);
            assert!(spec.validate(&d).is_empty());
        }

        for (changes, path) in [
            (json!({"width":0}), "/width"),
            (json!({"corner_radius":4}), "/corner_radius"),
            (json!({"corner_radius":32}), "/corner_radius"),
            (json!({"height":12,"lip_depth":7}), "/height"),
            (json!({"depth":30,"corner_radius":12}), "/boss_pattern"),
            (json!({"boss_pattern":"five"}), "/boss_pattern"),
            (json!({"vent_count":0}), "/vent_count"),
            (json!({"vent_count":12}), "/vent_count"),
            (json!({"vent_length":54}), "/vent_length"),
            (json!({"cutout":true, "cutout_width":70}), "/cutout_width"),
            (
                json!({"cutout":true, "cutout_offset":-26}),
                "/cutout_offset",
            ),
            (json!({"cutout":true, "cutout_height":23}), "/cutout_height"),
            (json!({"extra":true}), "/extra"),
        ] {
            let mut d = spec.defaults.clone();
            d.parameters
                .as_object_mut()
                .unwrap()
                .extend(changes.as_object().unwrap().clone());
            let issues = spec.validate(&d);
            assert!(
                issues.iter().any(|e| !e.warning && e.path == path),
                "{changes}: {issues:?}"
            );
        }
        let mut d = spec.defaults.clone();
        d.parameters["ventilation"] = json!(false);
        d.parameters["vent_count"] = json!(24);
        d.parameters["cutout_width"] = json!(200);
        d.parameters["clearance"] = json!(0.1);
        let issues = spec.validate(&d);
        assert_eq!(issues.len(), 1);
        assert!(issues[0].warning && issues[0].path == "/clearance");
    }

    #[cfg(feature = "kernel")]
    #[test]
    fn solid_dimensions_fit_and_manufacturing_meshes() {
        use cad_kit::{Job, Pose, Quality};
        use cadrum::DVec3 as V;
        use std::f64::consts::PI;

        let mut cases = Enclosure::presets();
        cases.push(("Default", Enclosure::default()));
        cases.push((
            "Tight",
            Enclosure {
                clearance: 0.05,
                corner_radius: 4.55,
                width: 30.,
                depth: 30.,
                vent_count: 1,
                vent_width: 1.,
                vent_length: 19.,
                ..Enclosure::default()
            },
        ));
        cases.push((
            "Wide",
            Enclosure {
                width: 300.,
                depth: 240.,
                height: 150.,
                wall: 6.,
                clearance: 1.,
                corner_radius: 40.,
                vent_count: 24,
                vent_width: 4.,
                vent_length: 220.,
                cutout: true,
                cutout_offset: 97.,
                ..Enclosure::default()
            },
        ));
        for (name, p) in cases {
            let job = Job::generate::<Enclosure>(&Design::new(&p), 1, Quality::Preview, || 0.)
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let a = &job.assembly;
            assert_eq!((a.parts.len(), a.instances.len()), (2, 2));
            let base = &a.parts[0];
            let lid = &a.parts[1];
            assert_eq!((base.id.as_str(), lid.id.as_str()), ("base", "lid"));
            let (w, d, h, t, r) = (p.width, p.depth, p.height, p.wall, p.corner_radius);
            let rim = h - t;
            assert_eq!(
                (a.instances[0].part, a.instances[0].pose),
                (0, Pose::default())
            );
            assert_eq!(
                (a.instances[1].part, a.instances[1].pose),
                (1, Pose::at(0., 0., rim))
            );
            let [lo, hi] = base.solid.bounding_box();
            assert!(lo.abs_diff_eq(V::ZERO, 1e-4) && hi.abs_diff_eq(V::new(w, d, rim), 1e-4));
            let [lo, hi] = lid.solid.bounding_box();
            assert!(
                lo.abs_diff_eq(-p.lip_depth * V::Z, 1e-4) && hi.abs_diff_eq(V::new(w, d, t), 1e-4)
            );
            assert!(lid.print.point(hi).abs_diff_eq(w * V::X, 1e-4));
            assert!(
                lid.print
                    .point(lo)
                    .abs_diff_eq(V::new(0., d, t + p.lip_depth), 1e-4)
            );
            let seated = a.instances[1].pose.apply(lid.solid.shallow());
            assert!(
                (&base.solid * &seated).build_vec().unwrap().is_empty(),
                "{name}: lid interference"
            );

            let post_count = match p.boss_pattern {
                BossPattern::None => 0.,
                BossPattern::Diagonal => 2.,
                BossPattern::FourCorners => 4.,
            };
            let area = |s: f64| (w - 2. * s) * (d - 2. * s) - (4. - PI) * (r - s).powi(2);
            let posts = post_count * PI * (4_f64.powi(2) - 1.25_f64.powi(2));
            let port = if p.cutout {
                p.cutout_width * p.cutout_height
            } else {
                0.
            };
            let base_volume = rim * area(0.) - (rim - t) * (area(t) - posts) - t * port;
            let slots = if p.ventilation {
                f64::from(p.vent_count)
                    * (p.vent_width * (p.vent_length - p.vent_width)
                        + PI * (p.vent_width / 2.).powi(2))
            } else {
                0.
            };
            let lip = t + p.clearance;
            let lid_volume = t * (area(0.) - slots - post_count * PI * 1.7_f64.powi(2))
                + p.lip_depth * (area(lip) - area(lip + 1.6));
            assert!(
                (base.solid.volume() - base_volume).abs() < 0.001,
                "{name} base"
            );
            assert!(
                (lid.solid.volume() - lid_volume).abs() < 0.001,
                "{name} lid"
            );

            // Probe both sides of the gap on a straight wall and a 45° corner.
            for delta in [-0.01, 0.01] {
                for corner in [false, true] {
                    let point = |inset: f64, z: f64| {
                        let xy = r - (r - inset) / 2_f64.sqrt();
                        if corner {
                            V::new(xy, xy, z)
                        } else {
                            V::new(inset, d / 2., z)
                        }
                    };
                    let z = -p.lip_depth / 2.;
                    assert_eq!(base.solid.contains(point(t + delta, rim + z)), delta < 0.);
                    assert_eq!(lid.solid.contains(point(lip + delta, z)), delta > 0.);
                }
            }
            let x = w / 2. + p.cutout_offset;
            assert_eq!(
                base.solid
                    .contains(V::new(x, t / 2., (h - p.lip_depth) / 2.)),
                !p.cutout
            );
            let post = p.boss_inset();
            assert!(base.solid.contains(V::new(post, post, t / 2.)));
            assert!(!base.solid.contains(V::new(post, post, h / 2.)));
            assert_eq!(
                base.solid.contains(V::new(post + 2., post, h / 2.)),
                post_count > 0.
            );
            assert_eq!(
                lid.solid.contains(V::new(post, post, t / 2.)),
                post_count == 0.
            );
            let first = w / 2. - f64::from(p.vent_count - 1) * p.vent_width;
            assert_eq!(
                lid.solid.contains(V::new(first, d / 2., t / 2.)),
                !p.ventilation
            );
            assert!(
                lid.solid
                    .contains(V::new(first + p.vent_width, d / 2., t / 2.))
            );
            // The 3MF writer verifies that welded directed edges pair exactly.
            job.export("3mf", None)
                .unwrap_or_else(|e| panic!("{name}: {e:#}"));
        }
    }
}
