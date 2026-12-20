use super::{Edge, Solid, V, cut};
use anyhow::{Context, Result, ensure};

/// Open-top enclosure. All dimensions in mm; the outside spans (0,0,0)
/// through (width,depth,height). The floor is as thick as the walls.
#[derive(Clone, Copy, Debug)]
pub struct Enclosure {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub wall: f64,
    pub outer_radius: f64,
}

/// L bracket with two upright bores and two adjustable base slots. Both rows
/// are centred on the width. Travel is the distance between slot arc centres.
#[derive(Clone, Copy, Debug)]
pub struct Bracket {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub thickness: f64,
    pub pitch: f64,
    pub diameter: f64,
    pub travel: f64,
}

fn dimensions(values: &[f64]) -> Result<()> {
    ensure!(
        values.iter().all(|v| (0.25..=1000.).contains(v)),
        "each dimension must be finite and in 0.25..=1000 mm"
    );
    Ok(())
}

/// Fillet the four vertical edges before offsetting the walls. Inward
/// shelling retains the outer envelope and reduces the inside corner radii.
pub fn enclosure(p: Enclosure) -> Result<Solid> {
    let Enclosure {
        width: w,
        depth: d,
        height: h,
        wall: t,
        outer_radius: r,
    } = p;
    dimensions(&[w, d, h, t, r])?;
    ensure!(
        h - t >= 0.25 && r - t >= 0.25,
        "wall leaves no cavity or inner radius"
    );
    ensure!(
        w.min(d) - 2. * r >= 0.25,
        "outer radius consumes straight sides"
    );
    let blank = Solid::cube(V::ZERO, V::new(w, d, h));
    let vertical = blank
        .iter_edge()
        .filter(|e| ((e.start_point().z - e.end_point().z).abs() - h).abs() < 1e-6);
    let rounded = blank
        .fillet_edges(r, vertical)
        .context("outer corner fillets")?;
    // Faces belong to the filleted solid. Avoid depending on topology order.
    let top = rounded
        .iter_face()
        .find(|f| (f.center().z - h).abs() < 1e-6)
        .context("missing enclosure top")?;
    rounded.shell(-t, [top]).context("inward enclosure shell")
}

/// Extrude one L profile along X, then cut two pairs of through features.
/// Each tool extends 1 mm beyond both faces of its flange.
pub fn mounting_bracket(p: Bracket) -> Result<Solid> {
    let Bracket {
        width: w,
        depth: d,
        height: h,
        thickness: t,
        pitch,
        diameter,
        travel,
    } = p;
    dimensions(&[w, d, h, t, pitch, diameter, travel])?;
    ensure!(
        pitch - diameter >= 0.25 && w - pitch - diameter >= 0.5,
        "pitch overlaps holes or leaves no side margin"
    );
    ensure!(
        d - t - diameter - travel >= 0.5 && h - t - diameter >= 0.5,
        "holes or slots do not fit the free flange spans"
    );
    let profile = Edge::polygon(&[
        V::ZERO,
        d * V::Y,
        V::new(0., d, t),
        V::new(0., t, t),
        V::new(0., t, h),
        h * V::Z,
        V::ZERO,
    ])?;
    let blank = Solid::extrude(&profile, w * V::X)?;
    let radius = diameter / 2.;
    let mut tools = Vec::with_capacity(4);
    for x in [(w - pitch) / 2., (w + pitch) / 2.] {
        tools.push(Solid::cylinder(radius, (t + 2.) * V::Y).translate(V::new(
            x,
            -1.,
            (h + t) / 2.,
        )));
        let a = V::new(x, (d + t - travel) / 2., -1.);
        let b = a + travel * V::Y;
        let dx = radius * V::X;
        let dy = radius * V::Y;
        let slot = [
            Edge::arc_3pts(a - dx, a - dy, a + dx)?,
            Edge::line(a + dx, b + dx)?,
            Edge::arc_3pts(b + dx, b + dy, b - dx)?,
            Edge::line(b - dx, a - dx)?,
        ];
        tools.push(Solid::extrude(&slot, (t + 2.) * V::Z)?);
    }
    cut(blank, &tools, false)
}

