//! Resolve a named boundary after solving. All distances below are in the
//! sketch's right-handed (U, V, normal) frame, including signed axial limits.
use super::*;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Boundary {
    Rectangle { lo: [f64; 2], hi: [f64; 2] },
    Circle { center: [f64; 2], radius: f64 },
}

impl Boundary {
    pub(crate) fn limits(self) -> [[f64; 2]; 2] {
        match self {
            Self::Rectangle { lo, hi } => [lo, hi],
            Self::Circle { center, radius } => {
                [center.map(|x| x - radius), center.map(|x| x + radius)]
            }
        }
    }

    pub(crate) fn area(self) -> f64 {
        match self {
            Self::Rectangle { lo, hi } => (hi[0] - lo[0]) * (hi[1] - lo[1]),
            Self::Circle { radius, .. } => std::f64::consts::PI * radius * radius,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct Prism {
    pub boundary: Boundary,
    pub range: [f64; 2],
}

impl Prism {
    pub(crate) fn volume(self) -> f64 {
        self.boundary.area() * (self.range[1] - self.range[0])
    }

    fn reach(self) -> f64 {
        let [a, b] = self.boundary.limits();
        let square = |x: f64, y: f64| x.abs().max(y.abs()).powi(2);
        (square(a[0], b[0]) + square(a[1], b[1]) + square(self.range[0], self.range[1])).sqrt()
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct Plan {
    pub plane: Plane,
    pub stock: Prism,
    pub tool: Option<Prism>,
    pub volume_mm3: f64,
    #[serde(skip)]
    pub(super) stock_scale: [f64; 2],
}

impl Plan {
    pub fn modified(self) -> bool {
        self.tool.is_some()
    }
    pub fn circular_tool(self) -> bool {
        self.modified() || matches!(self.stock.boundary, Boundary::Circle { .. })
    }
    pub fn reach(self) -> f64 {
        self.stock.reach().max(self.tool.map_or(0., Prism::reach))
    }
}

impl Solution {
    /// Bounds in the solved sketch frame, including off-origin profiles.
    pub fn extrusion_bounds(&self, id: &str) -> Check<[[f64; 2]; 2]> {
        Ok(boundary(self, id)?.0.limits())
    }

    /// Use the kernel's own contour and alignment checks in Sketch.
    pub fn extrusion_size(&self, id: &str) -> Check<[f64; 2]> {
        let [lo, hi] = self.extrusion_bounds(id)?;
        Ok([hi[0] - lo[0], hi[1] - lo[1]])
    }
}

fn boundary(solution: &Solution, id: &str) -> Check<(Boundary, [f64; 2])> {
    let s = &solution.sketch;
    let edges = solution.profile_contour(id)?;
    // Structural validation and the contour check established uniqueness,
    // local references, nonzero edges and one simple cycle.
    let point = |id: &str| s.points.iter().find(|p| p.id == id).unwrap();
    if let Some(c) = s.circles.iter().find(|c| c.id == edges[0]) {
        let p = point(&c.center);
        return Ok((
            Boundary::Circle {
                center: [p.u, p.v],
                radius: c.radius,
            },
            solution.operand_scale[&p.id],
        ));
    }
    let unsupported = || {
        issue(
            "profile.shape",
            "/profiles",
            id,
            "unsupported boundary",
            "use one circle or four axis-aligned rectangle edges",
        )
    };
    if edges.len() != 4 {
        return Err(unsupported());
    }
    let mut vertices = BTreeMap::new();
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    let mut horizontal = 0;
    let mut operands = [0_f64; 2];
    // A driven point may be near zero after subtracting much larger
    // coordinates. Use the scale of the solved sketch on that axis.
    let scale = s
        .points
        .iter()
        .fold([0_f64; 2], |[u, v], p| [u.max(p.u.abs()), v.max(p.v.abs())]);
    for l in s.lines.iter().filter(|l| edges.contains(&l.id)) {
        let a = s.contour_vertex(point(&l.start), &mut vertices)?;
        let b = s.contour_vertex(point(&l.end), &mut vertices)?;
        // Different paths to fixed anchors can round differently. Allow
        // only machine roundoff on a deliberately constrained axis, never
        // the general solver residual tolerance on an angled sketch.
        let aligned = |x: f64, y: f64, magnitude: f64, rule: Rule| {
            x == y
                || ((x - y).abs() <= 4. * f64::EPSILON * magnitude
                    && s.constraints.iter().any(|c| c.rule == rule))
        };
        if aligned(a.v, b.v, scale[1], Rule::Horizontal { line: l.id.clone() }) {
            horizontal += 1;
        } else if !aligned(a.u, b.u, scale[0], Rule::Vertical { line: l.id.clone() }) {
            return Err(unsupported());
        }
        for p in [a, b] {
            for (bound, scale) in operands.iter_mut().zip(solution.operand_scale[&p.id]) {
                *bound = bound.max(scale);
            }
            lo = [lo[0].min(p.u), lo[1].min(p.v)];
            hi = [hi[0].max(p.u), hi[1].max(p.v)];
        }
    }
    if horizontal != 2 {
        return Err(unsupported());
    }
    Ok((Boundary::Rectangle { lo, hi }, operands))
}

pub(crate) fn resolve(
    f: &Feature,
    path: &str,
    values: &Values,
    solved: &BTreeMap<String, Solution>,
    earlier: &BTreeMap<String, Plan>,
) -> Check<Option<Plan>> {
    use Operation::*;
    let (sketch, profile, direction, target, depth) = match &f.op {
        Extrude {
            sketch,
            profile,
            direction,
            depth,
        } => (sketch, profile, direction, None, Some(depth)),
        Additive {
            sketch,
            profile,
            direction,
            target,
            depth,
        } => (sketch, profile, direction, Some(target), Some(depth)),
        Pocket {
            sketch,
            profile,
            direction,
            target,
            depth,
        } => (
            sketch,
            profile,
            direction,
            Some(target),
            match depth {
                PocketDepth::Blind(d) => Some(d),
                PocketDepth::ThroughAll => None,
            },
        ),
        _ => return Ok(None),
    };
    let err = |code, actual: &str, repair| issue(code, path, &f.id, actual, repair);
    let solution = &solved[&sketch.id];
    let s = &solution.sketch;
    let (boundary, scale) = boundary(solution, profile).map_err(|mut d| {
        d.path = format!("{path}/op");
        d.message = format!("{}: {}.{profile}: {}", f.id, sketch.id, d.message);
        d
    })?;
    let depth = depth.map(|p| values[p].1);
    let [min, max] = boundary.limits();
    let oversized = match boundary {
        Boundary::Circle { radius, .. } => 2. * radius > 1000.,
        Boundary::Rectangle { lo, hi } => {
            (0..2).any(|i| hi[i] - lo[i] - 2. * f64::EPSILON * scale[i] > 1000.)
        }
    };
    if depth.is_some_and(|x| !(0.1..=1000.).contains(&x)) || oversized {
        return Err(err(
            "profile.span",
            "size outside range",
            "use depth and profile spans of 0.1–1000 mm",
        ));
    }
    let forward = *direction == Normal::Positive;
    let Some(target) = target else {
        let h = depth.unwrap();
        let stock = Prism {
            boundary,
            range: if forward { [0., h] } else { [-h, 0.] },
        };
        return Ok(Some(Plan {
            plane: s.plane,
            stock,
            tool: None,
            volume_mm3: stock.volume(),
            stock_scale: scale,
        }));
    };
    let Some(base) = earlier.get(&target.id).filter(|p| {
        !p.modified()
            && p.plane == s.plane
            && matches!(p.stock.boundary, Boundary::Rectangle { .. })
    }) else {
        return Err(err(
            "profile.target",
            &target.id,
            "select an unmodified rectangular extrusion on the same datum plane",
        ));
    };
    let stock = base.stock;
    let [lo, hi] = stock.boundary.limits();
    let Boundary::Circle { center, radius } = boundary else {
        return Err(err(
            "profile.tool",
            profile,
            "select a circular profile strictly inside the rectangle",
        ));
    };
    let [a, b] = stock.range;
    let add = matches!(f.op, Additive { .. });
    let distance2 = |p: [f64; 2]| (p[0] - center[0]).powi(2) + (p[1] - center[1]).powi(2);
    let nearest = std::array::from_fn(|i| center[i].clamp(lo[i], hi[i]));
    if distance2(nearest) > radius * radius {
        return Err(err(
            "profile.disjoint",
            "no intersection",
            "move the circle inside the target",
        ));
    }
    if !add
        && depth.is_none_or(|d| d >= b - a)
        && [lo, hi, [lo[0], hi[1]], [hi[0], lo[1]]]
            .into_iter()
            .all(|p| distance2(p) <= radius * radius)
    {
        return Err(err(
            "profile.empty",
            "pocket removes the entire target",
            "reduce the circle diameter",
        ));
    }
    // At nominal clearance (e.g. 6 - 5.9), subtraction can round just
    // below the limit. Bound roundoff by the operands, not a CAD tolerance.
    let thin = |outer: f64, inner: f64, scale: f64| {
        outer - inner + 2. * f64::EPSILON * outer.abs().max(inner.abs()).max(scale) < 0.1
    };
    if (0..2).any(|i| {
        let magnitude = center[i]
            .abs()
            .max(radius)
            .max(scale[i] + base.stock_scale[i]);
        thin(min[i], lo[i], magnitude) || thin(hi[i], max[i], magnitude)
    }) {
        return Err(err(
            "profile.clearance",
            "tangent, crossing or insufficient wall",
            "leave at least 0.1 mm to every side",
        ));
    }
    // Allow positive overlap half-way into the stock for a boss. Cutters
    // start 1 mm outside the entry face and overrun through cuts by 1 mm.
    let (range, delta) = if add {
        let d = depth.unwrap();
        let mid = (a + b) / 2.;
        (if forward { [mid, b + d] } else { [a - d, mid] }, d)
    } else if let Some(d) = depth {
        if thin(b - a, d, 0.) {
            return Err(err(
                "profile.floor",
                "insufficient pocket floor",
                "leave at least 0.1 mm or choose through-all",
            ));
        }
        (
            if forward {
                [a - 1., a + d]
            } else {
                [b - d, b + 1.]
            },
            -d,
        )
    } else {
        ([a - 1., b + 1.], a - b)
    };
    Ok(Some(Plan {
        plane: s.plane,
        stock,
        tool: Some(Prism { boundary, range }),
        stock_scale: base.stock_scale,
        volume_mm3: stock.volume() + delta * boundary.area(),
    }))
}
