//! Resolve a stepped annular section in XZ. Positive sweeps turn +X toward +Y.
use super::*;

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct Plan {
    pub bore: f64,
    pub flange: f64,
    pub upper: f64,
    pub bottom: f64,
    pub shoulder: f64,
    pub top: f64,
    pub angle: f64,
    pub volume_mm3: f64,
}

impl Plan {
    pub fn reach(self) -> f64 {
        // Include the far corner of the sector clipping box and the bore
        // cutter, allowing 1 mm of overrun on either end of each axis.
        let xy = self.flange + 1.;
        let z = self.bottom.abs().max(self.top.abs()) + 1.;
        (2. * xy * xy + z * z).sqrt()
    }
}

// Account for coordinate rounding at the inclusive 0.1 mm limit.
fn short(hi: f64, lo: f64, scale: f64) -> bool {
    hi - lo + 2. * f64::EPSILON * hi.abs().max(lo.abs()).max(scale) < 0.1
}

fn axis_check(
    solution: &Solution,
    a: &Point,
    b: &Point,
) -> Result<(), (&'static str, &'static str)> {
    let scale = solution.span_scale(a, b, 1);
    if a.u == b.u && short(a.v.max(b.v), a.v.min(b.v), scale) {
        return Err(("revolve.collapsed", "axis shorter than 0.1 mm"));
    }
    if a.u != 0. || b.u != 0. || b.v <= a.v {
        return Err(("revolve.orientation", "expected the +Z axis"));
    }
    Ok(())
}

impl Solution {
    /// Check the solved profile with the same compiler as an authored revolve.
    pub fn revolve_profile(&self, profile: &str) -> Check<()> {
        let axis = self.revolve_axes().next().ok_or_else(|| {
            Diagnostic::error(
                "/axis",
                "revolve.axis",
                "Add a construction line on X = 0 pointing up along +Z, at least 0.1 mm long.",
            )
        })?;
        let f = Feature {
            id: "Revolve".into(),
            label: "Revolve".into(),
            suppressed: false,
            op: Operation::Revolve {
                sketch: Link {
                    id: "Sketch".into(),
                    role: Role::Sketch,
                },
                profile: profile.into(),
                axis: axis.id.clone(),
                angle: "angle".into(),
                direction: SweepDirection::Positive,
            },
        };
        resolve(
            &f,
            "",
            &BTreeMap::from([("angle".into(), (Unit::Deg, 360.))]),
            &BTreeMap::from([("Sketch".into(), self.clone())]),
        )
        .map(|_| ())
    }

    fn span_scale(&self, a: &Point, b: &Point, axis: usize) -> f64 {
        let scale = |p: &Point| self.operand_scale.get(&p.id).map_or(0., |s| s[axis]);
        scale(a).max(scale(b))
    }

    /// Axis choices are based on solved endpoints, including for a staged sketch.
    pub fn revolve_axes(&self) -> impl Iterator<Item = &Line> {
        let s = &self.sketch;
        s.lines.iter().filter(move |line| {
            let point = |id: &str| s.points.iter().find(|p| p.id == id);
            s.plane == Plane::Xz
                && line.construction
                && point(&line.start)
                    .zip(point(&line.end))
                    .is_some_and(|(a, b)| axis_check(self, a, b).is_ok())
        })
    }
}

