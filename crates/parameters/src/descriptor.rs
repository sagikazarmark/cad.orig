//! Owned form metadata. This is a runtime projection, not a document format.
//! Providers retain validation, bindings and any executable model state.
use crate::Spec;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Scope local IDs by source. Change revision when the definition, bindings
/// or provider semantics change, never for a user edit or a label lookup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelIdentity {
    pub source: String,
    pub id: String,
    pub revision: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub name: String,
    pub values: Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelDescriptor {
    pub identity: ModelIdentity,
    pub name: String,
    pub description: String,
    pub schema: Value,
    /// Known reset values. Absent properties stay absent, even if the
    /// schema carries a `default` annotation.
    pub defaults: Value,
    #[serde(default)]
    pub presets: Vec<Preset>,
    /// Top-level property names in display order, independent of JSON map order.
    pub field_order: Vec<String>,
}

impl From<&Spec> for ModelDescriptor {
    fn from(spec: &Spec) -> Self {
        Self {
            identity: ModelIdentity {
                source: "builtin".into(),
                id: spec.id.into(),
                revision: spec.version.to_string(),
            },
            name: spec.name.into(),
            description: spec.description.into(),
            schema: spec.schema.clone(),
            defaults: spec.defaults.parameters.clone(),
            presets: spec
                .presets
                .iter()
                .map(|(name, design)| Preset {
                    name: name.clone(),
                    values: design.parameters.clone(),
                })
                .collect(),
            field_order: spec.schema["properties"]
                .as_object()
                .into_iter()
                .flat_map(|fields| fields.keys().cloned())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn owned_round_trip_keeps_presence_and_order() {
        let descriptor: ModelDescriptor = {
            let input = json!({
                "identity":{"source":"local","id":"plate","revision":"r1"},
                "name":"Plate","description":"Example",
                "schema":{"type":"object","properties":{
                    "z":{"type":"integer"},"a":{"type":"boolean"},
                    "n":{"type":["string","null"]},"missing":{"type":"number","default":10}
                }},
                "field_order":["z","a","missing","n"],
                "defaults":{"a":false,"n":null,"z":0},
                "presets":[{"name":"Alternate","values":{"z":2}}]
            })
            .to_string();
            serde_json::from_str(&input).unwrap()
        };
        assert_eq!(descriptor.defaults.get("missing"), None);
        assert_eq!(descriptor.defaults.get("n"), Some(&Value::Null));
        assert_eq!(descriptor.defaults["z"], 0);
        assert_eq!(descriptor.defaults["a"], false);
        assert_eq!(descriptor.field_order, ["z", "a", "missing", "n"]);
        let bytes = serde_json::to_vec(&descriptor).unwrap();
        let mut other: ModelDescriptor = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(descriptor, other);
        other.field_order.reverse();
        assert_ne!(descriptor, other);
        other.field_order.reverse();
        other.identity.source.push('2');
        assert_ne!(descriptor, other);
        assert!(serde_json::from_str::<ModelDescriptor>("{}").is_err());
    }
}
