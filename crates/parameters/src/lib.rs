//! Typed design documents, independent of geometry and user interfaces.
use schemars::{JsonSchema, generate::SchemaSettings};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use serde_path_to_error::Segment;

pub mod descriptor;
mod rigid;
pub use rigid::Rigid;

pub trait Parameters: Default + Serialize + DeserializeOwned + JsonSchema {
    const ID: &'static str;
    const NAME: &'static str;
    const DESCRIPTION: &'static str;
    const VERSION: u32 = 1;
    /// Called only on structurally valid, in-range values.
    fn validate(&self) -> Vec<Diagnostic> {
        vec![]
    }
    /// Models with a strict wire format can also check the original JSON
    /// representation (Serde may accept multiple encodings of one value).
    fn validate_source(&self, _source: &Value) -> Vec<Diagnostic> {
        self.validate()
    }
    fn presets() -> Vec<(&'static str, Self)> {
        vec![]
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub path: String,
    pub code: String,
    pub message: String,
    pub warning: bool,
}

impl Diagnostic {
    pub fn error(path: &str, code: &str, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            code: code.into(),
            message: message.into(),
            warning: false,
        }
    }
    pub fn warning(path: &str, code: &str, message: impl Into<String>) -> Self {
        Self {
            warning: true,
            ..Self::error(path, code, message)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Design {
    pub format_version: u32,
    pub model: String,
    pub model_version: u32,
    pub parameters: Value,
}

impl Design {
    pub fn new<T: Parameters>(values: &T) -> Self {
        Self {
            format_version: 1,
            model: T::ID.into(),
            model_version: T::VERSION,
            parameters: serde_json::to_value(values).expect("parameters must serialize to JSON"),
        }
    }
}

/// Keep arbitrary-precision form and file spellings out of comparisons with
/// the binary64 worker. Keep integers intact except `-0`, which the native
/// JSON reader decodes as a float, including in signed integer fields.
pub fn normalize_numbers(value: &mut Value) {
    match value {
        Value::Number(n) => {
            if let Some(v) = n.as_f64()
                && (n.is_f64() || (v == 0.0 && v.is_sign_negative()))
            {
                *value = Value::from(v);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(normalize_numbers),
        Value::Object(o) => o.values_mut().for_each(normalize_numbers),
        _ => {}
    }
}

/// Type erasure stops here. Only the typed model callback sees decoded values.
#[derive(Debug, Clone, Serialize)]
pub struct Spec {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub version: u32,
    pub schema: Value,
    pub defaults: Design,
    pub presets: Vec<(String, Design)>,
    #[serde(skip)]
    check: fn(&Value) -> Vec<Diagnostic>,
}

impl PartialEq for Spec {
    fn eq(&self, other: &Self) -> bool {
        (self.id, self.version) == (other.id, other.version)
            && self.schema == other.schema
            && self.presets == other.presets
            && self.defaults == other.defaults
            && self.name == other.name
            && self.description == other.description
    }
}

impl Spec {
    pub fn of<T: Parameters>() -> Self {
        let settings = SchemaSettings::draft2020_12().with(|s| s.inline_subschemas = true);
        let schema = settings.into_generator().into_root_schema_for::<T>();
        let defaults = Design::new(&T::default());
        let mut schema = Value::from(schema);
        schema["default"] = defaults.parameters.clone();
        Self {
            id: T::ID,
            name: T::NAME,
            description: T::DESCRIPTION,
            version: T::VERSION,
            schema,
            defaults,
            presets: T::presets()
                .into_iter()
                .map(|(n, p)| (n.into(), Design::new(&p)))
                .collect(),
            check: |p| match decode::<T>(p) {
                Ok(t) => t.validate_source(p),
                Err(d) => vec![d],
            },
        }
    }
    pub fn validate(&self, d: &Design) -> Vec<Diagnostic> {
        let mut issues = vec![];
        if d.format_version != 1 {
            issues.push(Diagnostic::error(
                "/format_version",
                "format.version",
                "Only design format 1 is supported",
            ));
        }
        if d.model != self.id {
            issues.push(Diagnostic::error(
                "/model",
                "model.unknown",
                format!("Expected {}", self.id),
            ));
        }
        if d.model_version != self.version {
            issues.push(Diagnostic::error(
                "/model_version",
                "model.version",
                format!("{} requires version {}", self.name, self.version),
            ));
        }
        if issues.is_empty() {
            limits(&self.schema, &d.parameters, "", &mut issues);
            if issues.is_empty() {
                issues = (self.check)(&d.parameters);
            }
        }
        issues
    }
}

fn child(path: &str, key: &str) -> String {
    format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"))
}

pub fn decode<T: DeserializeOwned>(value: &Value) -> Result<T, Diagnostic> {
    serde_path_to_error::deserialize(value).map_err(|e| {
        let mut path = String::new();
        for segment in e.path() {
            match segment {
                Segment::Seq { index } => path = child(&path, &index.to_string()),
                Segment::Map { key } => path = child(&path, key),
                _ => {}
            }
        }
        let message = e.inner().to_string();
        if let Some(key) = message
            .strip_prefix("missing field `")
            .and_then(|s| s.split('`').next())
        {
            path = child(&path, key);
        }
        Diagnostic::error(&path, "value.type", message)
    })
}

// Supported validation vocabulary, complementing serde's structural checks.
fn limits(schema: &Value, value: &Value, path: &str, issues: &mut Vec<Diagnostic>) {
    if value.is_null() {
        return;
    }
    if let Some(arms) = schema["anyOf"].as_array()
        && arms.len() == 2
        && arms.iter().any(|a| a["type"] == "null")
        && let Some(inner) = arms.iter().find(|a| a["type"] != "null")
    {
        limits(inner, value, path, issues);
    }
    let rule = match value {
        Value::Array(a) => Some((a.len() as f64, "minItems", "maxItems")),
        Value::String(s) => Some((s.chars().count() as f64, "minLength", "maxLength")),
        Value::Number(n) => n.as_f64().map(|v| (v, "minimum", "maximum")),
        _ => None,
    };
    if let Some((v, min, max)) = rule {
        for (key, lower) in [(min, true), (max, false)] {
            if let Some(bound) = schema[key].as_f64()
                && (if lower { v < bound } else { v > bound })
            {
                issues.push(Diagnostic::error(
                    path,
                    "value.range",
                    format!("{key}: {bound} (received {v})"),
                ));
            }
        }
    }
    if let Some(fields) = schema["properties"].as_object() {
        for (key, sub) in fields {
            if let Some(v) = value.get(key) {
                limits(sub, v, &child(path, key), issues);
            } else if schema["required"]
                .as_array()
                .is_some_and(|r| r.iter().any(|s| s == key))
            {
                issues.push(Diagnostic::error(
                    &child(path, key),
                    "value.required",
                    "Required field is missing",
                ));
            }
        }
    }
    if let Some(items) = value.as_array()
        && let Some(sub) = schema.get("items")
    {
        for (i, v) in items.iter().enumerate() {
            limits(sub, v, &child(path, &i.to_string()), issues);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Serialize, Deserialize, JsonSchema, Default)]
    #[serde(deny_unknown_fields)]
    struct Plate {
        points: Vec<Point>,
    }
    #[derive(Serialize, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    struct Point {
        #[schemars(range(min = 1, max = 10))]
        x: f64,
    }
    impl Parameters for Plate {
        const ID: &str = "plate";
        const NAME: &str = "Plate";
        const DESCRIPTION: &str = "Test";
    }
    #[test]
    fn typed_roundtrip_and_nested_limits() {
        let s = Spec::of::<Plate>();
        let mut d: Design =
            serde_json::from_slice(&serde_json::to_vec(&s.defaults).unwrap()).unwrap();
        assert_eq!(d, s.defaults);
        assert!(s.validate(&d).is_empty());
        for x in [serde_json::json!(-1), serde_json::json!("3."), Value::Null] {
            d.parameters = serde_json::json!({"points":[{"x":x}]});
            assert_eq!(s.validate(&d)[0].path, "/points/0/x");
        }
        d.parameters = serde_json::json!({"points":[{}]});
        assert_eq!(s.validate(&d)[0].path, "/points/0/x");
        d.format_version = 2;
        d.model_version = 0;
        assert_eq!(s.validate(&d).len(), 2);
        assert!(serde_json::from_str::<Design>("{}").is_err());
    }
}
