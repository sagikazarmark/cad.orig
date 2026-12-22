//! Raw ingress. A Value would already have lost duplicate object members.
use parameters::Diagnostic;
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use std::{collections::BTreeSet, fmt};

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
            if k.len() > 256 || keys.len() >= 4096 {
                *self.problem = Some(Diagnostic::error(
                    &self.path,
                    "budget.object",
                    "Use at most 4096 members and field names up to 256 bytes.",
                ));
                return Err(M::Error::custom("large object"));
            }
            let path = format!("{}/{}", self.path, k.replace('~', "~0").replace('/', "~1"));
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
            if i > 4096 {
                *self.problem = Some(Diagnostic::error(
                    &self.path,
                    "budget.array",
                    "More than 4096 elements; shorten the array.",
                ));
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
pub(crate) fn scan(bytes: &[u8], limit: usize, transcript: bool) -> Result<(), Diagnostic> {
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