pub(super) const SMALL: Enclosure = Enclosure {
    width: 60.,
    depth: 40.,
    height: 22.,
    wall: 2.,
    outer_radius: 5.,
};
pub(super) const LARGE: Enclosure = Enclosure {
    width: 124.,
    depth: 78.,
    height: 45.,
    wall: 3.5,
    outer_radius: 9.,
};
pub(super) const M4: Bracket = Bracket {
    width: 48.,
    depth: 28.,
    height: 24.,
    thickness: 3.,
    pitch: 32.,
    diameter: 4.5,
    travel: 8.,
};
pub(super) const M6: Bracket = Bracket {
    width: 96.,
    depth: 54.,
    height: 42.,
    thickness: 6.,
    pitch: 64.,
    diameter: 6.6,
    travel: 20.,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn check(s: &Solid, size: V, volume: f64) {
        let [lo, hi] = s.bounding_box();
        assert!(lo.abs_diff_eq(V::ZERO, 0.001) && hi.abs_diff_eq(size, 0.001));
        assert!(
            (s.volume() - volume).abs() < 0.001,
            "{} vs {volume}",
            s.volume()
        );
    }

    #[test]
    fn rounded_walls_and_open_top() {
        for p in [SMALL, LARGE] {
            let s = enclosure(p).unwrap();
            let (w, d, h, t, r) = (p.width, p.depth, p.height, p.wall, p.outer_radius);
            let area =
                |inset: f64| (w - 2. * inset) * (d - 2. * inset) - (4. - PI) * (r - inset).powi(2);
            check(&s, V::new(w, d, h), h * area(0.) - (h - t) * area(t));
            for delta in [-0.005, 0.005] {
                assert_eq!(s.contains(V::new(t + delta, d / 2., h / 2.)), delta < 0.);
                assert_eq!(s.contains(V::new(w / 2., d / 2., t + delta)), delta < 0.);
            }
            assert!(!s.contains(V::new(w / 2., d / 2., h - 0.01)));
        }
    }

    #[test]
    fn bracket_holes_and_slots() {
        for p in [M4, M6] {
            let s = mounting_bracket(p).unwrap();
            let (w, d, h, t) = (p.width, p.depth, p.height, p.thickness);
            let area = w * (d + h - t) - PI * p.diameter.powi(2) - 2. * p.diameter * p.travel;
            check(&s, V::new(w, d, h), t * area);
            for x in [(w - p.pitch) / 2., (w + p.pitch) / 2.] {
                assert!(!s.contains(V::new(x, t / 2., (h + t) / 2.)));
                let end = (d + t + p.travel + p.diameter) / 2.;
                assert!(!s.contains(V::new(x, end - 0.005, t / 2.)));
                assert!(s.contains(V::new(x, end + 0.005, t / 2.)));
            }
        }
    }

    #[test]
    fn invalid_part_dimensions() {
        for p in [
            Enclosure {
                height: f64::NAN,
                ..SMALL
            },
            Enclosure { wall: 0., ..SMALL },
            Enclosure {
                wall: SMALL.outer_radius,
                ..SMALL
            },
            Enclosure {
                outer_radius: SMALL.depth / 2.,
                ..SMALL
            },
            Enclosure {
                height: SMALL.wall,
                ..SMALL
            },
        ] {
            assert!(enclosure(p).is_err(), "{p:?}");
        }
        for p in [
            Bracket {
                thickness: -1.,
                ..M4
            },
            Bracket {
                diameter: f64::INFINITY,
                ..M4
            },
            Bracket {
                pitch: M4.diameter,
                ..M4
            },
            Bracket {
                pitch: M4.width,
                ..M4
            },
            Bracket {
                travel: M4.depth,
                ..M4
            },
            Bracket {
                height: M4.thickness,
                ..M4
            },
        ] {
            assert!(mounting_bracket(p).is_err(), "{p:?}");
        }
    }
}
