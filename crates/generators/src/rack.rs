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
    pub device: Device,
    /// Second bay, viewed from the front.
    #[schemars(extend("x-visible-if"={"layout":"paired"}))]
    pub right_device: Device,
    /// Free space on each side of the case.
    #[schemars(range(min=0.1, max=0.8), extend("x-unit"="mm", "x-step"=0.05, "x-slider"=true))]
    pub side_clearance: f64,
    /// Gap between the case and each end stop.
    #[schemars(range(min=0.1, max=0.8), extend("x-unit"="mm", "x-step"=0.05))]
    pub end_clearance: f64,
    /// Radial allowance around each 12.5 mm foot.
    #[schemars(range(min=0.1, max=0.9), extend("x-unit"="mm", "x-step"=0.05))]
    pub foot_clearance: f64,
    /// Cut eight rounded ventilation openings through the deck.
    pub ventilation: bool,
    /// Include the two M3 chassis screw paths and recessed seats.
    pub hold_downs: bool,
    /// Add two loose rings per NUC8. Measure the chassis recess first.
    #[schemars(extend("x-visible-if"={"hold_downs":true}))]
    pub spacers: bool,
    /// Include nominal case envelopes. Toggle them in the parts list.
    pub show_devices: bool,
    /// Height above the deck at all four corners.
    #[schemars(range(min=20, max=32), extend("x-unit"="mm", "x-step"=1, "x-advanced"=true))]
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
        for (path, value, min, max) in [
            ("/side_clearance", self.side_clearance, 0.1, 0.8),
            ("/end_clearance", self.end_clearance, 0.1, 0.8),
            ("/foot_clearance", self.foot_clearance, 0.1, 0.9),
            ("/post_height", self.post_height, 20., 32.),
            ("/recess_diameter", self.recess_diameter, 6., 8.),
            ("/recess_depth", self.recess_depth, 1.7, 2.5),
        ] {
            if !(min..=max).contains(&value) {
                d.push(Diagnostic::error(
                    path,
                    "range",
                    format!("Use {min} to {max} mm."),
                ));
            }
        }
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
    use anyhow::{Result, ensure};
    use cad_kit::{Assembly, Build, Part, Pose};
    use cadrum::{DVec3 as V, Edge, Solid};

    // X right, Y rear, Z up. Each bay is built around its own case centreline.
    const BAY: f64 = 120.65;
    const DECK: f64 = 5.;
    const STOP: f64 = 4.2;
    const SCREWS: [f64; 2] = [-42.5, 42.5];
    const SIDES: [f64; 2] = [-1., 1.];

    struct Seat {
        width: f64,
        depth: f64,
        height: f64,
        pitch: f64,
        shift: f64,
        radius: f64,
        mid: f64,
    }
    impl Seat {
        fn new(rack: &Rack, device: Device) -> Self {
            let (width, depth, height, pitch, shift) = match device {
                Device::Nuc7 => (115., 111., 47., 90.8, 0.),
                Device::Nuc8 => (117., 112., 48.9, 90.85, 0.475),
            };
            Self {
                width,
                depth,
                height,
                pitch,
                shift,
                radius: width / 2. + rack.side_clearance,
                mid: STOP + rack.end_clearance + depth / 2.,
            }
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

    fn screw_cutters(rack: &Rack, mid: f64) -> [Solid; 2] {
        let a = V::new(0., mid, -1.);
        [
            Solid::cylinder(2.1, V::Z * 7.).translate(a),
            Solid::cylinder(rack.recess_diameter / 2., V::Z * (rack.recess_depth + 1.))
                .translate(a),
        ]
    }

    fn holes(rack: &Rack, s: &Seat) -> Result<Vec<Solid>> {
        let mut cuts = vec![];
        for i in SIDES {
            for j in SIDES {
                let p = V::new(i * 47.5, s.mid + s.shift + j * s.pitch / 2., -1.);
                cuts.push(Solid::cylinder(6.25 + rack.foot_clearance, V::Z * 7.).translate(p));
            }
        }
        if rack.hold_downs {
            for offset in SCREWS {
                cuts.extend(screw_cutters(rack, s.mid + offset));
            }
        }
        if rack.ventilation {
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
                let v = block(x - w / 2., s.mid + y - d / 2., -1., w, d, 7.);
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

    fn panel(r: f64, top: f64, layout: Layout) -> Result<Solid> {
        let tray = layout == Layout::Tray;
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
        let left = layout == Layout::Left;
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

    fn holder(rack: &Rack, s: &Seat, layout: Layout) -> Result<Solid> {
        let r = s.radius;
        let end = 2. * s.mid;
        let top = DECK + rack.post_height;
        let deck = block(-r - 4., 3., 0., 2. * r + 8., end - 3., DECK);
        let face = panel(r, top, layout)?;
        let mut stock = vec![
            rail(r, end, top)?,
            stop(r, 0., 6.)?,
            stop(r, end - STOP, 12.)?,
        ];
        if layout != Layout::Tray {
            let a = V::new(r + 1., 3., 0.);
            stock.push(prism(&[a, a + 28. * V::X, a + 41. * V::Y], 8.25 * V::Z)?);
        }
        let opposite: Vec<_> = stock.iter().map(|b| b.mirror(V::ZERO, V::X)).collect();
        let mut shape = &deck + &face;
        for extra in stock.iter().chain(&opposite) {
            shape = shape + extra;
        }
        let cuts = holes(rack, s)?;
        for cut in &cuts {
            shape = shape - cut;
        }
        Ok(shape.build()?.clean()?)
    }

    impl Build for Rack {
        fn build(&self) -> Result<Assembly> {
            use Layout::*;
            ensure!(
                !self.validate().iter().any(|d| !d.warning),
                "Invalid NUC rack parameters"
            );
            let blue = [0.21, 0.42, 0.64];
            let teal = [0.14, 0.54, 0.52];
            if self.layout == Coupon {
                let plate = block(-10., -8., 0., 20., 16., DECK);
                let [hole, recess] = screw_cutters(self, 0.);
                return Ok(Assembly::single(Part::new(
                    "coupon",
                    "M3 recess coupon",
                    (&plate - &hole - &recess).build()?,
                    blue,
                )));
            }
            let mut a = Assembly::default();
            let bays = match self.layout {
                Paired => vec![(Left, self.device), (Right, self.right_device)],
                single => vec![(single, self.device)],
            };
            let mut rings = None;
            let mut cases = [None, None];
            for (layout, device) in bays {
                let s = Seat::new(self, device);
                let (id, x, color) = match layout {
                    Left => ("left", -BAY, blue),
                    Right => ("right", BAY, teal),
                    _ => ("tray", 0., blue),
                };
                let (label, index) = match device {
                    Device::Nuc7 => ("NUC7", 0),
                    Device::Nuc8 => ("NUC8", 1),
                };
                let name = format!("{label} {id}");
                let part = a.add(Part::new(id, &name, holder(self, &s, layout)?, color));
                a.place(part, Pose::at(x, 0., 0.));
                let spacer = self.hold_downs && self.spacers && device == Device::Nuc8;
                if spacer {
                    if rings.is_none() {
                        let outer = Solid::cylinder(4.5, V::Z * 1.2);
                        let hole = Solid::cylinder(2.1, V::Z * 3.).translate(-V::Z);
                        rings = Some(a.add(Part::new(
                            "spacer",
                            "BEH spacer",
                            (&outer - &hole).build()?,
                            [0.95, 0.61, 0.2],
                        )));
                    }
                    for y in SCREWS {
                        a.place(rings.unwrap(), Pose::at(x, s.mid + y, DECK));
                    }
                }
                if self.show_devices {
                    let case = *cases[index].get_or_insert_with(|| {
                        let gap = if spacer { 1.2 } else { 0. };
                        let envelope = block(
                            -s.width / 2.,
                            -s.depth / 2.,
                            gap,
                            s.width,
                            s.depth,
                            s.height - gap,
                        );
                        a.add(
                            Part::new(
                                if index == 0 { "nuc7" } else { "nuc8" },
                                &format!("{label} envelope"),
                                envelope,
                                [0.34, 0.36, 0.4],
                            )
                            .reference(),
                        )
                    });
                    a.place(case, Pose::at(x, s.mid, DECK));
                }
            }
            Ok(a)
        }
    }

    #[cfg(test)]
    mod checks {
        use super::*;
        use cad_kit::Quality;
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
