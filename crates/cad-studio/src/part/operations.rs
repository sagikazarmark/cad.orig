use super::*;
use std::collections::BTreeSet;

pub fn diagnostic(doc: Option<&Document>, error: &serde_json::Value) -> String {
    let code = error["code"].as_str().unwrap_or("Build failed");
    let message = error["message"].as_str().unwrap_or_default();
    if let Some((id, _)) = message.split_once(':')
        && let Some(f) = doc.and_then(|d| d.history.iter().find(|f| f.id == id))
    {
        let inputs =
            f.op.links()
                .iter()
                .map(|l| l.id.as_str())
                .collect::<Vec<_>>()
                .join(", ");
        let reason = match code {
            "build.empty" => "No solid remains. Check the overlap.",
            "build.multiple" => "The operation produced separate solids.",
            "build.cut" => "This tool removes no material.",
            "build.overlap" => "The solids need a positive overlap.",
            _ => message,
        };
        let summary = format!("{code} · {} ({id}) · inputs: {inputs}. {reason}", f.label);
        if let Some(doc) = doc.filter(|d| d.has_profiles()) {
            return check::affected_message(summary, doc, id);
        }
        return summary;
    }
    format!("{code} · {message}")
}

pub const OPERATIONS: [&str; 9] = [
    "Translate",
    "Rotate",
    "Mirror",
    "Rectangular pattern",
    "Union",
    "Subtract",
    "Intersection",
    "Add parameter",
    "Parameter table",
];

pub fn kind(op: &Operation) -> &'static str {
    use Operation::*;
    match op {
        Operation::Sketch(_) => "Sketch",
        Selection { .. } => "Selection",
        Fillet { .. } => "Fillet",
        Chamfer { .. } => "Chamfer",
        Extrude { .. } => "Extrude",
        Revolve { .. } => "Revolve",
        Additive { .. } => "Additive",
        Pocket { .. } => "Pocket",
        Box { .. } => "Box",
        RoundedBox { .. } => "Rounded box",
        Cylinder { .. } => "Cylinder",
        Obround { .. } => "Obround",
        Stepped { .. } => "Stepped",
        Tapered { .. } => "Tapered",
        SurfaceHole(_) => "Surface hole",
        Mirror { .. } => "Mirror",
        Translate { .. } => "Translate",
        Rotate { .. } => "Rotate",
        RectangularPattern { .. } => "Rectangular pattern",
        Difference { .. } => "Subtract",
        Union { .. } => "Union",
        Intersection { .. } => "Intersection",
    }
}

pub fn consumers(plan: &Explanation, id: &str) -> Vec<String> {
    plan.dependencies
        .iter()
        .filter(|(_, inputs)| inputs.contains(id))
        .map(|(key, _)| key.clone())
        .collect()
}

