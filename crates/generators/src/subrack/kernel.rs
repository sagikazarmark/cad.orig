use super::*;
use anyhow::Result;
use cad_kit::{Assembly, Build, BuildCache, Part, Pose};
use cadrum::{DVec3 as V, Solid};

impl Build for Subrack {
    fn prototype_parts(&self) -> Option<&'static [&'static str]> {
        self.coupon.then_some(SPECIMENS)
    }

    fn build(&self) -> anyhow::Result<Assembly> {
        self.build_cached(&mut BuildCache::default())
    }
    fn build_cached(&self, cache: &mut BuildCache) -> anyhow::Result<Assembly> {
        self.layout()
            .map_err(|issues| anyhow::anyhow!("{issues:?}"))?
            .document
            .build_cached(cache)
    }
}

fn block(x: f64, y: f64, z: f64, w: f64, d: f64, h: f64) -> Solid {
    let a = V::new(x, y, z);
    Solid::cube(a, a + V::new(w, d, h))
}

fn screw(x: f64, diameter: u8) -> Solid {
    Solid::cylinder(f64::from(diameter) / 20., V::Y * 12.).translate(V::new(x, -3., -4.5))
}

fn rail(bore: u8, short: bool) -> Result<Solid> {
    let (blank, n, x) = if short {
        (block(0., 0., -9.5, 60., 2., 10.), 11, 5.)
    } else {
        (block(0., 0., -8.5, 420., 2., 8.5), 84, 2.5)
    };
    let holes: Vec<_> = (0..n).map(|j| screw(x + 5. * f64::from(j), bore)).collect();
    let mut cut = &blank - &holes[0];
    for hole in &holes[1..] {
        cut = cut - hole;
    }
    Ok(cut.build()?)
}

fn head(nut: u8, bore: u8) -> Result<Solid> {
    let side = f64::from(nut) / 10.;
    let blank = block(-5., 0., -8., 10., 3.7, 8.);
    let pocket = block(-side / 2., -1., -4.5 - side / 2., side, 3.1, side);
    Ok((&blank - &pocket - &screw(0., bore)).build()?)
}

fn rib(length: f64) -> Solid {
    block(-1.2, 0., 0., 2.4, length, 1.5)
}

fn channel(width: u8, length: f64) -> Solid {
    let w = f64::from(width) / 10.;
    block(-w / 2., 0., -1., w, length + 1., 2.8)
}

fn carrier(slots: u8, opening: u8, bore: u8) -> Result<Solid> {
    // Local x=0 on the guide; a 2 mm front flange drops below the
    // bearing, leaving the full underside channel open from the rear.
    let w = 5. * f64::from(slots) - 1.;
    let deck = block(-7., 0., 0., w, 150., 5.);
    let flange = block(-7., -2., -8., w, 2., 13.);
    Ok(
        (&deck + &flange - &channel(opening, 150.) - &screw(0., bore))
            .build()?
            .clean()?,
    )
}

impl Build for Shape {
    fn build(&self) -> Result<Assembly> {
        use Shape::*;
        let body = match *self {
            Rail { bore } => rail(bore, false)?,
            Gauge { bore } => rail(bore, true)?,
            Bearing { frame } => {
                let h = if frame == Frame::Reinforced3U {
                    8.5
                } else {
                    34.
                };
                // Leave the entire 4.7-deep well behind the fixed face free.
                block(0., 6.7, -h, 420., 143.3, h)
            }
            Upper { frame } => block(
                0.,
                0.,
                120.,
                420.,
                150.,
                if frame == Frame::Reinforced3U {
                    4.
                } else {
                    23.
                },
            ),
            Guide { nut, bore } => (&head(nut, bore)? + &rib(148.))
                .build()?
                .translate(V::Y * 2.),
            Deck {
                slots,
                channel,
                bore,
            } => carrier(slots, channel, bore)?,
            Device { width } => block(-f64::from(width) / 2., 0., 0., f64::from(width), 140., 110.),
            Head { nut, bore } => head(nut, bore)?,
            Key => {
                let base = block(0., 0., 0., 20., 60., 3.);
                let stop = block(0., 47., 3., 20., 13., 3.);
                (&base + &rib(47.).translate(V::new(10., 0., 3.)) + &stop)
                    .build()?
                    .clean()?
            }
            Slide { channel: w } => {
                (&block(-10., 0., 0., 20., 32., 5.) - &channel(w, 32.)).build()?
            }
        };
        let color = match self {
            Guide { .. } | Key | Head { .. } => [0.10, 0.68, 0.61],
            Rail { .. } | Gauge { .. } => [0.36, 0.43, 0.55],
            _ => [0.21, 0.52, 0.82],
        };
        let mut part = Part::new(&self.id(), Self::NAME, body, color);
        if matches!(self, Gauge { .. } | Head { .. } | Rail { .. }) {
            // -Y (aisle, open pocket) becomes +Z.
            part = part.print(Pose {
                rotation: [-90., 0., 0.],
                ..Default::default()
            });
        }
        Ok(Assembly::single(part))
    }
}
