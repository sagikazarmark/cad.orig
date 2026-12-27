//! Read-only dimensions projected from reviewed µcad assignments.
use super::{Entry, ModelDescriptor, Preview};
use std::collections::BTreeMap;

pub(super) type Output = (
    Option<String>,
    String,
    Option<(String, String, i32)>,
    Option<[String; 2]>,
);

#[derive(Clone, PartialEq)]
enum Operand {
    Input(String),
    Earlier(usize),
}

#[derive(Clone, PartialEq)]
enum Operation {
    Length(i32),
    Area,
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
            available.insert(key.clone(), (Operand::Input(key.clone()), title.to_owned()));
        }
    }
    let mut dimensions = Vec::new();
    for (local, label, length, area) in outputs {
        let (a, b, operation) = match (length, area) {
            (Some((base, offset, factor)), None)
                if base != offset && (1..=16).contains(&factor.unsigned_abs()) =>
            {
                (base, offset, Operation::Length(factor))
            }
            (None, Some([width, depth])) => (width, depth, Operation::Area),
            _ => return Err("Check the derived dimension.".into()),
        };
        let read = |key: &str| {
            available
                .get(key)
                .cloned()
                .ok_or("Expected an input or earlier length.")
        };
        let (left, a) = read(&a)?;
        let (right, b) = read(&b)?;
        let formula = match operation {
            Operation::Length(factor) => {
                let sign = if factor < 0 { '−' } else { '+' };
                format!("{a} {sign} {} × {b}", factor.abs())
            }
            Operation::Area => format!("{a} × {b}"),
        };
        if matches!(operation, Operation::Length(_))
            && let Some(key) = local
            && available
                .insert(key, (Operand::Earlier(dimensions.len()), label.clone()))
                .is_some()
        {
            return Err("Duplicate derived length.".into());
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
    // never an intermediate length used by another row.
    pub(super) fn dimensions(&self, preview: &Preview) -> Vec<String> {
        let mut values = Vec::with_capacity(self.derived.len());
        for rule in &self.derived {
            let mm = |operand: &Operand| match operand {
                Operand::Input(key) => preview.values[key].as_f64().expect("checked length"),
                Operand::Earlier(i) => values[*i],
            };
            let (a, b) = (mm(&rule.left), mm(&rule.right));
            values.push(match rule.operation {
                Operation::Length(factor) => a + f64::from(factor) * b,
                Operation::Area => a * b,
            });
        }
        values
            .into_iter()
            .zip(&self.derived)
            .map(|(n, rule)| {
                let unit = match rule.operation {
                    Operation::Length(_) => "mm",
                    Operation::Area => "mm²",
                };
                let text = format!("{n:.6}");
                format!(
                    "{} {unit}",
                    text.trim_end_matches('0').trim_end_matches('.')
                )
            })
            .collect()
    }
}
