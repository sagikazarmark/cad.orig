//! Read-only lengths projected from reviewed µcad assignments.
use super::{Entry, ModelDescriptor, Preview};
use std::collections::BTreeMap;

pub(super) type Output = (Option<String>, String, String, String, i32);

#[derive(Clone, PartialEq)]
enum Operand {
    Input(String),
    Earlier(usize),
}

#[derive(Clone, PartialEq)]
pub(super) struct Length {
    pub label: String,
    pub formula: String,
    base: Operand,
    offset: Operand,
    factor: i32,
}

pub(super) fn resolve(
    outputs: Vec<Output>,
    descriptor: &ModelDescriptor,
) -> Result<Vec<Length>, String> {
    if outputs.is_empty() {
        return Ok(Vec::new());
    }
    if outputs.len() > 8 {
        return Err("Too many derived lengths.".into());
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
    let mut lengths = Vec::new();
    for (local, label, base, offset, factor) in outputs {
        if base == offset || !(1..=16).contains(&factor.unsigned_abs()) {
            return Err("Check the derived length.".into());
        }
        let read = |key: &str| {
            available
                .get(key)
                .cloned()
                .ok_or("Expected an input or earlier length.")
        };
        let (base, a) = read(&base)?;
        let (offset, b) = read(&offset)?;
        let sign = if factor < 0 { '−' } else { '+' };
        let formula = format!("{a} {sign} {} × {b}", factor.abs());
        if let Some(key) = local
            && available
                .insert(key, (Operand::Earlier(lengths.len()), label.clone()))
                .is_some()
        {
            return Err("Duplicate derived length.".into());
        }
        lengths.push(Length {
            label,
            formula,
            base,
            offset,
            factor,
        });
    }
    Ok(lengths)
}

impl Entry {
    // Accumulate at full input precision. Round only the displayed strings,
    // never an intermediate length used by another row.
    pub(super) fn lengths(&self, preview: &Preview) -> Vec<String> {
        let mut values = Vec::with_capacity(self.derived.len());
        for rule in &self.derived {
            let mm = |operand: &Operand| match operand {
                Operand::Input(key) => preview.values[key].as_f64().expect("checked length"),
                Operand::Earlier(i) => values[*i],
            };
            values.push(mm(&rule.base) + f64::from(rule.factor) * mm(&rule.offset));
        }
        values
            .into_iter()
            .map(|n| {
                let text = format!("{n:.6}");
                format!("{} mm", text.trim_end_matches('0').trim_end_matches('.'))
            })
            .collect()
    }
}
