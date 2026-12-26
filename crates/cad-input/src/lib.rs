//! Raw ingress. A Value would already have lost duplicate object members.
use parameters::Diagnostic;
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use std::{collections::BTreeSet, fmt};

/// Shared limit for a design, a single command or a whole transcript.
pub const DESIGN_BYTES: usize = 1 << 20;
const MAX_MEMBERS: usize = 4096;
const MAX_KEY_BYTES: usize = 256;
const NUMBER_KEY: &str = "$serde_json::private::Number";

fn reserved(path: &str) -> Diagnostic {
    Diagnostic::error(path, "doc.reserved", "Reserved JSON number key.")
}

fn overflow(path: &str) -> Diagnostic {
    Diagnostic::error(path, "value.range", "Expected a finite number.")
}

/// Check a value created in memory against the raw reader's limits before
/// accepting an edit. `parents` counts enclosing JSON arrays and objects.
/// Raw input still requires preflight, since a Value loses duplicate keys.
pub fn check_value(value: &serde_json::Value, parents: usize) -> Result<(), Diagnostic> {
    use serde_json::Value;
    match value {
        // serde_json's default reader rejects the 128th nested container.
        Value::Array(_) | Value::Object(_) if parents >= 127 => {
            return Err(Diagnostic::error(
                "",
                "budget.depth",
                "Reduce JSON nesting.",
            ));
        }
        Value::Array(items) => {
            if items.len() > MAX_MEMBERS {
                return Err(large_array(""));
            }
            for (i, item) in items.iter().enumerate() {
                check_value(item, parents + 1).map_err(|mut d| {
                    d.path = format!("/{i}{}", d.path);
                    d
                })?;
            }
        }
        Value::Object(fields) => {
            if fields.len() > MAX_MEMBERS {
                return Err(large_object(""));
            }
            for (key, item) in fields {
                if key.len() > MAX_KEY_BYTES {
                    return Err(large_object(""));
                }
                // Studio's arbitrary_precision decoder interprets this map
                // key as a number token. A literal object using it cannot
                // round-trip between the native and browser readers.
                if key == NUMBER_KEY {
                    return Err(reserved(""));
                }
                check_value(item, parents + 1).map_err(|mut d| {
                    d.path.insert_str(0, &child("", key));
                    d
                })?;
            }
        }
        Value::Number(n) if n.as_f64().is_none() => return Err(overflow("")),
        _ => {}
    }
    Ok(())
}

fn child(path: &str, key: &str) -> String {
    format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"))
}

fn large_object(path: &str) -> Diagnostic {
    Diagnostic::error(
        path,
        "budget.object",
        "Use at most 4096 members and field names up to 256 bytes.",
    )
}

fn large_array(path: &str) -> Diagnostic {
    Diagnostic::error(
        path,
        "budget.array",
        "More than 4096 elements; shorten the array.",
    )
}

// With arbitrary_precision, serde_json reports a decimal to deserialize_any
// as a synthetic one-entry map. Its StringDeserializer forwards option
// directly to visit_str. Real JSON (including an escaped string) instead
// calls visit_some or visit_none, both rejected by this visitor. Guard this
// distinction with tests under both JSON feature sets when updating Serde.
struct NumberToken;
impl<'de> DeserializeSeed<'de> for NumberToken {
    type Value = bool;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<bool, D::Error> {
        d.deserialize_option(self)
    }
}
impl Visitor<'_> for NumberToken {
    type Value = bool;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a JSON number token")
    }
    fn visit_str<E>(self, text: &str) -> Result<bool, E> {
        Ok(serde_json::from_str::<f64>(text).is_ok_and(f64::is_finite))
    }
}

struct Scan<'a> {
    path: String,
    problem: &'a mut Option<Diagnostic>,
}
impl<'de> DeserializeSeed<'de> for Scan<'_> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for Scan<'_> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("JSON")
    }
    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_map<M: MapAccess<'de>>(self, mut m: M) -> Result<(), M::Error> {
        let mut keys = BTreeSet::new();
        while let Some(k) = m.next_key::<String>()? {
            if k.len() > MAX_KEY_BYTES || keys.len() >= MAX_MEMBERS {
                *self.problem = Some(large_object(&self.path));
                return Err(M::Error::custom("large object"));
            }
            if k == NUMBER_KEY {
                *self.problem = Some(match m.next_value_seed(NumberToken) {
                    Ok(true) => continue,
                    Ok(false) => overflow(&self.path),
                    Err(_) => reserved(&self.path),
                });
                return Err(M::Error::custom("invalid number"));
            }
            let path = child(&self.path, &k);
            if !keys.insert(k) {
                *self.problem = Some(Diagnostic::error(
                    &path,
                    "doc.duplicate",
                    "Repeated JSON key; keep exactly one value.",
                ));
                return Err(M::Error::custom("duplicate key"));
            }
            m.next_value_seed(Scan {
                path,
                problem: self.problem,
            })?;
        }
        Ok(())
    }
    fn visit_seq<S: SeqAccess<'de>>(self, mut s: S) -> Result<(), S::Error> {
        let mut i = 0;
        while s
            .next_element_seed(Scan {
                path: format!("{}/{i}", self.path),
                problem: self.problem,
            })?
            .is_some()
        {
            i += 1;
            if i > MAX_MEMBERS {
                *self.problem = Some(large_array(&self.path));
                return Err(S::Error::custom("large array"));
            }
        }
        // A project document and its Design must both be named objects.
        if let Some(rest) = self.path.strip_prefix("/documents/")
            && rest
                .strip_suffix("/design")
                .unwrap_or(rest)
                .parse::<usize>()
                .is_ok()
        {
            *self.problem = Some(object_required(&self.path));
            return Err(S::Error::custom("positional project document"));
        }
        Ok(())
    }
}
fn object_required(path: &str) -> Diagnostic {
    Diagnostic::error(
        path,
        "doc.object",
        "Expected a JSON object with named fields, received an array.",
    )
}
/// Preserve existing syntax diagnostics from the caller's typed decoder.
pub fn preflight(bytes: &[u8], limit: usize) -> Result<(), Diagnostic> {
    scan(bytes, limit, false)
}

