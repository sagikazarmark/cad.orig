//! Recover document-local identities from the same solved profiles used by extrusion.
use super::*;

/// Compilation has checked unique IDs, typed links, simple contours and tool clearance.
pub(crate) fn map(
    doc: &Document,
    target: &str,
    solutions: &BTreeMap<String, Solution>,
    plans: &BTreeMap<String, extrusion::Plan>,
) -> Option<SelectionMap> {
    let plan = plans.get(target)?;
    let extrusion::Boundary::Rectangle { lo, hi } = plan.stock.boundary else {
        return None;
    };
    if plan.plane != Plane::Xy {
        return None;
    }
    let feature = |id: &str| doc.history.iter().find(|f| f.id == id && !f.suppressed);
    let boundary = |link: &Link, id: &str| {
        let s = &solutions.get(&link.id)?.sketch;
        let profile = s.profiles.iter().find(|p| p.id == id)?;
        Some((s, profile.edges.as_slice()))
    };
    let producer = feature(target)?;
    let (base, cut) = match &producer.op {
        Operation::Extrude { .. } if !plan.modified() => (producer, None),
        Operation::Pocket {
            target: stock,
            sketch,
            profile,
            direction,
            depth: PocketDepth::ThroughAll,
        } if plan.modified() => {
            let (s, [id]) = boundary(sketch, profile)? else {
                return None;
            };
            let circle = s.circles.iter().find(|c| &c.id == id)?;
            let cut = ThroughCut {
                feature: producer.id.clone(),
                sketch: sketch.id.clone(),
                profile: profile.clone(),
                circle: circle.id.clone(),
                center: circle.center.clone(),
                direction: *direction,
            };
            (feature(&stock.id)?, Some(cut))
        }
        _ => return None,
    };
    let Operation::Extrude {
        sketch,
        profile,
        direction: Normal::Positive,
        ..
    } = &base.op
    else {
        return None;
    };
    let (s, edges) = boundary(sketch, profile)?;
    let (corners, sides) = rectangle(s, edges, lo, hi)?;
    let [bottom, top] = plan.stock.range;
    let bore = match plan.tool.map(|tool| tool.boundary) {
        Some(extrusion::Boundary::Circle { center, radius }) => Some(Bore { center, radius }),
        Some(_) => return None,
        None => None,
    };
    Some(SelectionMap {
        operand_scale: CornerScale {
            stock: plan.stock_scale,
            bore: cut
                .as_ref()
                .map_or([0.; 2], |c| solutions[&c.sketch].operand_scale[&c.center]),
        },
        bore,
        lineage: Lineage {
            extrusion: base.id.clone(),
            sketch: sketch.id.clone(),
            profile: profile.clone(),
            corners,
            sides,
            cut,
        },
        lo: [lo[0], lo[1], bottom],
        hi: [hi[0], hi[1], top],
    })
}

fn rectangle(
    s: &Sketch,
    edges: &[String],
    lo: [f64; 2],
    hi: [f64; 2],
) -> Option<([String; 4], [String; 4])> {
    let lines = s.lines.iter().filter(|l| edges.contains(&l.id));
    let ends: BTreeSet<_> = lines.clone().flat_map(|l| [&l.start, &l.end]).collect();
    if edges.len() != 4 || ends.len() != 4 {
        return None;
    }
    for constraint in &s.constraints {
        if let Rule::Coincident { start, end } = &constraint.rule
            && (ends.contains(start) || ends.contains(end))
        {
            return None;
        }
    }

    // The plan already proved axis alignment. Bisecting tolerates roundoff
    // on constrained axes without using a coordinate tolerance to join IDs.
    let corner = |right: bool, top: bool| {
        s.points
            .iter()
            .find(|p| {
                ends.contains(&p.id)
                    && (p.u > lo[0].midpoint(hi[0])) == right
                    && (p.v > lo[1].midpoint(hi[1])) == top
            })
            .map(|p| p.id.clone())
    };
    let corners = [
        corner(false, false)?,
        corner(true, false)?,
        corner(true, true)?,
        corner(false, true)?,
    ];
    let side = |a: &str, b: &str| {
        lines
            .clone()
            .find(|l| (l.start == a && l.end == b) || (l.start == b && l.end == a))
            .map(|l| l.id.clone())
    };
    let [a, b, c, d] = &corners;
    let sides = [side(a, b)?, side(b, c)?, side(c, d)?, side(d, a)?];
    Some((corners, sides))
}
