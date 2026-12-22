use super::*;
use cad_kit::{Assembly, Build, BuildFailure, Part};
use cadrum::{DVec3 as V, Edge, Solid};

fn obround(w: f64, l: f64, h: f64) -> Result<Solid, cadrum::Error> {
    let c = V::Y * ((l - w) / 2.);
    let r = V::X * (w / 2.);
    let tip = V::Y * (l / 2.);
    let wire = [
        Edge::line(r - c, r + c)?,
        Edge::arc_3pts(r + c, tip, c - r)?,
        Edge::line(c - r, -r - c)?,
        Edge::arc_3pts(-r - c, -tip, r - c)?,
    ];
    Solid::extrude(&wire, V::Z * h)
}

fn profile(d: f64, head: f64, h: f64, depth: f64, taper: bool) -> Result<Solid, cadrum::Error> {
    let a = V::X * (d / 2.);
    let b = V::X * (head / 2.);
    let top = V::Z * h;
    let shoulder = V::Z * (h - depth);
    let mut points = vec![V::ZERO, a, a + shoulder];
    if !taper {
        points.push(b + shoulder);
    }
    points.extend([b + top, top, V::ZERO]);
    let edges = points
        .windows(2)
        .map(|p| Edge::line(p[0], p[1]))
        .collect::<Result<Vec<_>, _>>()?;
    Solid::revolve(&edges, V::ZERO, V::Z, std::f64::consts::TAU)
}

fn rounded(w: f64, d: f64, h: f64, r: f64) -> Result<Solid, cadrum::Error> {
    let c = V::new(w / 2. - r, d / 2. - r, 0.);
    let mut wire = vec![];
    for pair in [V::X, V::Y, -V::X, -V::Y, V::X].windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let o = (a + b) * c;
        wire.push(Edge::line((a - b) * c + a * r, o + a * r)?);
        wire.push(Edge::arc_3pts(
            o + a * r,
            o + (a + b).normalize() * r,
            o + b * r,
        )?);
    }
    Solid::extrude(&wire, V::Z * h)
}

#[derive(Default, Serialize, Debug)]
pub struct Trace {
    pub evaluated: Vec<String>,
    pub kernel_calls: usize,
}

