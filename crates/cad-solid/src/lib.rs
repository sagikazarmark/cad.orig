//! Headless solid documents, commands, construction frames and optional evaluation.
mod commands;
mod compile;
mod contour;
mod drawing;
pub use drawing::{DrawTool, Drawing};
pub mod editing;
mod expression;
mod extrusion;
mod finish;
mod frames;
mod hole;
mod revolve;
mod selection;
mod sketch;
mod solve;
pub use frames::Frame;
pub use hole::*;
pub use sketch::*;
pub use solve::Solution;
#[cfg(test)]
mod extrusion_tests;
#[cfg(test)]
mod finish_tests;
#[cfg(feature = "kernel")]
mod kernel;
#[cfg(test)]
mod revolve_tests;
#[cfg(test)]
mod selection_tests;
#[cfg(test)]
mod tests;
pub use commands::*;
pub use compile::Explanation;
pub use expression::*;
#[cfg(feature = "kernel")]
pub use kernel::{Evaluation, Trace};
use parameters::{Design, Diagnostic, Parameters};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type Check<T> = Result<T, Diagnostic>;

fn issue(
    code: &str,
    path: &str,
    id: &str,
    actual: impl std::fmt::Display,
    repair: &str,
) -> Diagnostic {
    Diagnostic::error(path, code, format!("{id}: got {actual}; {repair}"))
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Document {
    #[schemars(length(max = 64))]
    pub parameters: Vec<Parameter>,
    #[schemars(length(min = 1, max = 32))]
    pub history: Vec<Feature>,
    pub root: Link,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub id: String,
    pub symbol: String,
    pub label: String,
    pub expr: Expr,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Feature {
    pub id: String,
    pub label: String,
    pub suppressed: bool,
    pub op: Operation,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub id: String,
    pub role: Role,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Solid,
    Pattern,
    Sketch,
    Selection,
}

/// Document-local identity. Edge IDs name corner points, face IDs name
/// boundary lines. No kernel handle, dimension or mesh index is persisted.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Member {
    Edge(String),
    Face(String),
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ThroughCut {
    pub feature: String,
    pub sketch: String,
    pub profile: String,
    pub circle: String,
    pub center: String,
    pub direction: Normal,
}

/// Positive XY stock. Start at min X, min Y and go counterclockwise.
/// Each side begins at the corresponding corner, regardless of winding.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Lineage {
    pub extrusion: String,
    pub sketch: String,
    pub profile: String,
    pub corners: [String; 4],
    pub sides: [String; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "ThroughCut")]
    pub cut: Option<ThroughCut>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub lineage: Lineage,
    pub member: Member,
}

/// Solved through-cut geometry, local to an evaluated preview.
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Bore {
    pub center: [f64; 2],
    pub radius: f64,
}

/// Expected geometry only; interaction additionally requires live kernel
/// and displayed scene checks on the same accepted build.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct SelectionMap {
    /// Scale of arithmetic used to solve the stock and bore coordinates.
    /// Transient only; never part of a reference or a geometry signature.
    #[serde(skip)]
    pub operand_scale: CornerScale,
    pub lineage: Lineage,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bore: Option<Bore>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CornerScale {
    stock: [f64; 2],
    bore: [f64; 2],
}

impl SelectionMap {
    pub fn contains(&self, reference: &Reference) -> bool {
        self.lineage == reference.lineage
            && match &reference.member {
                Member::Edge(point) => self.lineage.corners.contains(point),
                Member::Face(line) => self.lineage.sides.contains(line),
            }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Y,
    Z,
}

/// Direction along the sketch's oriented U × V normal.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Normal {
    Positive,
    Negative,
}

/// Right-hand rotation around the selected directed axis.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SweepDirection {
    Positive,
    Negative,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PocketDepth {
    Blind(String),
    ThroughAll,
}

