//! Private Studio contract. Only source and commands cross the editing boundary.
mod commands;
mod compile;
pub mod editing;
mod expression;
mod frames;
mod hole;
pub use frames::Frame;
pub use hole::*;
#[cfg(feature = "kernel")]
mod kernel;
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
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Y,
    Z,
}

/// Numeric properties name a parameter's sole value port by immutable ID.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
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
    pub fn open(d: &Design) -> Check<Self> {
        if let Some(issue) = crate::validate(d).into_iter().find(|i| !i.warning) {
            return Err(issue);
        }
        if d.model != Self::ID {
            return Err(issue(
                "model.unknown",
                "/model",
                "design",
                &d.model,
                "open solid-part v1",
            ));
        }
        parameters::decode(&d.parameters)
    }
}
