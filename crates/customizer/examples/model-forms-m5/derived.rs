//! Read-only dimensions projected from reviewed µcad assignments.
use super::{Entry, ModelDescriptor, Preview};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) type Output = (
    Option<String>,
    String,
    Option<(String, String, i32)>,
    Option<[String; 2]>,
    Option<[String; 2]>,
);

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Goal {
    InsideWidth,
    OpeningWidth,
    RecessWidth,
    Capacity,
    FloorArea,
}

pub(super) struct SizingValue {
    pub value: f64,
    // The recess must also leave room for the through-opening.
    pub opening: Option<f64>,
}

#[derive(Clone, PartialEq)]
enum Operand {
    Input(String),
    Earlier(usize),
}

#[derive(Clone, PartialEq)]
enum Operation {
    Length(i32),
    Area,
    Volume,
}

impl Operation {
    fn unit(&self) -> &'static str {
        match self {
            Self::Length(_) => "mm",
            Self::Area => "mm²",
            Self::Volume => "mm³",
        }
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct Dimension {
    pub label: String,
    pub formula: String,
    left: Operand,
    right: Operand,
    operation: Operation,
}

pub(super) fn resolve(
    outputs: Vec<Output>,
    descriptor: &ModelDescriptor,
) -> Result<Vec<Dimension>, String> {
    if outputs.is_empty() {
        return Ok(Vec::new());
    }
    if outputs.len() > 8 {
        return Err("Too many derived dimensions.".into());
    }
    let fields = &descriptor.schema["properties"];
    let mut available = BTreeMap::new();
    for key in &descriptor.field_order {
        let field = &fields[key];
        if field["type"] == "number"
            && field["x-unit"] == "mm"
            && field.get("x-visible-if").is_none()
            && let Some(title) = field["title"].as_str()
        {
            available.insert(
                key.clone(),
                (Operand::Input(key.clone()), title.to_owned(), "mm"),
            );
        }
    }
    let mut dimensions = Vec::new();
    for (local, label, length, area, volume) in outputs {
        let (a, b, operation) = match (length, area, volume) {
            (Some((base, offset, factor)), None, None)
                if base != offset && (1..=16).contains(&factor.unsigned_abs()) =>
            {
                (base, offset, Operation::Length(factor))
            }
            (None, Some([width, depth]), None) => (width, depth, Operation::Area),
            (None, None, Some([area, height])) => (area, height, Operation::Volume),
            _ => return Err("Check the derived dimension.".into()),
        };
        let read = |key: &str, expected: &str| {
            available
                .get(key)
                .filter(|(_, _, unit)| *unit == expected)
                .map(|(operand, title, _)| (operand.clone(), title.clone()))
                .ok_or("Missing or incompatible dimension.")
        };
        let (left, a) = read(
            &a,
            if operation == Operation::Volume {
                "mm²"
            } else {
                "mm"
            },
        )?;
        let (right, b) = read(&b, "mm")?;
        let formula = match operation {
            Operation::Length(factor) => {
                let sign = if factor < 0 { '−' } else { '+' };
                match factor.abs() {
                    1 => format!("{a} {sign} {b}"),
                    n => format!("{a} {sign} {n} × {b}"),
                }
            }
            Operation::Area | Operation::Volume => format!("{a} × {b}"),
        };
        if let Some(key) = local
            && available
                .insert(
                    key,
                    (
                        Operand::Earlier(dimensions.len()),
                        label.clone(),
                        operation.unit(),
                    ),
                )
                .is_some()
        {
            return Err("Duplicate derived dimension.".into());
        }
        dimensions.push(Dimension {
            label,
            formula,
            left,
            right,
            operation,
        });
    }
    Ok(dimensions)
}

impl Entry {
    // Accumulate at full input precision. Round only the displayed strings,
    // never an intermediate length or area used by another row.
    fn evaluate(&self, inputs: &Value) -> Vec<f64> {
        let mut values = Vec::with_capacity(self.derived.len());
        for rule in &self.derived {
            let value = |operand: &Operand| match operand {
                Operand::Input(key) => inputs[key].as_f64().expect("checked length"),
                Operand::Earlier(i) => values[*i],
            };
            let (a, b) = (value(&rule.left), value(&rule.right));
            values.push(match rule.operation {
                Operation::Length(factor) => a + f64::from(factor) * b,
                Operation::Area | Operation::Volume => a * b,
            });
        }
        values
    }

    pub(super) fn sizing_value(&self, inputs: &Value, goal: Goal) -> Option<SizingValue> {
        let expected = match goal {
            Goal::InsideWidth | Goal::OpeningWidth | Goal::RecessWidth => Operation::Length(-2),
            Goal::Capacity => Operation::Volume,
            Goal::FloorArea => Operation::Area,
        };
        if self.derived.last()?.operation != expected {
            return None;
        }
        let mut values = self.evaluate(inputs);
        // The frame publishes its recess first, then the opening calculated
        // from it. Keep the two measurements from the same evaluation.
        let opening = if goal == Goal::RecessWidth {
            let [recess, opening] = self.derived.as_slice() else {
                return None;
            };
            if recess.operation != Operation::Length(-2) || opening.left != Operand::Earlier(0) {
                return None;
            }
            values.pop()
        } else {
            None
        };
        Some(SizingValue {
            value: values.pop()?,
            opening,
        })
    }

    // Paired tray sizing relies on two independent spans with the same
    // wall offset. Check that relationship before offering the edit.
    pub(super) fn tray_floor(&self, inputs: &Value) -> Option<[f64; 3]> {
        let [width, depth, area] = self.derived.as_slice() else {
            return None;
        };
        let span = |rule: &Dimension, key: &str| {
            rule.operation == Operation::Length(-2)
                && matches!(&rule.left, Operand::Input(name) if name == key)
                && matches!(&rule.right, Operand::Input(name) if name == "wall")
        };
        if !span(width, "width")
            || !span(depth, "depth")
            || area.operation != Operation::Area
            || area.left != Operand::Earlier(0)
            || area.right != Operand::Earlier(1)
        {
            return None;
        }
        self.evaluate(inputs).try_into().ok()
    }

    pub(super) fn dimensions(&self, preview: &Preview) -> Vec<String> {
        self.evaluate(&preview.values)
            .into_iter()
            .zip(&self.derived)
            .map(|(n, rule)| display(n, rule.operation.unit()))
            .collect()
    }
}

pub(super) fn number(value: f64) -> String {
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').into()
}

pub(super) fn display(value: f64, unit: &str) -> String {
    format!("{} {unit}", number(value))
}