/// Only transcripts accept an array at the root. Typed command decoding
/// and the command count limit belong to the editor.
pub fn preflight_transcript(bytes: &[u8]) -> Result<(), Diagnostic> {
    scan(bytes, DESIGN_BYTES, true)
}

fn scan(bytes: &[u8], limit: usize, transcript: bool) -> Result<(), Diagnostic> {
    if bytes.len() > limit {
        return Err(Diagnostic::error(
            "",
            "budget.bytes",
            format!("{} bytes; reduce to {limit}", bytes.len()),
        ));
    }
    let mut problem = None;
    let result = Scan {
        path: String::new(),
        problem: &mut problem,
    }
    .deserialize(&mut serde_json::Deserializer::from_slice(bytes));
    if result.is_ok()
        && !transcript
        && bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'[')
    {
        return Err(object_required(""));
    }
    problem.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_number_keys_are_rejected_without_rejecting_decimal_tokens() {
        for value in [
            r#"{"$serde_json::private::Number":"12"}"#,
            r#"{"\u0024serde_json::private::Number":"\u0031"}"#,
            r#"{"$serde_json::private::Numbe\u0072":null}"#,
            r#"{"$serde_json::private::Number":10}"#,
            r#"{"valid":1.25,"$serde_json::private::Number":"2"}"#,
        ] {
            let raw = format!(r#"{{"a/b":[{value}]}}"#);
            assert_eq!(
                preflight(raw.as_bytes(), DESIGN_BYTES),
                Err(reserved("/a~1b/0"))
            );
        }
        let valid = br#"{"s":"$serde_json::private::Number","xs":[-0,1.25,1e-500,18446744073709551616,1e00000000000000000000001,1.7976931348623157e308]}"#;
        preflight(valid, DESIGN_BYTES).unwrap();
        let raw = br#"{"x":1.25,"\u0078":10}"#;
        assert_eq!(
            preflight(raw, DESIGN_BYTES).unwrap_err().code,
            "doc.duplicate"
        );
        // Native decoding rejects overflow itself. With arbitrary precision
        // the reader can represent this number, but the worker cannot.
        if let Ok(value) = serde_json::from_str::<serde_json::Value>("1e400") {
            assert_eq!(check_value(&value, 0), Err(overflow("")));
            assert_eq!(
                preflight(br#"{"x":1e400}"#, DESIGN_BYTES),
                Err(overflow("/x"))
            );
        }
    }

    #[test]
    fn member_limit_precedes_reserved_key_errors() {
        let mut raw = (0..4096)
            .map(|i| format!(r#""k{i}":0,"#))
            .collect::<String>();
        raw.push_str(r#""$serde_json::private::Number":"2""#);
        assert_eq!(
            preflight(format!("{{{raw}}}").as_bytes(), DESIGN_BYTES),
            Err(large_object(""))
        );
    }

    #[test]
    fn in_memory_limits_match_preflight_including_escaped_paths() {
        use serde_json::{Value, json};
        let fields = (0..4097).map(|i| (i.to_string(), Value::Null)).collect();
        for invalid in [
            Value::Object(fields),
            json!(vec![0; 4097]),
            json!({"é".repeat(129): false}),
        ] {
            let value = json!({"a/b~": [invalid]});
            let raw = serde_json::to_vec(&value).unwrap();
            let expected = preflight(&raw, DESIGN_BYTES).unwrap_err();
            assert_eq!(expected.path, "/a~1b~0/0");
            assert_eq!(check_value(&value, 0), Err(expected));
        }
    }

    #[test]
    fn transcript_only_relaxes_the_root_array_rule() {
        let input = br#"[{"x":1e-100,"y":18446744073709551615}]"#;
        assert_eq!(preflight(input, DESIGN_BYTES), Err(object_required("")));
        preflight_transcript(input).unwrap();
        let d = preflight_transcript(br#"[{"a/b":0,"a\u002fb":1}]"#).unwrap_err();
        assert_eq!(
            (d.path.as_str(), d.code.as_str()),
            ("/0/a~1b", "doc.duplicate")
        );
        let large = vec![b' '; DESIGN_BYTES + 1];
        assert_eq!(
            preflight_transcript(&large).unwrap_err().code,
            "budget.bytes"
        );
    }

    #[test]
    fn positional_project_data_is_rejected_before_decode() {
        for (input, path) in [
            (r#"{"documents":[[]]}"#, "/documents/0"),
            (r#"{"documents":[{},{"design":[]}]}"#, "/documents/1/design"),
        ] {
            assert_eq!(
                preflight(input.as_bytes(), input.len()),
                Err(object_required(path))
            );
        }
    }
}