/// Numeric properties name a parameter's sole value port by immutable ID.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    Sketch(Sketch),
    Extrude {
        sketch: Link,
        profile: String,
        direction: Normal,
        depth: String,
    },
    Additive {
        target: Link,
        sketch: Link,
        profile: String,
        direction: Normal,
        depth: String,
    },
    Pocket {
        target: Link,
        sketch: Link,
        profile: String,
        direction: Normal,
        depth: PocketDepth,
    },
    Revolve {
        sketch: Link,
        profile: String,
        axis: String,
        angle: String,
        direction: SweepDirection,
    },
    Selection {
        target: Link,
        reference: Box<Reference>,
    },
    Fillet {
        target: Link,
        selection: Link,
        expected: Box<Reference>,
        radius: String,
    },
    Chamfer {
        target: Link,
        selection: Link,
        expected: Box<Reference>,
        setback: String,
    },
    Box {
        width: String,
        depth: String,
        height: String,
    },
    RoundedBox {
        width: String,
        depth: String,
        height: String,
        radius: String,
    },
    Cylinder {
        diameter: String,
        height: String,
    },
    /// Y-major capsule, length is overall including the two half circles.
    Obround {
        width: String,
        length: String,
        height: String,
    },
    /// Enlarged profile at +Z. Depth includes any cutter overrun.
    Stepped {
        diameter: String,
        head: String,
        height: String,
        recess: String,
    },
    Tapered {
        diameter: String,
        head: String,
        height: String,
        recess: String,
    },
    SurfaceHole(Hole),
    Mirror {
        input: Link,
        axis: Axis,
        offset: String,
    },
    Translate {
        input: Link,
        x: String,
        y: String,
        z: String,
    },
    Rotate {
        input: Link,
        axis: Axis,
        angle: String,
    },
    RectangularPattern {
        input: Link,
        pitch_x: String,
        pitch_y: String,
        count_x: String,
        count_y: String,
    },
    Union {
        left: Link,
        right: Link,
    },
    Difference {
        target: Link,
        cutters: Vec<Link>,
    },
    Intersection {
        left: Link,
        right: Link,
    },
}

impl Default for Document {
    fn default() -> Self {
        Self {
            parameters: vec![Parameter {
                id: "size".into(),
                symbol: "size".into(),
                label: "Side".into(),
                expr: Expr::Literal {
                    unit: Unit::Mm,
                    value: 10.,
                },
            }],
            history: vec![Feature {
                id: "block".into(),
                label: "Block".into(),
                suppressed: false,
                op: Operation::Box {
                    width: "size".into(),
                    depth: "size".into(),
                    height: "size".into(),
                },
            }],
            root: Link {
                id: "block".into(),
                role: Role::Solid,
            },
        }
    }
}
impl Parameters for Document {
    const ID: &str = "solid-part";
    const VERSION: u32 = 2;
    const NAME: &str = "Solid part";
    const DESCRIPTION: &str =
        "One printable solid from a linked feature history. Edit with cad solid.";
    fn validate(&self) -> Vec<Diagnostic> {
        self.compile().err().into_iter().collect()
    }
    fn validate_source(&self, source: &serde_json::Value) -> Vec<Diagnostic> {
        self.compile()
            .and_then(|_| check_wire(source, &serde_json::json!(self), ""))
            .err()
            .into_iter()
            .collect()
    }
}

// Structs also deserialize from sequences, and unit variants from tagged
// nulls. Require exactly the emitted shape, allowing integer spellings of f64.
fn check_wire(source: &serde_json::Value, typed: &serde_json::Value, path: &str) -> Check<()> {
    use serde_json::Value::*;
    match (source, typed) {
        (Object(a), Object(b)) if a.len() == b.len() => {
            for (key, value) in b {
                if let Some(got) = a.get(key) {
                    check_wire(got, value, &format!("{path}/{key}"))?;
                } else {
                    return Err(issue(
                        "doc.object",
                        path,
                        key,
                        "missing field",
                        "use named fields",
                    ));
                }
            }
        }
        (Array(a), Array(b)) if a.len() == b.len() => {
            for (i, (got, value)) in a.iter().zip(b).enumerate() {
                check_wire(got, value, &format!("{path}/{i}"))?;
            }
        }
        (Number(_), Number(_)) | (String(_), String(_)) | (Bool(_), Bool(_)) => {}
        _ => {
            return Err(issue(
                "doc.encoding",
                path,
                "input",
                "alternate JSON representation",
                "use named objects and string enum values",
            ));
        }
    }
    Ok(())
}
impl Document {
    /// Editing these designs requires a kernel check before publication,
    /// including when a profile feature is outside the current root.
    pub fn has_profiles(&self) -> bool {
        self.history.iter().any(|f| {
            matches!(
                f.op,
                Operation::Extrude { .. }
                    | Operation::Additive { .. }
                    | Operation::Pocket { .. }
                    | Operation::Revolve { .. }
                    | Operation::Fillet { .. }
                    | Operation::Chamfer { .. }
            )
        })
    }

    pub fn open(d: &Design) -> Check<Self> {
        static SPEC: std::sync::LazyLock<parameters::Spec> =
            std::sync::LazyLock::new(parameters::Spec::of::<Document>);
        if d.model != Self::ID {
            return Err(issue(
                "model.unknown",
                "/model",
                "design",
                &d.model,
                "open solid-part v2",
            ));
        }
        if let Some(issue) = SPEC.validate(d).into_iter().find(|i| !i.warning) {
            return Err(issue);
        }
        parameters::decode(&d.parameters)
    }
}