impl Document {
    fn execute(&self, plan: &Explanation, trace: &mut Trace) -> Check<Solid> {
        use Operation::*;
        let mut outputs: BTreeMap<String, Vec<Solid>> = BTreeMap::new();
        let v = |id: &String| plan.values[id].1;
        for id in &plan.active {
            let i = self.history.iter().position(|f| &f.id == id).unwrap();
            let f = &self.history[i];
            trace.evaluated.push(id.clone());
            let path = format!("/history/{i}/op");
            let fail = |code, actual: String| {
                issue(
                    code,
                    &path,
                    id,
                    format!("{actual}, inputs {:?}", f.op.links()),
                    "adjust dimensions or placements for one nonempty solid with effective overlap, or undo",
                )
            };
            let kernel = |e: cadrum::Error| {
                fail(
                    match e {
                        cadrum::Error::NotOne(0) => "build.empty",
                        cadrum::Error::NotOne(_) => "build.multiple",
                        _ => "build.kernel",
                    },
                    e.to_string(),
                )
            };
            // Only solid ports pass this accessor, after structural checks.
            let one = |l: &Link| &outputs[&l.id][0];
            let result = match &f.op {
                SurfaceHole(h) => {
                    let s = h
                        .section(&plan.values)
                        .map_err(|e| fail("shape.hole", e.into()))?;
                    let taper = matches!(h.head, HoleHead::Countersink { .. });
                    let tool = if h.head == HoleHead::Plain {
                        trace.kernel_calls += 1;
                        Solid::cylinder(s.shaft / 2., V::Z * s.tool_height)
                    } else {
                        trace.kernel_calls += if taper { 6 } else { 7 };
                        profile(
                            s.shaft,
                            s.tool_diameter,
                            s.tool_height,
                            s.tool_recess,
                            taper,
                        )
                        .map_err(kernel)?
                    };
                    trace.kernel_calls += 1 + usize::from(h.bottom);
                    let tool = tool.translate(V::Z * s.start);
                    if h.bottom {
                        tool.mirror(V::Z * (s.thickness / 2.), V::Z)
                    } else {
                        tool
                    }
                }
                Box {
                    width,
                    depth,
                    height,
                } => {
                    trace.kernel_calls += 1;
                    let p = V::new(v(width) / 2., v(depth) / 2., 0.);
                    Solid::cube(-p, p + V::Z * v(height))
                }
                RoundedBox {
                    width,
                    depth,
                    height,
                    radius,
                } => {
                    trace.kernel_calls += 9;
                    rounded(v(width), v(depth), v(height), v(radius)).map_err(kernel)?
                }
                Cylinder { diameter, height } => {
                    trace.kernel_calls += 1;
                    Solid::cylinder(v(diameter) / 2., V::Z * v(height))
                }
                Obround {
                    width,
                    length,
                    height,
                } => {
                    trace.kernel_calls += 5;
                    obround(v(width), v(length), v(height)).map_err(kernel)?
                }
                Stepped {
                    diameter,
                    head,
                    height,
                    recess,
                }
                | Tapered {
                    diameter,
                    head,
                    height,
                    recess,
                } => {
                    let taper = matches!(f.op, Tapered { .. });
                    trace.kernel_calls += if taper { 6 } else { 7 };
                    profile(v(diameter), v(head), v(height), v(recess), taper).map_err(kernel)?
                }
                Mirror {
                    input,
                    axis,
                    offset,
                } => {
                    trace.kernel_calls += 1;
                    let normal = [V::X, V::Y, V::Z][*axis as usize];
                    one(input).mirror(normal * v(offset), normal)
                }
                Translate { input, x, y, z } => {
                    trace.kernel_calls += 1;
                    one(input).shallow().translate(V::new(v(x), v(y), v(z)))
                }
                Rotate { input, axis, angle } => {
                    trace.kernel_calls += 1;
                    let dir = match axis {
                        Axis::X => V::X,
                        Axis::Y => V::Y,
                        Axis::Z => V::Z,
                    };
                    one(input)
                        .shallow()
                        .rotate(V::ZERO, dir, v(angle).to_radians())
                }
                RectangularPattern {
                    input,
                    pitch_x,
                    pitch_y,
                    count_x,
                    count_y,
                } => {
                    let mut tools = vec![];
                    for y in 0..v(count_y) as usize {
                        for x in 0..v(count_x) as usize {
                            let delta = V::new(x as f64 * v(pitch_x), y as f64 * v(pitch_y), 0.);
                            for item in &outputs[&input.id] {
                                trace.kernel_calls += 1;
                                tools.push(item.shallow().translate(delta));
                            }
                        }
                    }
                    outputs.insert(id.clone(), tools);
                    continue;
                }
                Difference { target, cutters } => {
                    let mut body = one(target).shallow();
                    if !f.suppressed {
                        for c in cutters {
                            for (index, tool) in outputs[&c.id].iter().enumerate() {
                                trace.kernel_calls += 1;
                                let next = (&body - tool).build().map_err(kernel)?;
                                let before = body.volume();
                                let removed = before - next.volume();
                                if !removed.is_finite()
                                    || removed <= 1e-7_f64.max(before * 1e-10)
                                    || removed > tool.volume() + 1e-5
                                {
                                    return Err(fail(
                                        "build.cut",
                                        format!("{}[{index}] removed {removed} mm³", c.id),
                                    ));
                                }
                                body = next;
                            }
                        }
                    }
                    body
                }
                Union { left, right } => {
                    trace.kernel_calls += 1;
                    let (a, b) = (one(left), one(right));
                    let joined = (a + b).build().map_err(kernel)?;
                    let (va, vb) = (a.volume(), b.volume());
                    let overlap = va + vb - joined.volume();
                    if overlap <= 1e-7_f64.max((va + vb) * 1e-10) || overlap > va.min(vb) + 1e-5 {
                        return Err(fail("build.overlap", format!("overlap {overlap} mm³")));
                    }
                    joined
                }
                Intersection { left, right } => {
                    trace.kernel_calls += 1;
                    let (a, b) = (one(left), one(right));
                    let common = (a * b).build().map_err(kernel)?;
                    if common.volume() > a.volume().min(b.volume()) + 1e-5 {
                        return Err(fail("build.volume", common.volume().to_string()));
                    }
                    common
                }
            };
            let vol = result.volume();
            if !vol.is_finite()
                || vol <= 1e-7
                || result
                    .bounding_box()
                    .iter()
                    .any(|p| !p.is_finite() || p.abs().max_element() > 2000.001)
            {
                return Err(fail(
                    "build.extent",
                    format!("invalid volume {vol} or bounds"),
                ));
            }
            outputs.insert(id.clone(), vec![result]);
        }
        Ok(outputs.remove(&self.root.id).unwrap().pop().unwrap())
    }
}

impl Build for Document {
    fn build(&self) -> anyhow::Result<Assembly> {
        let plan = self.compile().map_err(BuildFailure)?;
        let solid = self
            .execute(&plan, &mut Trace::default())
            .map_err(BuildFailure)?;
        Ok(Assembly::single(
            Part::new("root", "Solid", solid, [0.09, 0.6, 0.61]).with_triangle_limit(200_000),
        ))
    }
}

/// Single-session evaluation for synchronous clients. A failed build never
/// leaves a current result. Manufacturing always uses a fresh registered job.
#[derive(Default)]
pub struct Evaluation {
    current: Option<(String, Solid, f64)>,
}
impl Evaluation {
    pub fn evaluate(&mut self, doc: &Document, force: bool) -> (Trace, Check<f64>) {
        let mut trace = Trace::default();
        let old = self.current.take();
        let result = (|| {
            let plan = doc.compile()?;
            let (solid, volume) = match old {
                // Presentation changes must skip even the mass-properties query.
                Some((sig, solid, volume)) if !force && sig == plan.signature => (solid, volume),
                _ => {
                    let solid = doc.execute(&plan, &mut trace)?;
                    let volume = solid.volume();
                    (solid, volume)
                }
            };
            self.current = Some((plan.signature, solid, volume));
            Ok(volume)
        })();
        (trace, result)
    }
}
