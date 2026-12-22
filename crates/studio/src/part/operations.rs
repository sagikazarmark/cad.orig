use super::*;
use std::collections::BTreeSet;

pub const OPERATIONS: [&str; 7] = [
    "Translate",
    "Rotate",
    "Rectangular pattern",
    "Union",
    "Subtract",
    "Intersection",
    "Add parameter",
];

pub fn kind(op: &Operation) -> &'static str {
    use Operation::*;
    match op {
        Box { .. } => "Box",
        RoundedBox { .. } => "Rounded box",
        Cylinder { .. } => "Cylinder",
        Translate { .. } => "Translate",
        Rotate { .. } => "Rotate",
        RectangularPattern { .. } => "Rectangular pattern",
        Difference { .. } => "Subtract",
        Union { .. } => "Union",
        Intersection { .. } => "Intersection",
    }
}

pub fn consumers(doc: &Document, id: &str) -> Vec<String> {
    let plan = doc.compile().unwrap();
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
        ("Subtract", 0) => (Port::Target, "Target".into(), false),
        ("Subtract", _) => (Port::Cutter { index: i - 1 }, format!("Cutter {i}"), true),
        ("Union" | "Intersection", 0) => (Port::Left, "Left".into(), false),
        ("Union" | "Intersection", _) => (Port::Right, "Right".into(), false),
        _ => (Port::Input, "Input".into(), kind == "Rectangular pattern"),
    }
}

pub fn link(doc: &Document, id: &str) -> Result<Link, String> {
    let producer = doc
        .history
        .iter()
        .find(|f| f.id == id)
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
    pub existing: bool,
    pub output: bool,
    pub axis: Option<Axis>,
    pub ports: Vec<String>,
    pub detached: BTreeSet<usize>,
    pub cutter: String,
    pub pattern: bool,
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
        label: label.into(),
        op,
        suppressed: false,
    };
    doc.history.push(feature.clone());
    edits.push(Edit::Insert { feature });
    Link { id, role }
}
