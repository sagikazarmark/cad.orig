//! NUC rackmount v3.4 adaptation (BY-NC-SA); see docs/m1/generators/nuc-rackmount.md.
use parameters::{Diagnostic, Parameters};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    Paired,
    Left,
    Right,
    Tray,
    Coupon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Device {
    Nuc7,
    Nuc8,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rack {
    /// Full rack, individual half (viewed from front), fit tray or M3 test coupon.
    pub layout: Layout,
    /// Single device, or left device in a pair.
    #[schemars(extend("x-disabled-if"={"layout":"coupon"}))]
    pub device: Device,
    /// Second bay, viewed from the front.
    #[schemars(extend("x-visible-if"={"layout":"paired"}))]
    pub right_device: Device,
    /// Free space on each side of the case.
    #[schemars(range(min=0.1, max=0.8), extend("x-unit"="mm", "x-step"=0.05, "x-slider"=true, "x-disabled-if"={"layout":"coupon"}))]
    pub side_clearance: f64,
    /// Gap between the case and each end stop.
    #[schemars(range(min=0.1, max=0.8), extend("x-unit"="mm", "x-step"=0.05, "x-disabled-if"={"layout":"coupon"}))]
    pub end_clearance: f64,
    /// Radial allowance around each 12.5 mm foot.
    #[schemars(range(min=0.1, max=0.9), extend("x-unit"="mm", "x-step"=0.05, "x-disabled-if"={"layout":"coupon"}))]
    pub foot_clearance: f64,
    /// Cut eight rounded ventilation openings through the deck.
    #[schemars(extend("x-disabled-if"={"layout":"coupon"}))]
    pub ventilation: bool,
    /// Include the two M3 chassis screw paths and recessed seats.
    pub hold_downs: bool,
    /// Add two loose rings per NUC8. Measure the chassis recess first.
    #[schemars(extend("x-visible-if"={"hold_downs":true}, "x-disabled-if"={"layout":"coupon"}))]
    pub spacers: bool,
    /// Include nominal case envelopes. Toggle them in the parts list.
    #[schemars(extend("x-disabled-if"={"layout":"coupon"}))]
    pub show_devices: bool,
    /// Height above the deck at all four corners.
    #[schemars(range(min=20, max=32), extend("x-unit"="mm", "x-step"=1, "x-advanced"=true, "x-disabled-if"={"layout":"coupon"}))]
    pub post_height: f64,
    /// Head clearance diameter underneath the deck.
    #[schemars(range(min=6, max=8), extend("x-unit"="mm", "x-step"=0.1, "x-advanced"=true, "x-visible-if"={"hold_downs":true}))]
    pub recess_diameter: f64,
    /// Recess depth into the 5 mm deck.
    #[schemars(range(min=1.7, max=2.5), extend("x-unit"="mm", "x-step"=0.1, "x-advanced"=true, "x-visible-if"={"hold_downs":true}))]
    pub recess_depth: f64,
}

impl Default for Rack {
    fn default() -> Self {
        Self {
            layout: Layout::Paired,
            device: Device::Nuc7,
            right_device: Device::Nuc8,
            side_clearance: 0.2,
            end_clearance: 0.3,
            foot_clearance: 0.4,
            ventilation: true,
            hold_downs: true,
            spacers: false,
            show_devices: false,
            post_height: 28.,
            recess_diameter: 6.5,
            recess_depth: 2.,
        }
    }
}

impl Parameters for Rack {
    const ID: &'static str = "nuc-rackmount";
    const NAME: &'static str = "NUC rackmount";
    const DESCRIPTION: &'static str = "Split 19-inch rack, fit trays and M3 coupon for NUC7 and NUC8. Adapted from v3.4 and Mauker’s blanks (BY-NC-SA).";

    fn presets() -> Vec<(&'static str, Self)> {
        use Device::*;
        use Layout::*;
        let variant = |layout, device, right_device| Self {
            layout,
            device,
            right_device,
            ..Self::default()
        };
        vec![
            ("NUC7 left + NUC8 right", Self::default()),
            ("NUC8 left + NUC7 right", variant(Paired, Nuc8, Nuc7)),
            (
                "Dual NUC8 with spacers",
                Self {
                    spacers: true,
                    ..variant(Paired, Nuc8, Nuc8)
                },
            ),
            ("NUC7 left half", variant(Left, Nuc7, Nuc8)),
            ("NUC8 right half", variant(Right, Nuc8, Nuc8)),
            ("NUC7 fit tray", variant(Tray, Nuc7, Nuc8)),
            ("NUC8 fit tray", variant(Tray, Nuc8, Nuc8)),
            ("M3 recess coupon", variant(Coupon, Nuc7, Nuc8)),
        ]
    }

    fn validate(&self) -> Vec<Diagnostic> {
        let mut d = vec![];
        if self.layout == Layout::Coupon {
            if !self.hold_downs {
                d.push(Diagnostic::error(
                    "/hold_downs",
                    "coupon",
                    "Enable hold-downs to test the M3 recess.",
                ));
            }
        } else {
            if self.foot_clearance < self.side_clearance.hypot(self.end_clearance) {
                d.push(Diagnostic::warning(
                    "/foot_clearance",
                    "travel",
                    "Feet can contact hole edges before the case reaches a corner.",
                ));
            }
            if !self.ventilation {
                d.push(Diagnostic::warning(
                    "/ventilation",
                    "cooling",
                    "Solid deck obstructs bottom apertures. Use for fit checks only.",
                ));
            }
        }
        if self.spacers
            && self.hold_downs
            && (self.layout == Layout::Coupon
                || (self.device != Device::Nuc8
                    && (self.layout != Layout::Paired || self.right_device != Device::Nuc8)))
        {
            d.push(Diagnostic::error(
                "/spacers",
                "device",
                "Spacers require a NUC8 tray or rack bay.",
            ));
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parameters::{Design, Spec};

    #[test]
    fn presets_and_conflicts() {
        let spec = Spec::of::<Rack>();
        assert_eq!(spec.defaults.parameters["layout"], "paired");
        for (_, design) in &spec.presets {
            assert!(spec.validate(design).is_empty());
        }
        let mut r = Rack {
            layout: Layout::Tray,
            spacers: true,
            ..Rack::default()
        };
        assert_eq!(spec.validate(&Design::new(&r))[0].path, "/spacers");
        r.spacers = false;
        r.ventilation = false;
        r.end_clearance = 0.6;
        let d = spec.validate(&Design::new(&r));
        assert_eq!(d.len(), 2);
        assert!(d.iter().all(|diag| diag.warning));
        r.layout = Layout::Coupon;
        r.hold_downs = false;
        assert_eq!(spec.validate(&Design::new(&r))[0].path, "/hold_downs");
        r.recess_depth = 5.;
        assert_eq!(spec.validate(&Design::new(&r))[0].path, "/recess_depth");
    }
}

#[cfg(feature = "kernel")]
mod geometry {
    use super::*;
    use anyhow::Result;
    use cad_kit::{Assembly, Build, BuildCache, Part, Pose};
    use cadrum::{DVec3 as V, Edge, Solid};

    // X right, Y rear, Z up. Each bay is built around its own case centreline.
    const BAY: f64 = 120.65;
    const DECK: f64 = 5.;
    const STOP: f64 = 4.2;
    const SCREWS: [f64; 2] = [-42.5, 42.5];
    const SIDES: [f64; 2] = [-1., 1.];
    const BLUE: [f32; 3] = [0.21, 0.42, 0.64];

    // Serialize the entire typed input used by each builder. Bump the recipe
    // version for changes to fixed dimensions or construction, independently
    // of Design v1 compatibility.
    fn key(recipe: &str, inputs: &impl Serialize) -> Result<String> {
        Ok(serde_json::to_string(&(
            Rack::ID,
            Rack::VERSION,
            recipe,
            inputs,
        ))?)
    }

    impl Device {
        fn label(self) -> &'static str {
            match self {
                Self::Nuc7 => "NUC7",
                Self::Nuc8 => "NUC8",
            }
        }

        fn dimensions(self) -> [f64; 3] {
            match self {
                Self::Nuc7 => [115., 111., 47.],
                Self::Nuc8 => [117., 112., 48.9],
            }
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq, Serialize)]
    #[serde(rename_all = "lowercase")]
    enum Side {
        Left,
        Right,
        Tray,
    }
    impl Side {
        fn x(self) -> f64 {
            match self {
                Self::Left => -BAY,
                Self::Right => BAY,
                Self::Tray => 0.,
            }
        }
    }

    #[derive(Clone, Copy, Serialize)]
    struct Recess {
        diameter: f64,
        depth: f64,
    }
    impl Recess {
        fn cutters(self, y: f64) -> [Solid; 2] {
            let a = V::new(0., y, -1.);
            [
                Solid::cylinder(2.1, V::Z * (DECK + 2.)).translate(a),
                Solid::cylinder(self.diameter / 2., V::Z * (self.depth + 1.)).translate(a),
            ]
        }

        fn coupon(self, cache: &mut BuildCache) -> Result<Part> {
            cache.part(key("coupon-v1", &self)?, || {
                let plate = block(-10., -8., 0., 20., 16., DECK);
                let [hole, recess] = self.cutters(0.);
                Ok(Part::new(
                    "coupon",
                    "M3 recess coupon",
                    (&plate - &hole - &recess).build()?,
                    BLUE,
                ))
            })
        }
    }

    #[derive(Serialize)]
    struct Holder {
        side: Side,
        device: Device,
        side_clearance: f64,
        end_clearance: f64,
        foot_clearance: f64,
        ventilation: bool,
        post_height: f64,
        hold_downs: Option<Recess>,
    }
    impl Holder {
        fn new(rack: &Rack, side: Side, device: Device) -> Self {
            Self {
                side,
                device,
                side_clearance: rack.side_clearance,
                end_clearance: rack.end_clearance,
                foot_clearance: rack.foot_clearance,
                ventilation: rack.ventilation,
                post_height: rack.post_height,
                hold_downs: rack.hold_downs.then(|| rack.recess()),
            }
        }

        fn mid(&self) -> f64 {
            STOP + self.end_clearance + self.device.dimensions()[1] / 2.
        }

        // Use the same coordinates for the deck cutters and loose rings.
        fn screw_positions(&self) -> [f64; 2] {
            SCREWS.map(|offset| self.mid() + offset)
        }

        fn part(&self, cache: &mut BuildCache) -> Result<Part> {
            cache.part(key("holder-v1", self)?, || {
                let (id, color) = match self.side {
                    Side::Left => ("left", BLUE),
                    Side::Right => ("right", [0.14, 0.54, 0.52]),
                    Side::Tray => ("tray", BLUE),
                };
                let name = format!("{} {id}", self.device.label());
                Ok(Part::new(id, &name, holder(self)?, color))
            })
        }
    }

    #[derive(Serialize)]
    struct Spacer {
        outer: f64,
        bore: f64,
        height: f64,
    }
    const BEH: Spacer = Spacer {
        outer: 9.,
        bore: 4.2,
        height: 1.2,
    };
    impl Spacer {
        fn part(&self, cache: &mut BuildCache) -> Result<Part> {
            cache.part(key("spacer-v1", self)?, || {
                Ok(Part::new(
                    "spacer",
                    "BEH spacer",
                    cad_kit::features::ring(self.outer, self.bore, self.height)?,
                    [0.95, 0.61, 0.2],
                ))
            })
        }
    }

    #[derive(Serialize)]
    struct Envelope {
        device: Device,
        gap: f64,
    }
    impl Envelope {
        fn part(&self, cache: &mut BuildCache) -> Result<Part> {
            cache.part(key("envelope-v1", self)?, || {
                let label = self.device.label();
                let [w, d, h] = self.device.dimensions();
                // Raise the underside around the rings, keeping the top fixed.
                let case = block(-w / 2., -d / 2., self.gap, w, d, h - self.gap);
                Ok(Part::new(
                    &label.to_ascii_lowercase(),
                    &format!("{label} envelope"),
                    case,
                    [0.34, 0.36, 0.4],
                )
                .reference())
            })
        }
    }

    fn block(x: f64, y: f64, z: f64, w: f64, d: f64, h: f64) -> Solid {
        let corner = V::new(x, y, z);
        Solid::cube(corner, corner + V::new(w, d, h))
    }

    fn prism(points: &[V], v: V) -> Result<Solid> {
        Ok(Solid::extrude(&Edge::polygon(points)?, v)?)
    }

    // Select straight stock edges by their endpoints, before boolean operations.
    fn along(e: &Edge, axis: V) -> bool {
        (e.end_point() - e.start_point()).cross(axis).length() < 1e-7
    }

    fn rail(r: f64, end: f64, top: f64) -> Result<Solid> {
        let p = |y, z| V::new(r, y, z);
        let wall = prism(
            &[
                p(3., top),
                p(3., 2.25),
                p(end, 2.25),
                p(end, top),
                p(end - 11., top),
                p(end - 11., 8.5),
                p(14., 8.5),
                p(14., top),
            ],
            V::X * 4.,
        )?;
        let wall = wall.fillet_edges(
            2.,
            wall.iter_edge().filter(|e| {
                let a = e.start_point();
                along(e, V::X) && a.z > 6.25 && a.y > 4.
            }),
        )?;
        Ok(wall.fillet_edges(
            0.85,
            wall.iter_edge()
                .filter(|e| along(e, V::Y) && (e.start_point().z - top).abs() < 1e-7),
        )?)
    }

    fn stop(r: f64, y: f64, h: f64) -> Result<Solid> {
        let s = block(r - 11.5, y, DECK - 1., 12., STOP, h + 1.);
        let top = |e: &Edge| (e.start_point().z - DECK - h).abs() < 1e-7;
        let s = s.fillet_edges(2., s.iter_edge().filter(|e| along(e, V::Y) && top(e)))?;
        Ok(s.fillet_edges(0.8, s.iter_edge().filter(|e| along(e, V::X) && top(e)))?)
    }

    fn holes(holder: &Holder) -> Result<Vec<Solid>> {
        let mut cuts = vec![];
        let mid = holder.mid();
        let (pitch, shift) = match holder.device {
            Device::Nuc7 => (90.8, 0.),
            Device::Nuc8 => (90.85, 0.475),
        };
        for i in SIDES {
            for j in SIDES {
                let p = V::new(i * 47.5, mid + shift + j * pitch / 2., -1.);
                cuts.push(
                    Solid::cylinder(6.25 + holder.foot_clearance, V::Z * (DECK + 2.)).translate(p),
                );
            }
        }
        if let Some(recess) = holder.hold_downs {
            for y in holder.screw_positions() {
                cuts.extend(recess.cutters(y));
            }
        }
        if holder.ventilation {
            // Stagger the windows around the screw spine and bottom-cover apertures.
            for (x, y, w, d) in [
                (-32., -20., 18., 39.),
                (-12., -20., 13., 39.),
                (9., -20., 11., 39.),
                (30., -20., 24., 39.),
                (-32., 23., 18., 36.),
                (-16., 23., 8., 36.),
                (5.5, 26., 13., 24.),
                (26., 23., 18., 36.),
            ] {
                let v = block(x - w / 2., mid + y - d / 2., -1., w, d, DECK + 2.);
                cuts.push(v.fillet_edges(3., v.iter_edge().filter(|e| along(e, V::Z)))?);
            }
        }
        Ok(cuts)
    }

    // The mating face is X=0 here; extend towards positive X and mirror the nut side.
    fn joint(left: bool) -> Result<Solid> {
        let p = |y, z| V::new(0., y, z);
        let k = std::f64::consts::FRAC_1_SQRT_2;
        let profile = [
            Edge::arc_3pts(p(4., 1.), p(7. - 3. * k, 1. + 3. * k), p(7., 4.))?,
            Edge::line(p(7., 4.), p(36., 4.))?,
            Edge::arc_3pts(p(36., 4.), p(36. + 8. * k, 12. - 8. * k), p(44., 12.))?,
            Edge::line(p(44., 12.), p(44., 32.5))?,
            Edge::arc_3pts(p(44., 32.5), p(36. + 8. * k, 32.5 + 8. * k), p(36., 40.5))?,
            Edge::line(p(36., 40.5), p(7., 40.5))?,
            Edge::arc_3pts(p(7., 40.5), p(7. - 3. * k, 43.5 - 3. * k), p(4., 43.5))?,
            Edge::line(p(4., 43.5), p(4., 1.))?,
        ];
        let flange = Solid::extrude(&profile, V::X * 15.)?;
        // The root flares from 6 to 15 mm. Clear a tool path to the forward seat.
        let relief = Solid::cylinder(9., V::Z * 46.).translate(V::new(15., 13., 0.));
        let trim = block(6., 13., 0., 10., 32., 45.);
        let access = Solid::cylinder(6., V::X * 10.).translate(V::new(6., 13., 22.25));
        let mut cuts = vec![relief, trim, access];
        for (y, z) in [(13., 22.25), (36., 12.), (36., 32.5)] {
            cuts.push(Solid::cylinder(2.6, V::X * 8.).translate(V::new(-1., y, z)));
            cuts.push(if left {
                let radius = 7.9 / 3f64.sqrt();
                let points: [V; 6] = std::array::from_fn(|i| {
                    let a = i as f64 * std::f64::consts::PI / 3.;
                    V::new(1.4, y + radius * a.cos(), z + radius * a.sin())
                });
                prism(&points, V::X * 5.)?
            } else {
                Solid::cylinder(4.75, V::X * 3.).translate(V::new(3.4, y, z))
            });
        }
        let mut part = &flange - &cuts[0];
        for c in &cuts[1..] {
            part = part - c;
        }
        Ok(part.build()?.clean()?)
    }

    fn panel(r: f64, top: f64, side: Side) -> Result<Solid> {
        let tray = side == Side::Tray;
        let half = if tray { r + 4. } else { BAY };
        let h = if tray { top } else { 44.5 };
        let mut face = block(-half, 0., 0., 2. * half, 4., h);
        if !tray {
            face = face.fillet_edges(
                5.,
                face.iter_edge()
                    .filter(|e| along(e, V::Y) && e.start_point().x > 0.),
            )?;
        }
        let front = face.iter_edge().filter(|e| {
            e.start_point().y.abs() < 1e-7
                && e.end_point().y.abs() < 1e-7
                && (!tray || (along(e, V::X) && e.start_point().z < 1.))
        });
        let face = face.chamfer_edges(0.4, front)?;
        let opening = block(-r, -1., DECK, 2. * r, 6., 41.);
        if tray {
            return Ok((&face - &opening).build()?);
        }
        let left = side == Side::Left;
        let flange = joint(left)?.translate(-BAY * V::X);
        let slot = |z| -> Result<Solid> {
            let p = |x, h| V::new(x - BAY, -1., z + h);
            let (a, b, r) = (230.112, 236.612, 3.25);
            Ok(Solid::extrude(
                &[
                    Edge::line(p(a, -r), p(b, -r))?,
                    Edge::arc_3pts(p(b, -r), p(b + r, 0.), p(b, r))?,
                    Edge::line(p(b, r), p(a, r))?,
                    Edge::arc_3pts(p(a, r), p(a - r, 0.), p(a, -r))?,
                ],
                V::Y * 6.,
            )?)
        };
        let panel = (&face + &flange - &opening - &slot(6.375)? - &slot(38.125)?).build()?;
        Ok(if left {
            panel.mirror(V::ZERO, V::X)
        } else {
            panel
        })
    }

    fn holder(input: &Holder) -> Result<Solid> {
        let r = input.device.dimensions()[0] / 2. + input.side_clearance;
        let end = 2. * input.mid();
        let top = DECK + input.post_height;
        let deck = block(-r - 4., 3., 0., 2. * r + 8., end - 3., DECK);
        let face = panel(r, top, input.side)?;
        let mut stock = vec![
            rail(r, end, top)?,
            stop(r, 0., 6.)?,
            stop(r, end - STOP, 12.)?,
        ];
        if input.side != Side::Tray {
            let a = V::new(r + 1., 3., 0.);
            stock.push(prism(&[a, a + 28. * V::X, a + 41. * V::Y], 8.25 * V::Z)?);
        }
        let opposite: Vec<_> = stock.iter().map(|b| b.mirror(V::ZERO, V::X)).collect();
        let mut shape = &deck + &face;
        for extra in stock.iter().chain(&opposite) {
            shape = shape + extra;
        }
        let cuts = holes(input)?;
        for cut in &cuts {
            shape = shape - cut;
        }
        Ok(shape.build()?.clean()?)
    }

    impl Rack {
        fn recess(&self) -> Recess {
            Recess {
                diameter: self.recess_diameter,
                depth: self.recess_depth,
            }
        }
    }

    // At most one ring definition and one envelope per device in a rack.
    // Repeated occurrences don't need a second cache lookup.
    fn shared(
        a: &mut Assembly,
        slot: &mut Option<usize>,
        build: impl FnOnce() -> Result<Part>,
    ) -> Result<usize> {
        if let Some(index) = *slot {
            return Ok(index);
        }
        let index = a.add(build()?);
        *slot = Some(index);
        Ok(index)
    }

    impl Build for Rack {
        const MANUFACTURING: Option<cad_kit::ManufacturingPolicy> =
            Some(cad_kit::Manufacturing::standalone);
        fn build(&self) -> Result<Assembly> {
            self.build_cached(&mut BuildCache::default())
        }

        fn build_cached(&self, cache: &mut BuildCache) -> Result<Assembly> {
            let bays: &[_] = match self.layout {
                Layout::Paired => &[(Side::Left, self.device), (Side::Right, self.right_device)],
                Layout::Left => &[(Side::Left, self.device)],
                Layout::Right => &[(Side::Right, self.device)],
                Layout::Tray => &[(Side::Tray, self.device)],
                Layout::Coupon => return Ok(Assembly::single(self.recess().coupon(cache)?)),
            };
            let mut a = Assembly::default();
            let mut rings = None;
            let (mut nuc7, mut nuc8) = (None, None);
            for &(side, device) in bays {
                let x = side.x();
                let holder = Holder::new(self, side, device);
                let part = a.add(holder.part(cache)?);
                a.place(part, Pose::at(x, 0., 0.));

                let spaced = self.hold_downs && self.spacers && device == Device::Nuc8;
                if spaced {
                    let ring = shared(&mut a, &mut rings, || BEH.part(cache))?;
                    for y in holder.screw_positions() {
                        a.place(ring, Pose::at(x, y, DECK));
                    }
                }
                if self.show_devices {
                    let slot = match device {
                        Device::Nuc7 => &mut nuc7,
                        Device::Nuc8 => &mut nuc8,
                    };
                    let envelope = Envelope {
                        device,
                        gap: if spaced { BEH.height } else { 0. },
                    };
                    let case = shared(&mut a, slot, || envelope.part(cache))?;
                    a.place(case, Pose::at(x, holder.mid(), DECK));
                }
            }
            Ok(a)
        }
    }

    #[cfg(test)]
    mod checks {
        use super::*;
        use cad_kit::{Job, Quality};
        use parameters::Design;
        use std::collections::HashSet;

        // OCCT bounds include fillet control points up to 0.165 mm outside
        // the part. Use actual tessellation vertices for envelope checks.
        fn closed_mesh(body: &Solid) -> [V; 2] {
            let mesh = Solid::mesh([body], Quality::Manufacturing.tessellation()).unwrap();
            let key = |i: usize| {
                mesh.vertices[i]
                    .as_vec3()
                    .to_array()
                    .map(|x| if x.abs() < 1e-8 { 0 } else { x.to_bits() })
            };
            let mut directed = HashSet::new();
            for &[i, j, k] in mesh.indices.as_chunks::<3>().0 {
                for (a, b) in [(i, j), (j, k), (k, i)] {
                    assert_ne!(key(a), key(b));
                    assert!(directed.insert((key(a), key(b))));
                }
            }
            assert!(directed.iter().all(|&(a, b)| directed.contains(&(b, a))));
            mesh.vertices.iter().fold(
                [V::splat(f64::INFINITY), V::splat(f64::NEG_INFINITY)],
                |[lo, hi], &p| [lo.min(p), hi.max(p)],
            )
        }

        fn clear(body: &Solid, tool: Solid) {
            assert!(
                (body * &tool).build_vec().unwrap().is_empty(),
                "interference at {:?}",
                tool.bounding_box()
            );
        }

        fn cached(
            rack: &Rack,
            revision: u32,
            cache: &mut BuildCache,
            builds: usize,
            hits: usize,
        ) -> Job {
            let job = Job::generate_cached::<Rack>(
                &Design::new(rack),
                revision,
                Quality::Interactive,
                || 0.,
                cache,
            )
            .unwrap();
            let stats = &job.manifest["cache"];
            assert_eq!(stats["solid_builds"], builds);
            assert_eq!(stats["solid_hits"], hits);
            assert_eq!(stats["mesh_hits"], hits);
            assert_eq!(job.assembly.parts.len(), builds + hits);
            assert!(
                job.scene
                    .bodies()
                    .iter()
                    .all(|body| body.mesh.revision == revision)
            );
            job
        }

        fn compare_clean(job: &Job) {
            let clean = Job::generate::<Rack>(&job.design, 1, Quality::Interactive, || 0.).unwrap();
            assert_eq!(clean.manifest["cache"]["solid_hits"], 0);
            assert_eq!(job.manifest["instances"], clean.manifest["instances"]);
            assert_eq!(job.manifest["triangles"], clean.manifest["triangles"]);
            assert_eq!(job.assembly.parts.len(), clean.assembly.parts.len());
            for (p, q) in job.assembly.parts.iter().zip(&clean.assembly.parts) {
                assert_eq!(p.id, q.id);
                assert_eq!(p.name, q.name);
                assert_eq!(p.reference, q.reference);
                assert!((p.solid.volume() - q.solid.volume()).abs() < 1e-5);
                assert!(p.solid.center().distance(q.solid.center()) < 1e-6);
            }
        }

        #[test]
        fn asymmetric_edits_and_shared_clearance() {
            let mut cache = BuildCache::default();
            let mut rack = Rack::default();
            let first = cached(&rack, 1, &mut cache, 2, 0);
            rack.device = Device::Nuc8;
            let changed = cached(&rack, 2, &mut cache, 1, 1);
            compare_clean(&changed);
            // Inside the NUC7 rail, just clear of the wider NUC8 rail.
            let probe = V::new(58., 60., 7.);
            assert!(first.assembly.parts[0].solid.contains(probe));
            assert!(!changed.assembly.parts[0].solid.contains(probe));

            rack.device = Device::Nuc7;
            let restored = cached(&rack, 3, &mut cache, 0, 2);
            assert!(restored.assembly.parts[0].solid.contains(probe));
            assert_eq!(restored.manifest["instances"], first.manifest["instances"]);
            for (old, new) in first.scene.bodies().iter().zip(restored.scene.bodies()) {
                assert_eq!(old.mesh.positions, new.mesh.positions);
            }

            rack.side_clearance = 0.45;
            let wider = cached(&rack, 4, &mut cache, 2, 0);
            for (i, x) in [57.8, 58.8].into_iter().enumerate() {
                let rail = V::new(x, 60., 7.);
                assert!(restored.assembly.parts[i].solid.contains(rail));
                assert!(!wider.assembly.parts[i].solid.contains(rail));
            }
            // The individual right half takes `device`, at the paired pose.
            rack.layout = Layout::Right;
            rack.device = Device::Nuc8;
            rack.right_device = Device::Nuc7;
            let right = cached(&rack, 5, &mut cache, 0, 1);
            assert_eq!(right.assembly.parts[0].id, "right");
            assert_eq!(right.assembly.instances[0].pose, Pose::at(120.65, 0., 0.));
        }

        // Read signed volume from the packed binary STL independently of OCCT.
        fn stl(job: &Job) -> (usize, f64) {
            let bytes = job.export("stl", None).unwrap();
            let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
            assert_eq!(bytes.len(), 84 + 50 * count);
            let mut volume = 0.;
            for tri in bytes[84..].as_chunks::<50>().0 {
                let point = |offset: usize| {
                    V::from_array(
                        [offset, offset + 4, offset + 8]
                            .map(|i| f32::from_le_bytes(tri[i..i + 4].try_into().unwrap()) as f64),
                    )
                };
                volume += point(12).dot(point(24).cross(point(36))) / 6.;
            }
            (count, volume)
        }

        #[test]
        fn repeated_spacers_envelopes_and_exports() {
            let mut cache = BuildCache::default();
            let mut rack = Rack {
                device: Device::Nuc8,
                spacers: true,
                show_devices: true,
                ..Rack::default()
            };
            let clean = cached(&rack, 1, &mut cache, 4, 0);
            rack.spacers = false;
            let bare = cached(&rack, 2, &mut cache, 1, 2);
            let underside = V::new(0., 0., 0.6);
            let envelope = |job: &Job| {
                job.assembly
                    .parts
                    .iter()
                    .find(|p| p.id == "nuc8")
                    .unwrap()
                    .solid
                    .contains(underside)
            };
            assert!(envelope(&bare));
            assert!(!envelope(&clean));
            rack.spacers = true;
            let restored = cached(&rack, 3, &mut cache, 0, 4);
            assert!(!envelope(&restored));
            assert!(restored.export("step", Some("nuc8")).is_err());
            assert_eq!(restored.manifest["instances"], clean.manifest["instances"]);

            // Two different flanges, four loose rings, no reference boxes.
            let step = restored.export("step", None).unwrap();
            let solids = Solid::read_step(&mut step.as_slice(), Default::default()).unwrap();
            assert_eq!(solids.len(), 6);
            let mut volume = 0.;
            for instance in &clean.assembly.instances {
                let part = &clean.assembly.parts[instance.part];
                if part.reference {
                    continue;
                }
                let center = instance.pose.point(part.solid.center());
                let body = solids
                    .iter()
                    .find(|s| s.center().distance(center) < 0.001)
                    .unwrap();
                assert!((body.volume() - part.solid.volume()).abs() < 0.1);
                volume += part.solid.volume();
                if part.id != "spacer" {
                    let sign = center.x.signum();
                    assert_eq!(body.contains(V::new(sign * 2., 36., 15.)), sign > 0.);
                    assert!(!body.contains(V::new(sign * 239.8, 2., 6.375)));
                    assert!(body.contains(V::new(sign * 240., 2., 6.375)));
                }
            }
            let (n, v) = stl(&restored);
            let (clean_n, clean_v) = stl(&clean);
            assert_eq!(n, clean_n);
            assert!(n > restored.manifest["triangles"].as_u64().unwrap() as usize);
            assert!((v - clean_v).abs() < 0.01);
            assert!((v / volume - 1.).abs() < 0.001);

            rack.end_clearance = 0.6;
            let moved = cached(&rack, 4, &mut cache, 2, 2);
            compare_clean(&moved);
            for (a, b) in clean
                .assembly
                .instances
                .iter()
                .zip(&moved.assembly.instances)
            {
                let dy = b.pose.translation[1] - a.pose.translation[1];
                let part = &clean.assembly.parts[a.part];
                let expected = if part.reference || part.id == "spacer" {
                    0.3
                } else {
                    0.
                };
                assert!((dy - expected).abs() < 1e-9);
            }
        }

        #[test]
        fn holder_keys_include_only_active_machining_inputs() {
            let left = |r: &Rack| key("holder-v1", &Holder::new(r, Side::Left, r.device)).unwrap();
            let original = Rack::default();
            let edits: [fn(&mut Rack); 8] = [
                |r| r.side_clearance = r.side_clearance.next_up(),
                |r| r.end_clearance = 0.4,
                |r| r.foot_clearance = 0.5,
                |r| r.ventilation = false,
                |r| r.post_height = 29.,
                |r| r.hold_downs = false,
                |r| r.recess_diameter = 7.,
                |r| r.recess_depth = 2.2,
            ];
            for edit in edits {
                let mut changed = original.clone();
                edit(&mut changed);
                assert_ne!(left(&original), left(&changed));
            }
            let mut disabled = Rack {
                hold_downs: false,
                ..original
            };
            let before = left(&disabled);
            disabled.recess_diameter = 7.;
            disabled.recess_depth = 2.2;
            disabled.show_devices = true;
            disabled.spacers = true;
            disabled.right_device = Device::Nuc7;
            assert_eq!(before, left(&disabled));
        }

        #[test]
        fn coupon_reuses_only_the_recess_and_separates_mesh_quality() {
            let mut rack = Rack {
                layout: Layout::Coupon,
                ..Rack::default()
            };
            let mut cache = BuildCache::default();
            let first = cached(&rack, 1, &mut cache, 1, 0);
            rack.post_height = 22.;
            let fine = Job::generate_cached::<Rack>(
                &Design::new(&rack),
                2,
                Quality::Manufacturing,
                || 0.,
                &mut cache,
            )
            .unwrap();
            assert_eq!(fine.manifest["cache"]["solid_hits"], 1);
            assert_eq!(fine.manifest["cache"]["solid_builds"], 0);
            assert_eq!(fine.manifest["cache"]["mesh_hits"], 0);
            assert!(
                fine.scene.bodies()[0].mesh.triangles.len()
                    > first.scene.bodies()[0].mesh.triangles.len()
            );

            rack.hold_downs = false;
            assert!(
                Job::generate_cached::<Rack>(
                    &Design::new(&rack),
                    3,
                    Quality::Interactive,
                    || 0.,
                    &mut cache,
                )
                .is_err()
            );
            rack.hold_downs = true;
            cached(&rack, 4, &mut cache, 0, 1);
            rack.recess_depth = 2.4;
            let deeper = cached(&rack, 5, &mut cache, 1, 0);
            let probe = V::new(3., 0., 2.2);
            assert!(first.assembly.parts[0].solid.contains(probe));
            assert!(!deeper.assembly.parts[0].solid.contains(probe));
        }

        #[test]
        fn tray_fit_and_openings() {
            for (device, w, d, pitch, shift, vol) in [
                (Device::Nuc7, 115., 111., 90.80, 0., 58832.15),
                (Device::Nuc8, 117., 112., 90.85, 0.475, 60686.37),
            ] {
                let rack = Rack {
                    layout: Layout::Tray,
                    device,
                    ..Rack::default()
                };
                let a = rack.build().unwrap();
                let body = &a.parts[0].solid;
                let [lo, hi] = closed_mesh(body);
                assert!((hi - lo).abs_diff_eq(V::new(w + 8.4, d + 9., 33.), 0.01));
                assert!((body.volume() - vol).abs() < 3., "{}", body.volume());
                let mid = d / 2. + 4.5;
                clear(body, block(-w / 2., 4.5, 5., w, d, 50.));
                clear(body, block(-48., -16., 13.25, 96., 22., 44.));
                clear(body, block(-45., d + 3.5, 10.25, 90., 25., 47.));
                clear(body, block(-18., d + 3.5, 12.25, 36., 25., 11.));
                for sign in SIDES {
                    let r = w / 2. + 0.2;
                    clear(
                        body,
                        block(
                            sign * (w / 2. + 19.) - 20.,
                            mid - 42.5,
                            9.75,
                            40.,
                            88.,
                            47.5,
                        ),
                    );
                    for delta in [-0.01, 0.01] {
                        assert_eq!(
                            body.contains(V::new(sign * (r + delta), mid, 7.)),
                            delta > 0.
                        );
                        assert_eq!(
                            body.contains(V::new(52., mid + sign * (d / 2. + 0.3 + delta), 7.)),
                            delta > 0.
                        );
                    }
                    for row in SIDES {
                        let c = V::new(sign * 47.5, mid + shift + row * pitch / 2., 2.);
                        for ray in [V::X, -V::X, V::Y, -V::Y] {
                            assert!(!body.contains(c + 6.64 * ray));
                            assert!(body.contains(c + 6.66 * ray));
                        }
                    }
                    let y = mid + sign * 42.5;
                    for (z, r) in [(1.99, 3.25), (2.01, 2.1), (4.99, 2.1)] {
                        assert!(!body.contains(V::new(r - 0.01, y, z)));
                        assert!(body.contains(V::new(r + 0.01, y, z)));
                    }
                }
                for (x, y, w, d) in [
                    (32.2, -24.6, 8.1, 8.7),
                    (19.7, -24.6, 9.6, 10.2),
                    (2.2, 28.4, 8.1, 8.7),
                    (-38.3, 26.9, 9.6, 10.2),
                ] {
                    clear(body, block(x, mid + y, -1., w, d, 10.));
                }
            }
        }

        #[test]
        fn pair_and_joint() {
            let a = Rack::default().build().unwrap();
            assert_eq!(a.instances.len(), 2);
            for (instance, sign, volume, depth) in [
                (a.instances[0], -1., 95067.13, 120.),
                (a.instances[1], 1., 96631.35, 121.),
            ] {
                let body = instance.pose.apply(a.parts[instance.part].solid.shallow());
                let [lo, hi] = closed_mesh(&body);
                assert!((hi - lo).abs_diff_eq(V::new(241.3, depth, 44.5), 0.01));
                assert!((lo.x + hi.x - sign * 241.3).abs() < 0.01);
                assert!((body.volume() - volume).abs() < 1., "{}", body.volume());
                for z in [6.375, 38.125] {
                    assert!(!body.contains(V::new(sign * 239.8, 2., z)));
                    assert!(body.contains(V::new(sign * 240., 2., z)));
                }
                assert!(!body.contains(V::new(sign * 2., 22., 3.99)));
                assert!(body.contains(V::new(sign * 2., 22., 4.01)));
                for (y, z) in [(13., 22.25), (36., 12.), (36., 32.5)] {
                    let inside = |x, h| body.contains(V::new(sign * x, y, z + h));
                    assert!(!inside(1., 2.59) && inside(1., 2.61));
                    let (lip, rad) = if sign < 0. { (1.4, 3.95) } else { (3.4, 4.75) };
                    assert!(inside(lip - 0.01, 3.) && !inside(lip + 0.01, 3.));
                    assert!(!inside(5., rad - 0.01) && inside(5., rad + 0.01));
                }
            }
        }

        #[test]
        fn options_and_spacers() {
            let rack = Rack {
                device: Device::Nuc8,
                spacers: true,
                show_devices: true,
                side_clearance: 0.8,
                end_clearance: 0.8,
                foot_clearance: 0.9,
                post_height: 32.,
                recess_diameter: 8.,
                recess_depth: 2.5,
                ..Rack::default()
            };
            let a = rack.build().unwrap();
            assert_eq!((a.parts.len(), a.instances.len()), (4, 8));
            let ring = a.parts.iter().position(|p| p.id == "spacer").unwrap();
            let volume = std::f64::consts::PI * (4.5 * 4.5 - 2.1 * 2.1) * 1.2;
            assert!((a.parts[ring].solid.volume() - volume).abs() < 1e-4);
            for x in [-120.65, 120.65] {
                for y in [18.5, 103.5] {
                    assert!(
                        a.instances
                            .iter()
                            .any(|i| i.part == ring && i.pose == Pose::at(x, y, 5.))
                    );
                }
            }
            assert_eq!(
                a.instances
                    .iter()
                    .filter(|i| a.parts[i.part].reference)
                    .count(),
                2
            );
            let r = Rack {
                layout: Layout::Tray,
                ventilation: false,
                hold_downs: false,
                side_clearance: 0.1,
                end_clearance: 0.1,
                foot_clearance: 0.1,
                post_height: 20.,
                ..Rack::default()
            };
            let a = r.build().unwrap();
            let body = &a.parts[0].solid;
            assert!(body.contains(V::new(0., 17.3, 4.)));
            assert!(body.contains(V::new(30., 39.8, 2.)));
            assert!(!body.contains(V::new(47.5, 14.4, 2.)));
            let r = Rack {
                layout: Layout::Coupon,
                ..Rack::default()
            };
            let a = r.build().unwrap();
            let volume = 1600. - std::f64::consts::PI * (3. * 2.1 * 2.1 + 2. * 3.25 * 3.25);
            assert!((a.parts[0].solid.volume() - volume).abs() < 1e-4);
        }
    }
}
