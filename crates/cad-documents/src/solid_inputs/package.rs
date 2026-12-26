//! Experimental, self-contained native template. The wire record is private:
//! every caller must pass the same bounded reader before obtaining bindings.
use super::{Design, Diagnostic, ModelIdentity, SolidInputs, Value, json};
use cad_solid::{Document, Expr, Operation, Unit};
use parameters::descriptor::Preset;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_BYTES: usize = 256 * 1024;
type Check<T> = Result<T, Diagnostic>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    kind: String,
    version: u32,
    identity: ModelIdentity,
    name: String,
    description: String,
    notice: String,
    design: Design,
    fields: Vec<Field>,
    presets: Vec<Preset>,
    overrides: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub key: String,
    pub parameter: String,
    pub label: String,
    pub description: String,
    pub unit: String,
    pub minimum: f64,
    pub maximum: f64,
    pub step: f64,
}

/// Author-supplied metadata. Construction always comes from a separate
/// native design; the writer uses the same checks as a fresh installation.
#[derive(Clone)]
pub struct Publication {
    pub identity: ModelIdentity,
    pub name: String,
    pub description: String,
    pub notice: String,
    pub fields: Vec<Field>,
    pub presets: Vec<Preset>,
}

impl Publication {
    /// Ordered, eligible (parameter ID, label, default in mm) choices.
    /// Compilation still rechecks bindings against the supplied design.
    pub fn choices(design: &Design) -> Check<Vec<(String, String, f64)>> {
        let doc = Document::open(design)?;
        supported(&doc)?;
        let plan = doc.compile()?;
        Ok(doc
            .parameters
            .into_iter()
            .filter_map(|p| {
                let Expr::Literal {
                    unit: Unit::Mm,
                    value,
                } = p.expr
                else {
                    return None;
                };
                let mut affected = BTreeSet::from([p.id.clone()]);
                plan.include_consumers(&mut affected);
                (value > 0. && affected.contains(&doc.root.id)).then_some((p.id, p.label, value))
            })
            .collect())
    }

    pub fn compile(self, design: &Design) -> Check<Template> {
        let wire = Envelope {
            kind: "cad-template".into(),
            version: 1,
            design: design.clone(),
            identity: self.identity,
            name: self.name,
            description: self.description,
            notice: self.notice,
            fields: self.fields,
            presets: self.presets,
            overrides: BTreeMap::new(),
        };
        Template::read(&serde_json::to_vec(&wire).map_err(|e| invalid("", e.to_string()))?)
    }
}

pub struct Template {
    original: Value,
    inputs: SolidInputs,
    initial: Value,
    notice: String,
}

fn invalid(path: &str, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(path, "template.invalid", message)
}

fn supported(doc: &Document) -> Check<()> {
    for (i, feature) in doc.history.iter().enumerate() {
        if feature.suppressed
            || !matches!(
                feature.op,
                Operation::Sketch(_) | Operation::Extrude { .. } | Operation::Pocket { .. }
            )
        {
            return Err(invalid(
                &format!("/design/parameters/history/{i}"),
                "Version 1 supports only unsuppressed sketches, extrusions and pockets.",
            ));
        }
    }
    Ok(())
}

fn text(path: &str, value: &str, limit: usize) -> Check<()> {
    if value.trim().is_empty() || value.len() > limit || value.chars().any(char::is_control) {
        return Err(invalid(
            path,
            format!("Supply plain text of 1–{limit} bytes."),
        ));
    }
    Ok(())
}

fn decode(bytes: &[u8]) -> Check<(Value, Envelope)> {
    cad_input::preflight(bytes, MAX_BYTES)?;
    let syntax = |e: serde_json::Error| invalid("", e.to_string());
    let raw: Value = serde_json::from_slice(bytes).map_err(syntax)?;
    if raw["kind"] != "cad-template" || raw["version"].as_u64() != Some(1) {
        return Err(Diagnostic::error(
            "",
            "template.version",
            "Expected cad-template version 1.",
        ));
    }
    // Serde also accepts positional arrays for structs. The envelope requires
    // named records; native validate_source checks the construction itself.
    for key in ["identity", "design"] {
        if !raw[key].is_object() {
            return Err(invalid(&format!("/{key}"), "Expected an object."));
        }
    }
    for (key, min, max) in [("fields", 1, 16), ("presets", 0, 16)] {
        if !raw[key].as_array().is_some_and(|rows| {
            (min..=max).contains(&rows.len()) && rows.iter().all(Value::is_object)
        }) {
            return Err(invalid(
                &format!("/{key}"),
                format!("Expected {min}–{max} objects."),
            ));
        }
    }
    let wire = serde_json::from_value(raw.clone()).map_err(syntax)?;
    Ok((raw, wire))
}

