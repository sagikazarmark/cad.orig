use super::*;
use cad_kit::{Assembly, Build, BuildFailure, Part};
use cadrum::{DVec3 as V, Edge, Solid};
mod finish;
mod prism;
mod revolve;
mod topology;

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

/// Carry the stock interval and section through the same transforms as the tool.
#[derive(Clone, Copy)]
struct Bore {
    origin: V,
    axis: V,
    radius: f64,
    thickness: f64,
    through: bool,
    expected: f64,
}

impl Bore {
    fn clear(self, body: &Solid, trace: &mut Trace) -> Result<bool, cadrum::Error> {
        let [lo, hi] = body.bounding_box();
        let center = ((hi + lo) * 0.5 - self.origin).dot(self.axis);
        let half = (hi - lo).dot(self.axis.abs()) * 0.5;
        if center - half >= -1e-6 && center + half <= self.thickness + 1e-6 {
            return Ok(true);
        }
        // A stepped or sloping part may extend past the tool elsewhere.
        // Check the remaining material only along this shaft, on a private
        // copy so OCCT's boolean tolerances cannot change the accepted body.
        let start = self.origin + self.axis * (center - half - 1.);
        let shaft = Solid::cylinder(self.radius, self.axis * (2. * half + 2.)).translate(start);
        trace.kernel_calls += 3;
        Ok((&body.clone() * &shaft).build_vec()?.is_empty())
    }

    fn matches(
        self,
        stock: &Solid,
        removed: f64,
        trace: &mut Trace,
    ) -> Result<bool, cadrum::Error> {
        // The entire shaft footprint, including any blind floor, must start
        // as solid stock. Check the local interval, even on stepped parts.
        // Matching removed volume then verifies the wider mouth and recess.
        if (removed - self.expected).abs() > 1e-6_f64.max(self.expected * 1e-8) {
            return Ok(false);
        }
        let probe = Solid::cylinder(self.radius, self.axis * self.thickness).translate(self.origin);
        trace.kernel_calls += 3;
        Ok((&probe - &stock.clone()).build_vec()?.is_empty())
    }
}

