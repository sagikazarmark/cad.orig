use super::*;
use crate::LayoutRecipe;
use anyhow::Result;
use cad_kit::{Assembly, Build, BuildCache, Part};
use cadrum::{DVec3 as V, Edge, Solid};

// Each corner centre stays fixed while the radius changes. Equal edge
// order makes each ruled segment either a straight wall or a true taper.
fn section(x: f64, y: f64, z: f64, r: f64) -> Result<Vec<Edge>> {
    let c = [
        V::new(x, y, z),
        V::new(-x, y, z),
        V::new(-x, -y, z),
        V::new(x, -y, z),
    ];
    let n = [V::X, V::Y, -V::X, -V::Y];
    let mut edges = Vec::with_capacity(8);
    for i in 0..4 {
        let j = (i + 1) % 4;
        let end = c[i] + n[j] * r;
        edges.push(Edge::arc_3pts(
            c[i] + n[i] * r,
            c[i] + (n[i] + n[j]).normalize() * r,
            end,
        )?);
        edges.push(Edge::line(end, c[j] + n[j] * r)?);
    }
    Ok(edges)
}
fn profile(x: f64, y: f64, zr: &[(f64, f64)]) -> Result<Solid> {
    let wires = zr
        .iter()
        .map(|&(z, r)| section(x, y, z, r))
        .collect::<Result<Vec<_>>>()?;
    Ok(Solid::loft(&wires, true)?)
}
fn prism(w: f64, d: f64, r: f64, z: f64, top: f64) -> Result<Solid> {
    Ok(Solid::extrude(
        &section(w / 2. - r, d / 2. - r, z, r)?,
        V::Z * (top - z),
    )?)
}
fn cells(width: u8, depth: u8) -> impl Iterator<Item = V> {
    (0..width).flat_map(move |x| (0..depth).map(move |y| V::new(mm(x) + 21., mm(y) + 21., 0.)))
}
fn checked(p: &impl Parameters) -> Result<()> {
    if let Some(d) = p.validate().into_iter().find(|i| !i.warning) {
        anyhow::bail!("{}", d.message);
    }
    Ok(())
}
impl Build for Baseplate {
    const MANUFACTURING: Option<cad_kit::ManufacturingPolicy> =
        Some(cad_kit::Manufacturing::standalone);
    fn build(&self) -> Result<Assembly> {
        checked(self)?;
        let [w, d, h] = self.dimensions();
        let blank = prism(w, d, 4., 0., h)?.translate(V::new(w / 2., d / 2., 0.));
        let socket = profile(
            17.,
            17.,
            &[
                (SEAT, 1.15),
                (SEAT + 0.7, 1.85),
                (SEAT + 2.5, 1.85),
                (h + 0.2, 3.8),
            ],
        )?;
        let holes: Vec<_> = cells(self.width, self.depth)
            .map(|p| socket.clone().translate(p))
            .collect();
        let mut cut = &blank - &holes[0];
        for hole in &holes[1..] {
            cut = cut - hole;
        }
        Ok(Assembly::single(Part::new(
            "plate",
            "PS1 baseplate",
            cut.build()?,
            [0.24, 0.36, 0.52],
        )))
    }
}
impl Build for Bin {
    const MANUFACTURING: Option<cad_kit::ManufacturingPolicy> =
        Some(cad_kit::Manufacturing::standalone);
    fn build(&self) -> Result<Assembly> {
        checked(self)?;
        let [w, d, top] = self.dimensions();
        let h = 7. * f64::from(self.height);
        let blank = prism(w, d, 3.75, FOOT, top)?;
        let foot = profile(17., 17., &[(0., 0.8), (0.8, 1.6), (2.6, 1.6), (FOOT, 3.75)])?;
        let centre = V::new(mm(self.width) / 2., mm(self.depth) / 2., 0.);
        let feet: Vec<_> = cells(self.width, self.depth)
            .map(|p| foot.clone().translate(p - centre))
            .collect();
        let mut join = &blank + &feet[0];
        for f in &feet[1..] {
            join = join + f;
        }
        let mut body: Solid = join.build()?;
        let wall = self.wall;
        let dx = (w - wall) / f64::from(self.columns);
        let dy = (d - wall) / f64::from(self.rows);
        let upper = if self.lip { h - 3. } else { h + 1. };
        let chamber = prism(dx - wall, dy - wall, 3.75 - wall, FOOT + self.floor, upper)?;
        let mut tools = vec![];
        for x in 0..self.columns {
            for y in 0..self.rows {
                tools.push(chamber.clone().translate(V::new(
                    (f64::from(x) + 0.5) * dx - (w - wall) / 2.,
                    (f64::from(y) + 0.5) * dy - (d - wall) / 2.,
                    0.,
                )));
            }
        }
        let mut cut = &body - &tools[0];
        for tool in &tools[1..] {
            cut = cut - tool;
        }
        body = cut.build()?;
        if self.lip {
            let (x, y) = (w / 2. - 3.75, d / 2. - 3.75);
            let support = profile(
                x,
                y,
                &[
                    (upper, 3.75 - wall),
                    (upper + 3.35 - wall, 0.4),
                    (h + 0.1, 0.4),
                ],
            )?;
            let socket = profile(
                x,
                y,
                &[
                    (h, 1.15),
                    (h + 0.7, 1.85),
                    (h + 2.5, 1.85),
                    (top + 0.2, 3.35),
                ],
            )?;
            body = (&body - &support - &socket).build()?;
        }
        Ok(Assembly::single(Part::new(
            "bin",
            "PS1 bin",
            body,
            [0.25, 0.68, 0.64],
        )))
    }
}
impl Build for Layout {
    fn build(&self) -> Result<Assembly> {
        self.build_cached(&mut BuildCache::default())
    }
    fn build_cached(&self, cache: &mut BuildCache) -> Result<Assembly> {
        self.expand()
            .map_err(|e| anyhow::anyhow!("{e:?}"))?
            .document
            .build_cached(cache)
    }
}
