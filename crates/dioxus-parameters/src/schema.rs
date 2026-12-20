use serde_json::Value;

pub fn child(path: &str, key: &str) -> String {
    format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"))
}

pub fn label(key: &str) -> String {
    let text = key.replace(['_', '-'], " ");
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => text,
    }
}

pub fn matches_siblings(condition: &Value, siblings: &Value) -> bool {
    condition
        .as_object()
        .is_some_and(|conditions| conditions.iter().all(|(k, v)| siblings.get(k) == Some(v)))
}

// Schemars uses a nullable type array for primitives, but can wrap nested
// schemas in anyOf. Keep field annotations on the wrapper in either case.
pub fn unpack(schema: &Value) -> (&Value, bool) {
    if let Some(arms) = schema["anyOf"].as_array()
        && arms.len() == 2
        && let Some(i) = arms.iter().position(|a| a["type"] == "null")
    {
        return (&arms[1 - i], true);
    }
    let nullable = schema["type"]
        .as_array()
        .is_some_and(|types| types.iter().any(|t| t == "null"));
    (schema, nullable)
}

pub fn kind(schema: &Value) -> &str {
    match &schema["type"] {
        Value::Array(types) => types.iter().find(|t| *t != "null").and_then(Value::as_str),
        ty => ty.as_str(),
    }
    .unwrap_or("")
}

// Introduce a non-null value for a newly enabled option or list entry.
// The model's diagnostics still apply (e.g. custom uniqueness rules).
pub fn seed(schema: &Value) -> Value {
    let (inner, _) = unpack(schema);
    for candidate in [&schema["default"], &inner["default"], &inner["const"]] {
        if !candidate.is_null() {
            return candidate.clone();
        }
    }
    if let Some(first) = inner["enum"]
        .as_array()
        .and_then(|a| a.iter().find(|v| !v.is_null()))
    {
        return first.clone();
    }
    match kind(inner) {
        "object" => Value::Object(
            inner["properties"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(key, field)| {
                    let value = if unpack(field).1 {
                        field["default"].clone()
                    } else {
                        seed(field)
                    };
                    (key.clone(), value)
                })
                .collect(),
        ),
        "array" => {
            let count = inner["minItems"].as_u64().unwrap_or_default();
            Value::Array((0..count).map(|_| seed(&inner["items"])).collect())
        }
        "number" | "integer" => {
            if inner["minimum"].as_f64().is_some_and(|v| v > 0.) {
                inner["minimum"].clone()
            } else if inner["maximum"].as_f64().is_some_and(|v| v < 0.) {
                inner["maximum"].clone()
            } else {
                0.into()
            }
        }
        "boolean" => false.into(),
        _ => "".into(),
    }
}

// An incomplete edit must invalidate the document immediately. Avoid
// normalizing "1." into 1 while the user is still typing its fraction.
pub fn number(raw: String, integer: bool) -> Value {
    if integer {
        if let Ok(n) = raw.parse::<i64>() {
            return n.into();
        }
        if let Ok(n) = raw.parse::<u64>() {
            return n.into();
        }
    } else if !raw.ends_with('.')
        && let Ok(n) = raw.parse::<f64>()
        && n.is_finite()
    {
        return n.into();
    }
    raw.into()
}

pub fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Number(n) if n.is_f64() => n.as_f64().unwrap().to_string(),
        _ => value.to_string(),
    }
}

pub fn nudge(value: &Value, schema: &Value, step: f64, integer: bool) -> Option<Value> {
    if integer {
        let current = value
            .as_i64()
            .map(i128::from)
            .or_else(|| value.as_u64().map(i128::from))?;
        let mut next = current.checked_add(step as i128)?;
        for (limit, lower) in [("minimum", true), ("maximum", false)] {
            if let Some(bound) = schema[limit]
                .as_i64()
                .map(i128::from)
                .or_else(|| schema[limit].as_u64().map(i128::from))
            {
                next = if lower {
                    next.max(bound)
                } else {
                    next.min(bound)
                };
            }
        }
        let result = number(next.to_string(), true);
        return result.is_number().then_some(result);
    }
    let current = value.as_f64()?;
    // Keep the precision of off-grid typed values, while avoiding display of
    // binary floating-point residue on e.g. 0.1 + 0.05.
    let decimals = |n: f64| n.to_string().split_once('.').map_or(0, |(_, d)| d.len());
    let places = decimals(current).max(decimals(step));
    let mut next = format!("{:.places$}", current + step).parse::<f64>().ok()?;
    if let Some(min) = schema["minimum"].as_f64() {
        next = next.max(min);
    }
    if let Some(max) = schema["maximum"].as_f64() {
        next = next.min(max);
    }
    next.is_finite().then(|| Value::from(next))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_preserve_drafts_and_integer_precision() {
        for draft in ["", "-", ".", "2.", "1e", "1e+", "1e999", "NaN"] {
            assert_eq!(number(draft.into(), false), draft);
        }
        assert_eq!(number(".05".into(), false), 0.05);
        assert_eq!(number("1e2".into(), false), 100.);
        assert_eq!(number("1.2".into(), true), "1.2");
        assert_eq!(number(u64::MAX.to_string(), true), u64::MAX);
        let limits = json!({"minimum":0.0,"maximum":1.0});
        assert_eq!(nudge(&json!(0.1), &limits, 0.05, false), Some(json!(0.15)));
        assert_eq!(nudge(&json!(0.98), &limits, 0.05, false), Some(json!(1.)));
        assert_eq!(nudge(&json!("-"), &limits, 1., true), None);
    }

    #[test]
    fn nullable_groups_and_pointers() {
        let schema = json!({"anyOf":[{"type":"object","properties":{
            "a~/b":{"type":"number","minimum":1},
            "mode":{"type":"string","enum":["auto","off"]},
            "comment":{"type":["string","null"]},
            "sound":{"type":"boolean","default":true}
        }},{"type":"null"}]});
        assert!(unpack(&schema).1);
        let value = seed(&schema);
        assert_eq!(
            value,
            json!({"a~/b":1,"mode":"auto","comment":null,"sound":true})
        );
        assert_eq!(value.pointer(&child("", "a~/b")), Some(&json!(1)));
        assert!(matches_siblings(
            &json!({"sound":true,"mode":"auto"}),
            &value
        ));
        assert!(!matches_siblings(&json!({"sound":false}), &value));
        assert!(!matches_siblings(&Value::Null, &value));
    }
}