pub fn names(doc: &Document, keys: impl IntoIterator<Item = String>) -> String {
    keys.into_iter()
        .map(|k| {
            doc.history
                .iter()
                .find(|f| f.id == k)
                .map(|f| f.label.clone())
                .or_else(|| {
                    doc.parameters
                        .iter()
                        .find(|p| p.id == k)
                        .map(|p| p.symbol.clone())
                })
                .unwrap_or(k)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn port(kind: &str, i: usize) -> (Port, String, bool) {
    match (kind, i) {
        ("Subtract" | "Additive" | "Pocket", 0) => (Port::Target, "Target".into(), false),
        ("Extrude" | "Revolve" | "Additive" | "Pocket", _) => {
            (Port::Sketch, "Sketch".into(), false)
        }
        ("Subtract", _) => (Port::Cutter { index: i - 1 }, format!("Cutter {i}"), true),
        ("Union" | "Intersection", 0) => (Port::Left, "Left".into(), false),
        ("Union" | "Intersection", _) => (Port::Right, "Right".into(), false),
        _ => (Port::Input, "Input".into(), kind == "Rectangular pattern"),
    }
}

// Keep history numbering in the menus, even when skipping standalone sketches.
pub fn operands(doc: &Document) -> impl Iterator<Item = (usize, &Feature)> {
    doc.history
        .iter()
        .enumerate()
        .filter(|(_, f)| matches!(f.op.role(), Role::Solid | Role::Pattern))
}

/// A replacement must work for every consumer and cannot depend on the
/// feature being removed. Geometry is still checked when applying the edit.
pub fn replacements<'a>(
    doc: &'a Document,
    plan: &Explanation,
    id: &str,
) -> Vec<(usize, &'a Feature)> {
    let mut excluded = BTreeSet::from([id.to_owned()]);
    plan.include_consumers(&mut excluded);
    let mut allow_pattern = doc.root.id != id;
    for feature in &doc.history {
        for (i, input) in feature.op.links().iter().enumerate() {
            if input.id != id {
                continue;
            }
            if feature.op.finish_binding().is_some()
                || matches!(feature.op, Operation::Selection { .. })
            {
                return vec![];
            }
            allow_pattern &= port(kind(&feature.op), i).2;
        }
    }
    operands(doc)
        .filter(|(_, item)| {
            !excluded.contains(&item.id) && (allow_pattern || item.op.role() == Role::Solid)
        })
        .collect()
}

pub fn link(doc: &Document, id: &str) -> Result<Link, String> {
    let (_, producer) = operands(doc)
        .find(|(_, f)| f.id == id)
        .ok_or("Choose an operand")?;
    Ok(Link {
        id: id.into(),
        role: producer.op.role(),
    })
}

// properties() defines the binding order, including pitches before counts.
pub fn operation(
    kind: &str,
    p: &[String],
    links: &[Link],
    axis: Axis,
) -> Result<Operation, String> {
    use Operation::*;
    Ok(match kind {
        "Box" => Box {
            width: p[0].clone(),
            depth: p[1].clone(),
            height: p[2].clone(),
        },
        "Rounded box" => RoundedBox {
            width: p[0].clone(),
            depth: p[1].clone(),
            height: p[2].clone(),
            radius: p[3].clone(),
        },
        "Cylinder" => Cylinder {
            diameter: p[0].clone(),
            height: p[1].clone(),
        },
        "Obround" => Obround {
            width: p[0].clone(),
            length: p[1].clone(),
            height: p[2].clone(),
        },
        "Stepped" => Stepped {
            diameter: p[0].clone(),
            head: p[1].clone(),
            height: p[2].clone(),
            recess: p[3].clone(),
        },
        "Tapered" => Tapered {
            diameter: p[0].clone(),
            head: p[1].clone(),
            height: p[2].clone(),
            recess: p[3].clone(),
        },
        "Mirror" => Mirror {
            input: links[0].clone(),
            axis,
            offset: p[0].clone(),
        },
        "Translate" => Translate {
            input: links[0].clone(),
            x: p[0].clone(),
            y: p[1].clone(),
            z: p[2].clone(),
        },
        "Rotate" => Rotate {
            input: links[0].clone(),
            axis,
            angle: p[0].clone(),
        },
        "Rectangular pattern" => RectangularPattern {
            input: links[0].clone(),
            pitch_x: p[0].clone(),
            pitch_y: p[1].clone(),
            count_x: p[2].clone(),
            count_y: p[3].clone(),
        },
        "Union" => Union {
            left: links[0].clone(),
            right: links[1].clone(),
        },
        "Intersection" => Intersection {
            left: links[0].clone(),
            right: links[1].clone(),
        },
        "Subtract" => Difference {
            target: links[0].clone(),
            cutters: links[1..].to_vec(),
        },
        _ => return Err("Choose an operation".into()),
    })
}

#[derive(Clone, Default)]
pub struct Options {
    pub replace: bool,
    pub existing: bool,
    pub output: bool,
    pub axis: Option<Axis>,
    pub ports: Vec<String>,
    pub detached: BTreeSet<usize>,
    pub cutter: String,
    pub pattern: bool,
}

/// One explicit replacement for all displayed uses, including repeated ports.
pub fn replace(doc: &Document, id: &str, replacement: &str) -> Result<Vec<Edit>, String> {
    let source = link(doc, replacement)?;
    if source.id == id {
        return Err("Choose a different feature".into());
    }
    let mut edits = vec![];
    for feature in &doc.history {
        for (i, input) in feature.op.links().iter().enumerate() {
            if input.id == id {
                if feature.op.finish_binding().is_some() {
                    return Err(format!(
                        "Remove {} before changing its edge or input.",
                        feature.label
                    ));
                }
                if matches!(feature.op, Operation::Selection { .. }) {
                    return Err(format!(
                        "Reselect or delete {} before replacing its target.",
                        feature.label
                    ));
                }
                edits.push(Edit::Rewire {
                    id: feature.id.clone(),
                    port: port(kind(&feature.op), i).0,
                    source: source.clone(),
                });
            }
        }
    }
    if doc.root.id == id {
        edits.push(Edit::Root { source });
    }
    edits.push(Edit::Delete { id: id.into() });
    Ok(edits)
}

pub fn insert(
    doc: &mut Document,
    session: Option<&Session>,
    edits: &mut Vec<Edit>,
    label: &str,
    op: Operation,
) -> Link {
    let id = fresh(doc, session, "f");
    let role = op.role();
    let feature = Feature {
        id: id.clone(),
        label: if matches!(
            label,
            "Box"
                | "Extrude"
                | "Revolve"
                | "Additive"
                | "Pocket"
                | "Rounded box"
                | "Cylinder"
                | "Obround"
                | "Stepped"
                | "Tapered"
                | "Surface hole"
                | "Mirror"
                | "Translate"
                | "Rotate"
                | "Rectangular pattern"
                | "Pattern"
                | "Placement"
                | "Union"
                | "Subtract"
                | "Intersection"
        ) {
            format!("{} {}", label, &id[1..])
        } else {
            label.into()
        },
        op,
        suppressed: false,
    };
    doc.history.push(feature.clone());
    edits.push(Edit::Insert { feature });
    Link { id, role }
}