impl Template {
    /// Validate the complete interface and native plans. Each design still
    /// requires an accepted kernel build before displaying or using geometry.
    pub fn read(bytes: &[u8]) -> Check<Self> {
        let (original, wire) = decode(bytes)?;
        let Envelope {
            kind,
            version,
            identity,
            name,
            description,
            notice,
            design,
            fields,
            presets,
            overrides,
        } = wire;
        debug_assert_eq!((kind.as_str(), version), ("cad-template", 1));
        text("/identity/source", &identity.source, 64)?;
        text("/identity/id", &identity.id, 64)?;
        text("/identity/revision", &identity.revision, 64)?;
        text("/name", &name, 128)?;
        text("/description", &description, 1024)?;
        text("/notice", &notice, 2048)?;
        let pairs = fields
            .iter()
            .map(|f| (f.key.as_str(), f.parameter.as_str()))
            .collect::<Vec<_>>();
        let mut inputs = SolidInputs::new(&design, identity, &name, &description, &pairs)?;
        let doc = inputs.source.document();
        supported(doc)?;
        for (i, f) in fields.into_iter().enumerate() {
            let path = format!("/fields/{i}");
            text(&format!("{path}/key"), &f.key, 64)?;
            text(&format!("{path}/label"), &f.label, 128)?;
            text(&format!("{path}/description"), &f.description, 512)?;
            if f.unit != "mm"
                || !(0. < f.minimum
                    && f.minimum < f.maximum
                    && f.maximum.is_finite()
                    && f.step > 0.
                    && f.step <= f.maximum - f.minimum
                    && f.minimum + f.step > f.minimum
                    && f.maximum - f.step < f.maximum)
            {
                return Err(invalid(
                    &path,
                    "Use a positive mm range and a usable positive step.",
                ));
            }
            let binding = inputs.bindings.get_mut(&f.key).expect("checked field");
            if !binding.affected.contains(&doc.root.id) {
                return Err(invalid(
                    &path,
                    "Publish a dimension used by the output solid.",
                ));
            }
            binding.range = Some(f.minimum..=f.maximum);
            inputs.descriptor.schema["properties"][&f.key] = json!({
                "type":"number","title":f.label,"description":f.description,"x-unit":"mm",
                "minimum":f.minimum,"maximum":f.maximum,"x-step":f.step
            });
        }
        inputs.evaluate(&inputs.descriptor.defaults, None)?;
        let mut names = BTreeSet::new();
        for (i, preset) in presets.iter().enumerate() {
            let path = format!("/presets/{i}");
            text(&format!("{path}/name"), &preset.name, 128)?;
            if !names.insert(preset.name.trim()) {
                return Err(invalid(
                    &format!("{path}/name"),
                    "Use a distinct preset name.",
                ));
            }
            inputs.evaluate(&preset.values, None).map_err(|mut d| {
                d.path = format!("{path}/values{}", d.path);
                d
            })?;
        }
        inputs.descriptor.presets = presets;
        let mut initial = inputs.descriptor.defaults.clone();
        for (field, value) in overrides {
            initial[field] = value;
        }
        inputs.evaluate(&initial, None)?;
        Ok(Self {
            original,
            inputs,
            initial,
            notice,
        })
    }

    pub fn inputs(&self) -> &SolidInputs {
        &self.inputs
    }

    pub fn into_inputs(self) -> SolidInputs {
        self.inputs
    }

    pub fn initial(&self) -> &Value {
        &self.initial
    }

    pub fn notice(&self) -> &str {
        &self.notice
    }

    /// Capture the full definition with this edit. An identity
    /// match alone never authorizes rebinding to a different construction.
    pub fn variant(&self, values: &Value) -> Check<Vec<u8>> {
        let proposal = self.inputs.evaluate(values, None)?;
        let mut snapshot = self.original.clone();
        snapshot["overrides"] = proposal.overrides;
        let bytes = serde_json::to_vec(&snapshot).map_err(|e| invalid("", e.to_string()))?;
        cad_input::preflight(&bytes, MAX_BYTES)?;
        Ok(bytes)
    }
}
