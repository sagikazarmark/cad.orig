//! Private Studio contract. Only source and commands cross the editing boundary.
mod commands;
mod compile;
mod expression;
mod frames;
pub use frames::Frame;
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