impl Document {
    fn execute(&self, plan: &Explanation, trace: &mut Trace) -> Check<(Solid, bool)> {
        use Operation::*;
        let mut outputs: BTreeMap<String, Vec<Solid>> = BTreeMap::new();
        let mut bores: BTreeMap<String, Vec<Bore>> = BTreeMap::new();
        let v = |id: &String| plan.values[id].1;
        // A pocket needs both the exact stock and the cut. Check each
        // producer once, before its solid leaves this execution.
        let output = plan.selectable.get(&self.root.id);
        // A fillet may expose the surviving C for a saved chamfer only.
        // It never enters the ordinary rectangular selection map.
        let mut verified = output.is_some()
            || plan
                .finishes
                .get(&self.root.id)
                .is_some_and(|p| p.setback.is_none());
        // Check disconnected profile and finish operations too, in dependency order.
        for id in plan.order.iter().filter(|id| {
            plan.active.contains(id)
                || plan.extrusions.contains_key(*id)
                || plan.revolves.contains_key(*id)
                || plan.finishes.contains_key(*id)
        }) {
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
                Sketch(_) | Selection { .. } => continue,
                Fillet { target, .. } | Chamfer { target, .. } => {
                    finish::build(&plan.finishes[id], one(target), trace).map_err(|e| {
                        issue(
                            "finish.geometry",
                            &path,
                            id,
                            format!(
                                "cannot verify the edge or complete result on {}: {e}",
                                target.id
                            ),
                            "check the saved corner and input, reduce the size or undo",
                        )
                    })?
                }
                Revolve { .. } => revolve::build(plan.revolves[id], trace).map_err(kernel)?,
                Extrude { .. } | Additive { .. } | Pocket { .. } => {
                    let target = match &f.op {
                        Additive { target, .. } | Pocket { target, .. } => Some(one(target)),
                        _ => None,
                    };
                    prism::build(
                        plan.extrusions[id],
                        target,
                        matches!(f.op, Additive { .. }),
                        trace,
                    )
                    .map_err(kernel)?
                }
                SurfaceHole(h) => {
                    let s = h
                        .section(&plan.values)
                        .map_err(|e| fail("shape.hole", e.into()))?;
                    let taper = matches!(h.head, HoleHead::Countersink { .. });
                    let r = s.shaft / 2.;
                    let mouth = s.mouth / 2.;
                    let head_area = if taper {
                        (mouth * mouth + mouth * r + r * r) / 3.
                    } else {
                        mouth * mouth
                    };
                    let expected = std::f64::consts::PI
                        * (r * r * (s.depth - s.recess) + head_area * s.recess);
                    bores.insert(
                        id.clone(),
                        vec![Bore {
                            origin: V::ZERO,
                            axis: V::Z,
                            radius: r,
                            thickness: s.thickness,
                            through: h.end == HoleEnd::Through,
                            expected,
                        }],
                    );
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
                    let mut axes = vec![];
                    for y in 0..v(count_y) as usize {
                        for x in 0..v(count_x) as usize {
                            let delta = V::new(x as f64 * v(pitch_x), y as f64 * v(pitch_y), 0.);
                            if let Some(input_axes) = bores.get(&input.id) {
                                axes.extend(input_axes.iter().map(|&b| Bore {
                                    origin: b.origin + delta,
                                    ..b
                                }));
                            }
                            for item in &outputs[&input.id] {
                                trace.kernel_calls += 1;
                                tools.push(item.shallow().translate(delta));
                            }
                        }
                    }
                    outputs.insert(id.clone(), tools);
                    if !axes.is_empty() {
                        bores.insert(id.clone(), axes);
                    }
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
                                    if bores.contains_key(&c.id) {
                                        return Err(Diagnostic::error(
                                            &path,
                                            "build.cut",
                                            "The hole misses solid material. Move X and Y onto the target face and check the stock height.",
                                        ));
                                    }
                                    return Err(fail(
                                        "build.cut",
                                        format!("{}[{index}] removed {removed} mm³", c.id),
                                    ));
                                }
                                if let Some(axes) = bores.get(&c.id)
                                    && axes[index].through
                                    && !axes[index].clear(&next, trace).map_err(kernel)?
                                {
                                    return Err(issue(
                                        "build.through",
                                        &path,
                                        id,
                                        format!(
                                            "{}[{}] leaves material in the through hole",
                                            c.id, index
                                        ),
                                        "link thickness to stock height and check placement Z, or choose a blind hole",
                                    ));
                                }
                                if let Some(axes) = bores.get(&c.id)
                                    && !axes[index]
                                        .matches(&body, removed, trace)
                                        .map_err(kernel)?
                                {
                                    return Err(Diagnostic::error(
                                        &path,
                                        "build.hole",
                                        "The cut breaks an edge or misses the specified floor or recess. Move the entire hole onto the face and match Z and thickness to the stock. For a notch use a cylindrical cutter.",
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
            if let Translate { input, .. } | Mirror { input, .. } | Rotate { input, .. } = &f.op
                && let Some(input_axes) = bores.get(&input.id)
            {
                let mut axes = input_axes.clone();
                for b in &mut axes {
                    match &f.op {
                        Translate { x, y, z, .. } => b.origin += V::new(v(x), v(y), v(z)),
                        Mirror { axis, offset, .. } => {
                            let i = *axis as usize;
                            b.origin[i] = 2. * v(offset) - b.origin[i];
                            b.axis[i] = -b.axis[i];
                        }
                        Rotate { axis, angle, .. } => {
                            let n = [V::X, V::Y, V::Z][*axis as usize];
                            let (sin, cos) = v(angle).to_radians().sin_cos();
                            let rotate =
                                |p: V| p * cos + n.cross(p) * sin + n * n.dot(p) * (1. - cos);
                            b.origin = rotate(b.origin);
                            b.axis = rotate(b.axis);
                        }
                        _ => unreachable!(),
                    }
                }
                bores.insert(id.clone(), axes);
            }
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
            if let Some(map) = plan.selectable.get(id) {
                let uses = |lineage: &Lineage| {
                    lineage.extrusion == *id
                        || lineage.cut.as_ref().is_some_and(|c| c.feature == *id)
                };
                let required = plan.selections.iter().find(|(_, r)| uses(&r.lineage));
                if (required.is_some() || output.is_some_and(|m| uses(&m.lineage)))
                    && let Err(reason) = topology::verify(&result, map)
                {
                    if let Some((selection, _)) = required {
                        return Err(issue(
                            "selection.topology",
                            &path,
                            selection,
                            format!("cannot identify the boundary on {id}: {reason}"),
                            "cancel or remove the selection before changing this producer",
                        ));
                    }
                    // A valid but unrecognized solid remains inspectable.
                    verified = false;
                }
            }
            outputs.insert(id.clone(), vec![result]);
        }
        Ok((
            outputs.remove(&self.root.id).unwrap().pop().unwrap(),
            verified,
        ))
    }
}

impl Build for Document {
    const MANUFACTURING: Option<cad_kit::ManufacturingPolicy> =
        Some(cad_kit::Manufacturing::standalone);
    fn build(&self) -> anyhow::Result<Assembly> {
        let plan = self.compile().map_err(BuildFailure)?;
        let (solid, verified) = self
            .execute(&plan, &mut Trace::default())
            .map_err(BuildFailure)?;
        let mut part =
            Part::new("root", "Solid", solid, [0.09, 0.6, 0.61]).with_triangle_limit(200_000);
        if verified {
            part = part.with_verified_source(plan.source);
        }
        Ok(Assembly::single(part))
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
                Some((sig, solid, volume))
                    if !force && sig == plan.signature && plan.can_reuse_evaluation() =>
                {
                    (solid, volume)
                }
                _ => {
                    let (solid, _) = doc.execute(&plan, &mut trace)?;
                    let volume = solid.volume();
                    (solid, volume)
                }
            };
            // Clearing the last selection must not hit a row retained from
            // a different validation context with identical geometry.
            if plan.selections.is_empty() {
                self.current = Some((plan.signature, solid, volume));
            }
            Ok(volume)
        })();
        (trace, result)
    }
}
