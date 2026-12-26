//! Compile once at installation. Schemaform owns value validation; this
//! module restricts the UI vocabulary and checks hints before rendering.
use parameters::{Diagnostic, descriptor::ModelDescriptor};
use schemaform::{CompilationProfile, FormDefinition, JsonPointer, ui::v1 as ui};
use serde_json::Value;
use std::{
    collections::HashSet,
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
};

type Check<T> = Result<T, Diagnostic>;

pub(crate) struct Prepared {
    pub descriptor: ModelDescriptor,
    pub schema: Value,
    pub definition: FormDefinition,
    pub advanced: bool,
    pub generation: usize,
}

/// An immutable installation of a descriptor. Clone to reuse it across
/// renders. Installing again always creates a distinct replacement.
#[derive(Clone)]
pub struct FormModel(pub(crate) Rc<Prepared>);

impl PartialEq for FormModel {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

pub(crate) fn generation() -> usize {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn invalid(path: &str, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(path, "descriptor.invalid", message)
}

fn pointer(parent: &str, key: &str) -> String {
    format!("{parent}/{}", key.replace('~', "~0").replace('/', "~1"))
}

impl FormModel {
    pub fn descriptor(&self) -> &ModelDescriptor {
        &self.0.descriptor
    }

    pub fn new(descriptor: ModelDescriptor) -> Check<Self> {
        let id = &descriptor.identity;
        for (path, text) in [
            ("/identity/source", &id.source),
            ("/identity/id", &id.id),
            ("/identity/revision", &id.revision),
            ("/name", &descriptor.name),
        ] {
            if text.trim().is_empty() {
                return Err(invalid(path, "Supply a non-empty name or identifier."));
            }
        }
        if descriptor.presets.len() > 64 || descriptor.field_order.len() > 256 {
            return Err(invalid("", "Use at most 64 presets and 256 root fields."));
        }
        let mut budget = 8192;
        check_tree(&descriptor.schema, 0, &mut budget)?;
        check_tree(&descriptor.defaults, 0, &mut budget)?;
        if !descriptor.defaults.is_object() {
            return Err(invalid("/defaults", "Supply reset values as an object."));
        }
        let mut names = HashSet::new();
        for (i, preset) in descriptor.presets.iter().enumerate() {
            if preset.name.trim().is_empty() || !names.insert(&preset.name) {
                return Err(invalid(
                    &format!("/presets/{i}/name"),
                    "Give each preset a unique name.",
                ));
            }
            check_tree(&preset.values, 0, &mut budget)?;
            if !preset.values.is_object() {
                return Err(invalid(
                    &format!("/presets/{i}/values"),
                    "Supply preset values as an object.",
                ));
            }
        }
        if serde_json::to_vec(&descriptor)
            .map_err(|e| invalid("", e.to_string()))?
            .len()
            > 262144
        {
            return Err(invalid("", "Reduce the descriptor to 256 KiB."));
        }
        let root = &descriptor.schema;
        if root["type"] != "object" {
            return Err(Diagnostic::error(
                "/schema/type",
                "schema.unsupported",
                "Use an object schema at the root.",
            ));
        }
        let fields = root["properties"]
            .as_object()
            .ok_or_else(|| invalid("/schema/properties", "Supply an object of named fields."))?;
        let order: HashSet<_> = descriptor.field_order.iter().collect();
        if order.len() != descriptor.field_order.len()
            || order.len() != fields.len()
            || !fields.keys().all(|key| order.contains(key))
        {
            return Err(invalid(
                "/field_order",
                "List every root property exactly once.",
            ));
        }
        let mut schema = root.clone();
        if schema.get("$schema").is_none() {
            schema["$schema"] = "https://json-schema.org/draft/2020-12/schema".into();
        }
        let mut advanced = false;
        annotate(&mut schema, "/schema", &mut advanced)?;
        check_references(&schema, &schema, 0, &mut 16384)?;
        let order = descriptor
            .field_order
            .iter()
            .cloned()
            .map(ui::PropertyPosition::Property);
        let root_pointer = JsonPointer::parse("").map_err(|e| invalid("", e.to_string()))?;
        let auto = ui::Auto::new(ui::Binding::root(root_pointer))
            .properties(ui::PropertySelection::default().order(order));
        let definition = FormDefinition::compiler(schema.clone())
            .profile(
                CompilationProfile::standard()
                    .max_data_schema_depth(32)
                    .max_data_schema_nodes(8192)
                    .max_data_schema_references(128)
                    .max_data_schema_traversal(16384)
                    .max_definition_nodes(1024)
                    .max_controls(256),
            )
            .ui_schema(ui::UiSchema::new(ui::Element::Auto(auto)))
            .compile()
            .map_err(|e| {
                Diagnostic::error(
                    "/schema",
                    "schema.compile",
                    format!("Cannot compile this form: {e}"),
                )
            })?;
        Ok(Self(Rc::new(Prepared {
            descriptor,
            schema,
            definition,
            advanced,
            generation: generation(),
        })))
    }
}

// Schemaform resolves reachable controls. Check unused definitions too,
// and bound repeated expansion before handing the graph to the compiler.
fn check_references(root: &Value, schema: &Value, depth: usize, budget: &mut usize) -> Check<()> {
    let error = |message| Diagnostic::error("/schema", "schema.compile", message);
    if depth > 32 || *budget == 0 {
        return Err(error(
            "Check for cyclic, deeply nested or repeated references.",
        ));
    }
    *budget -= 1;
    let mut visit = |child| check_references(root, child, depth + 1, budget);
    if let Some(reference) = schema["$ref"].as_str() {
        let target = root.pointer(&reference[1..]).ok_or_else(|| {
            Diagnostic::error(
                "/schema",
                "schema.compile",
                format!("Unknown reference: {reference}"),
            )
        })?;
        visit(target)?;
    }
    for group in ["properties", "$defs"] {
        if let Some(children) = schema[group].as_object() {
            for child in children.values() {
                visit(child)?;
            }
        }
    }
    if let Some(items) = schema.get("items") {
        visit(items)?;
    }
    if let Some(arms) = schema["anyOf"].as_array() {
        for arm in arms {
            visit(arm)?;
        }
    }
    Ok(())
}

fn check_tree(value: &Value, depth: usize, budget: &mut usize) -> Check<()> {
    if depth > 32 || *budget == 0 {
        return Err(Diagnostic::error(
            "",
            "form.limit",
            "Use at most 32 levels and 8192 JSON nodes.",
        ));
    }
    *budget -= 1;
    match value {
        Value::Array(items) => {
            for item in items {
                check_tree(item, depth + 1, budget)?;
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                if key.len() > 256 {
                    return Err(invalid("", "Use keys up to 256 bytes."));
                }
                check_tree(item, depth + 1, budget)?;
            }
        }
        Value::Number(n) if n.as_f64().is_none() => return Err(invalid("", "Use finite numbers.")),
        _ => {}
    }
    Ok(())
}

pub(crate) fn check_seed(value: &Value) -> Check<()> {
    check_tree(value, 0, &mut 8192)?;
    if !value.is_object() || value.to_string().len() > 262144 {
        return Err(Diagnostic::error(
            "",
            "form.seed",
            "Supply an object up to 256 KiB.",
        ));
    }
    Ok(())
}

fn numeric_hints(field: &Value, path: &str) -> Check<()> {
    let number = |name: &str| field.get(name).and_then(Value::as_f64);
    let step = number("x-step").unwrap_or(1.);
    let lo = number("minimum");
    let hi = number("maximum");
    let slider = field["x-slider"] == true;
    if field.get("x-step").is_some() && number("x-step").is_none()
        || step <= 0.
        || (field["type"] == "integer" && step.fract() != 0.)
        || (slider || field.get("x-step").is_some())
            && !matches!(field["type"].as_str(), Some("number" | "integer"))
        || slider
            && !matches!((lo, hi), (Some(a), Some(b)) if a < b && ((b-a)/step).is_finite()
            && step <= b-a && a+step > a && b-step < b
            && (field["type"] != "integer" || a.fract() == 0. && b.fract() == 0.)
            && field.get("exclusiveMinimum").is_none() && field.get("exclusiveMaximum").is_none())
    {
        return Err(invalid(
            path,
            "Use a positive step and finite, increasing inclusive slider bounds.",
        ));
    }
    for lower in ["minimum", "exclusiveMinimum"] {
        for upper in ["maximum", "exclusiveMaximum"] {
            if let (Some(a), Some(b)) = (number(lower), number(upper))
                && (a > b || a == b && (lower != "minimum" || upper != "maximum"))
            {
                return Err(invalid(
                    path,
                    "The lower and upper bounds leave no allowed value.",
                ));
            }
        }
    }
    Ok(())
}

fn supported_type(value: &Value) -> bool {
    let concrete = |v: &Value| {
        matches!(
            v.as_str(),
            Some("object" | "array" | "number" | "integer" | "string" | "boolean")
        )
    };
    concrete(value)
        || value == "null"
        || value.as_array().is_some_and(|types| {
            types.len() == 2 && types.iter().any(|t| t == "null") && types.iter().any(concrete)
        })
}

fn annotate(field: &mut Value, path: &str, advanced: &mut bool) -> Check<()> {
    let Some(map) = field.as_object() else {
        return Err(invalid(path, "Use a schema object for each field."));
    };
    for (key, value) in map {
        let supported = match key.as_str() {
            "$schema" => value == "https://json-schema.org/draft/2020-12/schema",
            "$ref" => {
                if !value.as_str().is_some_and(|s| {
                    s.strip_prefix("#/$defs/")
                        .is_some_and(|key| !key.is_empty() && !key.contains(['/', '%', '#']))
                        && JsonPointer::parse(&s[1..]).is_ok()
                }) {
                    return Err(Diagnostic::error(
                        &pointer(path, key),
                        "schema.reference",
                        "Use a local #/$defs/ reference.",
                    ));
                }
                true
            }
            "type" => supported_type(value),
            "title" | "description" | "x-unit" => value.is_string(),
            "format" => matches!(
                value.as_str(),
                Some(
                    "color"
                        | "double"
                        | "float"
                        | "int32"
                        | "int64"
                        | "uint8"
                        | "uint16"
                        | "uint32"
                        | "uint64"
                )
            ),
            "x-slider" | "x-advanced" | "additionalProperties" => value.is_boolean(),
            "x-visible-if" | "x-disabled-if" => value.as_object().is_some_and(|v| !v.is_empty()),
            "minimum" | "maximum" | "exclusiveMinimum" | "exclusiveMaximum" | "x-step" => {
                value.is_number()
            }
            "minLength" | "maxLength" | "minItems" | "maxItems" => value.as_u64().is_some(),
            "enum" => value.as_array().is_some_and(|items| {
                let mut names = HashSet::new();
                !items.is_empty()
                    && items
                        .iter()
                        .all(|v| v.as_str().is_some_and(|s| names.insert(s)))
            }),
            "required" => value.as_array().is_some_and(|items| {
                items.iter().all(|k| {
                    k.as_str()
                        .is_some_and(|name| field["properties"].get(name).is_some())
                })
            }),
            "default" | "$defs" | "properties" | "items" | "anyOf" => true,
            _ => false,
        };
        if !supported {
            return Err(Diagnostic::error(
                &pointer(path, key),
                "schema.unsupported",
                format!("Unsupported keyword or value for {key}."),
            ));
        }
    }
    if !["type", "$ref", "anyOf", "enum"]
        .iter()
        .any(|key| field.get(key).is_some())
    {
        return Err(invalid(path, "Specify a supported field type."));
    }
    numeric_hints(field, path)?;
    *advanced |= field["x-advanced"] == true;
    if let Some(arms) = field.get_mut("anyOf") {
        let arms = arms
            .as_array_mut()
            .filter(|a| a.len() == 2 && a.iter().any(|f| f["type"] == "null"))
            .ok_or_else(|| invalid(path, "Only nullable anyOf fields are supported."))?;
        for (i, arm) in arms.iter_mut().enumerate() {
            annotate(arm, &format!("{path}/anyOf/{i}"), advanced)?;
        }
    }
    if let Some(items) = field.get_mut("items") {
        annotate(items, &format!("{path}/items"), advanced)?;
    }
    for group in ["$defs", "properties"] {
        if let Some(children) = field.get_mut(group) {
            let children = children
                .as_object_mut()
                .ok_or_else(|| invalid(path, "Use a map of field names to schemas."))?;
            for (key, child) in children {
                let location = pointer(&format!("{path}/{group}"), key);
                annotate(child, &location, advanced)?;
                if group == "properties" {
                    let label = key.replace('_', " ");
                    let mut chars = label.chars();
                    let label = format!(
                        "{}{}",
                        chars.next().unwrap_or_default().to_uppercase(),
                        chars.as_str()
                    );
                    let label = child["title"].as_str().unwrap_or(&label);
                    child["title"] = match child["x-unit"].as_str() {
                        Some(unit) => format!("{label} ({unit})"),
                        None => label.to_owned(),
                    }
                    .into();
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use schemaform::SubmissionOutcome;
    use serde_json::json;

    fn example() -> ModelDescriptor {
        serde_json::from_value(json!({
            "identity":{"source":"a","id":"plate","revision":"one"},
            "name":"Plate","description":"Test",
            "schema":{"type":"object","properties":{
                "width":{"type":"number","exclusiveMinimum":0,"maximum":10,"x-unit":"mm","default":3},
                "active":{"type":"boolean"}
            },"required":["width","active"],"additionalProperties":false},
            "field_order":["active","width"],"defaults":{"active":false}
        })).unwrap()
    }

    #[test]
    fn data_errors_keep_the_seed_editable_without_default_injection() {
        let desc = example();
        let model = FormModel::new(desc.clone()).unwrap();
        assert_eq!(model.descriptor(), &desc);
        assert_eq!(model.0.schema["properties"]["width"]["title"], "Width (mm)");
        for (seed, valid) in [
            (desc.defaults, false),
            (json!({"width":null,"active":false}), false),
            (json!({"width":0,"active":false}), false),
            (json!({"width":0.001,"active":false}), true),
            (json!({"width":10,"active":true}), true),
            (json!({"width":10.1,"active":true}), false),
        ] {
            let mut form = model.0.definition.create_form(seed.clone()).unwrap();
            assert_eq!(form.form_data(), &seed);
            assert_eq!(
                matches!(
                    form.prepare_submission().into_parts().1,
                    SubmissionOutcome::Ready(_)
                ),
                valid
            );
        }
    }

    #[test]
    fn installation_distinguishes_even_identical_replacements() {
        let mut desc = example();
        let model = FormModel::new(desc.clone()).unwrap();
        assert!(model == model.clone());
        assert!(model != FormModel::new(desc.clone()).unwrap());
        desc.field_order.reverse();
        assert_ne!(
            model.0.generation,
            FormModel::new(desc.clone()).unwrap().0.generation
        );
        desc.schema["properties"]["width"]["maximum"] = 20.into();
        assert!(model != FormModel::new(desc).unwrap());
    }

    #[test]
    fn reject_bad_definitions_before_rendering() {
        for field in [
            json!(false),
            json!({}),
            json!({"type":"object","properties":5}),
            json!({"type":"number","minimum":2,"maximum":1}),
            json!({"type":"number","x-step":0}),
            json!({"type":"number","minimum":1,"x-slider":true}),
            json!({"type":"number","minimum":1,"maximum":1,"x-slider":true}),
            json!({"type":"integer","minimum":1.5,"maximum":4,"x-slider":true}),
            json!({"type":"string","enum":["duplicate","duplicate"]}),
            json!({"type":"object","properties":{},"required":["absent"]}),
            json!({"type":"string","pattern":"unsafe"}),
            json!({"$ref":"#/$defs/missing"}),
            json!({"$ref":"https://example.invalid/x"}),
        ] {
            let mut desc = example();
            desc.schema["properties"]["width"] = field.clone();
            assert!(FormModel::new(desc).is_err(), "{field}");
        }
        let mut desc = example();
        desc.field_order = vec!["width".into(), "width".into()];
        assert_eq!(FormModel::new(desc).err().unwrap().path, "/field_order");
        let mut desc = example();
        desc.schema["properties"] = Value::Null;
        assert_eq!(
            FormModel::new(desc).err().unwrap().path,
            "/schema/properties"
        );
    }

    #[test]
    fn cycles_and_work_limits() {
        let mut desc = example();
        desc.schema["$defs"] = json!({"loop":{"$ref":"#/$defs/loop"}});
        assert!(FormModel::new(desc.clone()).is_err());
        desc.schema["properties"]["width"] = json!({"$ref":"#/$defs/loop"});
        assert!(FormModel::new(desc).is_err());
        let mut desc = example();
        for _ in 0..34 {
            desc.schema = json!({"items":desc.schema});
        }
        assert_eq!(FormModel::new(desc).err().unwrap().code, "form.limit");
        assert!(check_seed(&json!({"a":vec![0;8192]})).is_err());
        assert!(check_seed(&json!({"a":"x".repeat(262144)})).is_err());
    }
}