pub(crate) fn resolve(
    f: &Feature,
    path: &str,
    values: &Values,
    solved: &BTreeMap<String, Solution>,
) -> Check<Option<Plan>> {
    let Operation::Revolve {
        sketch,
        profile,
        axis,
        angle,
        direction,
    } = &f.op
    else {
        return Ok(None);
    };
    let path = format!("{path}/op/revolve");
    let err = |field: &str, code: &str, actual: &str, repair: &str| {
        issue(code, &format!("{path}/{field}"), &f.id, actual, repair)
    };
    let solution = &solved[&sketch.id];
    let s = &solution.sketch;
    if s.plane != Plane::Xz {
        return Err(err(
            "sketch",
            "revolve.plane",
            &format!("{} on {:?}", sketch.id, s.plane),
            "select an XZ sketch with U as radius and V as Z",
        ));
    }
    let angle_error = |actual: &str| {
        err(
            "angle",
            "revolve.angle",
            actual,
            &format!(
                "bind {angle} to exactly 90, 180, 270 or 360 degrees; set the sign with direction"
            ),
        )
    };
    let Some(&(Unit::Deg, degrees)) = values.get(angle) else {
        return Err(angle_error(angle));
    };
    if ![90., 180., 270., 360.].contains(&degrees) {
        return Err(angle_error(&format!("{angle}={degrees}")));
    }
    let angle = match direction {
        SweepDirection::Positive => degrees,
        SweepDirection::Negative => -degrees,
    };

    // The solver has checked the local namespace and every line's endpoints.
    let point = |id: &str| s.points.iter().find(|p| p.id == id).unwrap();
    let axis_id = format!("{}.{axis}", sketch.id);
    let axis_error = |code: &str, reason: &str| {
        err(
            "axis",
            code,
            &format!("{axis_id}: {reason}"),
            &format!(
                "restore {axis_id} as a construction line at U=0 pointing along +Z for at least \
                 0.1 mm or explicitly select another such line in {}",
                sketch.id
            ),
        )
    };
    let Some(line) = s.lines.iter().find(|l| l.id == *axis) else {
        return Err(if s.members().any(|(id, _)| id == axis.as_str()) {
            axis_error("revolve.axis", "expected a line")
        } else {
            axis_error("revolve.axis", "missing line")
        });
    };
    if !line.construction {
        return Err(axis_error("revolve.axis", "boundary line"));
    }
    axis_check(solution, point(&line.start), point(&line.end))
        .map_err(|(code, reason)| axis_error(code, reason))?;

    let profile_id = format!("{}.{profile}", sketch.id);
    let contour_error = |d: Diagnostic| {
        err(
            "profile",
            "revolve.profile",
            &profile_id,
            &format!("{}: {}", d.code, d.message),
        )
    };
    let edges = solution.profile_contour(profile).map_err(contour_error)?;
    let shape_error = || {
        err(
            "profile",
            "revolve.shape",
            &profile_id,
            "use six orthogonal lines with a straight bore and a wider flange below the shoulder",
        )
    };
    if edges.len() != 6 {
        return Err(shape_error());
    }

    let scale = s
        .points
        .iter()
        .fold([0_f64; 2], |[u, v], p| [u.max(p.u.abs()), v.max(p.v.abs())]);
    let mut vertices = BTreeMap::new();
    let mut radii = Vec::new();
    let mut stations = Vec::new();
    for (i, id) in edges.iter().enumerate() {
        // A checked six-edge contour contains only non-construction lines.
        let l = s.lines.iter().find(|l| l.id == *id).unwrap();
        let (p, q) = (point(&l.start), point(&l.end));
        let a = s.contour_vertex(p, &mut vertices).map_err(contour_error)?;
        let b = s.contour_vertex(q, &mut vertices).map_err(contour_error)?;
        if [p, q, a, b].iter().any(|v| v.u <= 0.) {
            return Err(err(
                "profile",
                "revolve.crossing",
                &format!("{profile_id} edge {id} touches, crosses or lies behind {axis_id}"),
                "keep the entire profile on the positive U side at least 0.1 mm from the axis",
            ));
        }
        // Check solved endpoints as well as coincidence representatives.
        // Only a matching constraint permits machine rounding on that axis.
        let aligned = |coords: [f64; 4], magnitude: f64, rule: Rule| {
            let lo = coords.into_iter().fold(f64::INFINITY, f64::min);
            let hi = coords.into_iter().fold(f64::NEG_INFINITY, f64::max);
            lo == hi
                || (hi - lo <= 4. * f64::EPSILON * magnitude
                    && s.constraints.iter().any(|c| c.rule == rule))
        };
        if aligned(
            [p.u, q.u, a.u, b.u],
            scale[0],
            Rule::Vertical { line: id.clone() },
        ) {
            radii.push((a.u.midpoint(b.u), i, solution.span_scale(a, b, 0)));
        } else if aligned(
            [p.v, q.v, a.v, b.v],
            scale[1],
            Rule::Horizontal { line: id.clone() },
        ) {
            stations.push((a.v.midpoint(b.v), i, solution.span_scale(a, b, 1)));
        } else {
            return Err(err(
                "profile",
                "revolve.shape",
                &format!("{profile_id} angled edge {id}"),
                "make the edge horizontal or vertical",
            ));
        }
    }

    radii.sort_by(|a, b| a.0.total_cmp(&b.0));
    stations.sort_by(|a, b| a.0.total_cmp(&b.0));
    let &[(bore, inner, rb), (upper, neck, ru), (flange, outer, rf)] = radii.as_slice() else {
        return Err(shape_error());
    };
    let &[(bottom, base, zb), (shoulder, step, zs), (top, rim, zt)] = stations.as_slice() else {
        return Err(shape_error());
    };
    // Require the actual contour to visit these specific edges in sequence.
    // Indices are distinct, so cyclic adjacency permits either winding.
    let order = [base, outer, step, neck, rim, inner, base];
    if !order
        .windows(2)
        .all(|p| matches!(p[0].abs_diff(p[1]), 1 | 5))
    {
        return Err(shape_error());
    }
    if bore + 2. * f64::EPSILON * rb < 0.1
        || short(upper, bore, ru.max(rb))
        || short(flange, upper, rf.max(ru))
        || short(shoulder, bottom, zs.max(zb))
        || short(top, shoulder, zt.max(zs))
        || flange - 2. * f64::EPSILON * rf > 500.
        || top - bottom - 2. * f64::EPSILON * (zb + zt) > 1000.
    {
        return Err(err(
            "profile",
            "revolve.span",
            &profile_id,
            "use bore radius, wall, setback and both axial spans ≥0.1 mm; \
             limit diameter and total height to 1000 mm",
        ));
    }
    let annulus = |r: f64| (r - bore) * (r + bore);
    let volume_mm3 = std::f64::consts::PI
        * (annulus(flange) * (shoulder - bottom) + annulus(upper) * (top - shoulder))
        * (degrees / 360.);
    Ok(Some(Plan {
        bore,
        flange,
        upper,
        bottom,
        shoulder,
        top,
        angle,
        volume_mm3,
    }))
}
