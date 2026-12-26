//! A finish consumes a saved edge on a named plate. Its own witness is
//! immutable even when the row holding the original selection is edited.
use super::*;

#[derive(Debug, Serialize)]
pub(crate) struct Plan {
    // Disconnected, geometrically identical inputs must still be checked
    // independently in an assembly. Their IDs enter its validation key.
    pub target: String,
    pub selection: String,
    pub map: SelectionMap,
    pub radius: Option<f64>,
    pub setback: Option<f64>,
    pub volume_mm3: f64,
}

impl SelectionMap {
    /// Bounds each through-height removal by its enclosing square. Allow
    /// arithmetic roundoff at 0.1 mm, never on a size parameter itself.
    pub fn corner_clearance(&self, radius: Option<f64>, setback: Option<f64>) -> bool {
        let [x, y, _] = self.lo;
        let [u, v, _] = self.hi;
        let (w, h) = (u - x, v - y);
        let (r, s) = (radius.unwrap_or_default(), setback.unwrap_or_default());
        // Include intermediate operands even when the final coordinates
        // are small after cancellation. A bore cannot relax a side limit.
        let bound = [x.abs().max(u.abs()).max(w), y.abs().max(v.abs()).max(h)];
        let scale = self.operand_scale;
        let side = [0, 1].map(|i| bound[i].max(2. * scale.stock[i]));
        // Two coordinate subtractions, a size sum or hypotenuse and
        // comparison against the wall limit.
        let clear = |gap: f64, scale: f64| gap + 4. * f64::EPSILON * scale >= 0.1;
        if !clear(w - r.max(s), side[0])
            || !clear(h - r.max(s), side[1])
            || !(clear(w - (r + s), side[0]) || clear(h - (r + s), side[1]))
        {
            return false;
        }
        self.bore.is_none_or(|b| {
            let [a, c] = b.center;
            let [sx, sy] = [0, 1].map(|i| bound[i].max(scale.stock[i] + scale.bore[i]));
            let away = |dx: f64, dy: f64, size: f64| {
                clear(
                    (dx - size).max(0.).hypot((dy - size).max(0.)) - b.radius,
                    sx.hypot(sy),
                )
            };
            (radius.is_none() || away(a - x, c - y, r))
                && (setback.is_none() || away(u - a, v - c, s))
        })
    }

    fn tool_reach(&self, size: f64, rounded: bool) -> f64 {
        let [x, y, _] = self.lo;
        let [u, v, h] = self.hi;
        if rounded {
            // The overrun box and both placements of the relief cylinder.
            let dx = (x - 1.).abs().max((x + size).abs());
            let dy = (y - 1.).abs().max((y + size).abs());
            dx.hypot(dy)
                .hypot(h + 1.)
                .max(size.hypot(h + 4.))
                .max(((x + size).hypot(y + size) + size).hypot(h + 2.))
        } else {
            // Rotation preserves distance from the origin. Check all four
            // XY extremities again after placing the cutting plane at C.
            let k = std::f64::consts::FRAC_1_SQRT_2;
            let mut reach = 0_f64;
            for a in [-size * k, 1.] {
                for b in [-size - 1., size + 1.] {
                    reach = reach
                        .max(a.hypot(b))
                        .max((u + (a - b) * k).hypot(v + (a + b) * k));
                }
            }
            reach.hypot(h + 1.)
        }
    }
}

impl Operation {
    pub fn finish_binding(&self) -> Option<(&Link, &Link, &Reference)> {
        match self {
            Self::Fillet {
                target,
                selection,
                expected,
                ..
            }
            | Self::Chamfer {
                target,
                selection,
                expected,
                ..
            } => Some((target, selection, expected)),
            _ => None,
        }
    }
}

pub(super) fn resolve(
    doc: &Document,
    order: &[String],
    values: &Values,
    maps: &BTreeMap<String, SelectionMap>,
    paths: &BTreeMap<String, String>,
) -> Check<BTreeMap<String, Plan>> {
    let mut plans = BTreeMap::<String, Plan>::new();
    let op = |id: &str| doc.history.iter().find(|f| f.id == id).map(|f| &f.op);
    for id in order {
        let Some(operation) = op(id) else { continue };
        let Some((target, selection, expected)) = operation.finish_binding() else {
            continue;
        };
        let (kind, index, size) = match operation {
            Operation::Fillet { radius, .. } => ("fillet", 0, values[radius].1),
            Operation::Chamfer { setback, .. } => ("chamfer", 2, values[setback].1),
            _ => unreachable!(),
        };
        let path = format!("{}/op/{kind}", paths[id]);
        let bad = || {
            issue(
                "finish.reference",
                &path,
                id,
                format!(
                    "unavailable or changed edge {} on {}",
                    selection.id, target.id
                ),
                "restore the original plate and saved edge or remove the finish and select again; use front left for fillet and back right for chamfer",
            )
        };
        let Some(Operation::Selection {
            target: base,
            reference,
        }) = op(&selection.id)
        else {
            return Err(bad());
        };
        let map = maps.get(&base.id).ok_or_else(bad)?;
        if reference.as_ref() != expected
            || !map.contains(expected)
            || expected.member != Member::Edge(map.lineage.corners[index].clone())
        {
            return Err(bad());
        }
        // An edge for the second operation is saved before the first.
        // Match the exact plate ID and revisit the live filleted input in the kernel.
        let previous = if target == base {
            None
        } else if index == 2
            && matches!(op(&target.id),Some(Operation::Fillet{target:t,..}) if t==base)
        {
            Some(
                plans
                    .get(&target.id)
                    .and_then(|p| p.radius)
                    .ok_or_else(bad)?,
            )
        } else {
            return Err(bad());
        };
        let (radius, setback) = if index == 0 {
            (Some(size), None)
        } else {
            (previous, Some(size))
        };
        let [x, y, z] = map.lo;
        let [w, d, h] = [map.hi[0] - x, map.hi[1] - y, map.hi[2] - z];
        let r = radius.unwrap_or_default();
        let s = setback.unwrap_or_default();
        if !(0.1..=1000.).contains(&size) || !map.corner_clearance(radius, setback) {
            return Err(issue(
                "finish.size",
                &path,
                id,
                format!("{kind} size {size} mm"),
                "use 0.1–1000 mm, leaving 0.1 mm of each straight side and clearance between the corner squares and bore",
            ));
        }
        let reach = map.tool_reach(size, index == 0);
        if reach > 2000. {
            return Err(issue(
                "budget.work",
                &path,
                id,
                format!("{kind} tool reaches {reach} mm"),
                "reduce the size or move the plate to keep all tools within 2000 mm of the origin",
            ));
        }
        let bore = map
            .bore
            .map_or(0., |b| std::f64::consts::PI * b.radius * b.radius);
        let volume_mm3 =
            h * (w * d - bore - r * r * (1. - std::f64::consts::FRAC_PI_4) - s * s / 2.);
        plans.insert(
            id.clone(),
            Plan {
                target: target.id.clone(),
                selection: selection.id.clone(),
                map: map.clone(),
                radius,
                setback,
                volume_mm3,
            },
        );
    }
    Ok(plans)
}
