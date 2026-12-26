//! Inspect reviewed µcad declarations at build time, outside the app workspace.
use mucad_lang_base::Source;
use mucad_lang_parse::ast::{Expression, LiteralKind, Statement, def::WorkbenchKind};
use parameters::descriptor::{ModelDescriptor, ModelIdentity, Preset};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    id: String,
    revision: String,
    name: String,
    fields: Vec<Field>,
    presets: Vec<Preset>,
}

#[derive(Deserialize)]
struct Field {
    parameter: String,
    label: String,
    #[serde(flatten)]
    control: Control,
}

// Keep the original length policy. Removing a unit in the source must
// never silently turn a published dimension into an integer count.
#[derive(Clone, Copy, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Control {
    Length {
        minimum: f64,
        maximum: f64,
        step: f64,
    },
    Scalar(Scalar),
}

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Scalar {
    Integer { minimum: u16, maximum: u16 },
    Boolean {},
}

enum DefaultValue {
    Length(f64),
    Integer(u16),
    Boolean(bool),
}

impl Field {
    fn property(&self, default: DefaultValue) -> Result<(Value, Value), String> {
        let label = &self.label;
        if label.trim().is_empty() || label.len() > 128 {
            return Err(format!("Invalid field label for {}", self.parameter));
        }
        match (self.control, default) {
            (
                Control::Length {
                    minimum,
                    maximum,
                    step,
                },
                DefaultValue::Length(n),
            ) if minimum >= 0.001
                && maximum <= 500.
                && step > 0.
                && step <= maximum - minimum
                && (minimum..=maximum).contains(&n) =>
            {
                Ok((
                    json!({"type":"number","title":label,"x-unit":"mm","x-step":step,
                    "minimum":minimum,"maximum":maximum}),
                    json!(n),
                ))
            }
            (Control::Scalar(Scalar::Integer { minimum, maximum }), DefaultValue::Integer(n))
                if minimum >= 1
                    && maximum <= 500
                    && minimum < maximum
                    && (minimum..=maximum).contains(&n) =>
            {
                Ok((
                    json!({"type":"integer","title":label,"minimum":minimum,"maximum":maximum,"x-step":1}),
                    json!(n),
                ))
            }
            (Control::Scalar(Scalar::Boolean {}), DefaultValue::Boolean(b)) => {
                Ok((json!({"type":"boolean","title":label}), json!(b)))
            }
            _ => Err(format!(
                "Invalid type, bounds or default for {}",
                self.parameter
            )),
        }
    }

    fn accepts(&self, value: &Value) -> bool {
        match self.control {
            Control::Length {
                minimum, maximum, ..
            } => value
                .as_f64()
                .is_some_and(|n| (minimum..=maximum).contains(&n)),
            Control::Scalar(Scalar::Integer { minimum, maximum }) => value
                .as_u64()
                .is_some_and(|n| (u64::from(minimum)..=u64::from(maximum)).contains(&n)),
            Control::Scalar(Scalar::Boolean {}) => value.is_boolean(),
        }
    }
}

#[derive(Serialize)]
struct Entry {
    part: String,
    descriptor: ModelDescriptor,
    source: String,
}

fn identifier(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphabetic()
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && !matches!(s, "constructor" | "prototype")
}

fn describe(policy: Policy, source: &str) -> Result<Entry, String> {
    let (ast, _) = mucad_lang_parse::parse(&Source::from(source))
        .map_err(|issues| format!("Invalid µcad source: {issues:?}"))?;
    let mut part = None;
    let body = &ast.tree().statements;
    for (statement, _) in &body.statements {
        match statement {
            Statement::Use(_) => (),
            Statement::Workbench(w)
                if part.is_none() && w.vis.is_some() && w.kind == WorkbenchKind::Part =>
            {
                part = Some(w)
            }
            _ => return Err("Expected imports and one public part".into()),
        }
    }
    let part = part.ok_or("Missing public part")?;
    if body.tail.is_some() || !identifier(&part.id.name) || part.parameters.parameters.len() > 16 {
        return Err("Unsupported part signature or top-level expression".into());
    }
    let mut literals = BTreeMap::new();
    for parameter in &part.parameters.parameters {
        let key = parameter.id.name.as_str();
        if !identifier(key) || parameter.ty.is_some() || literals.contains_key(key) {
            return Err(format!("Unsupported or duplicate parameter: {key}"));
        }
        let Some(Expression::Literal(literal)) = &parameter.default else {
            return Err(format!("Expected a literal default for {key}"));
        };
        let value = match &literal.literal {
            LiteralKind::Quantity(q) if q.unit.name == "mm" => DefaultValue::Length(
                q.value
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.)
                    .ok_or_else(|| format!("Expected positive millimetres for {key}"))?,
            ),
            LiteralKind::Integer(i) => DefaultValue::Integer(
                i.value
                    .parse::<u16>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| format!("Expected a positive count for {key}"))?,
            ),
            LiteralKind::Bool(b) => DefaultValue::Boolean(b.value),
            _ => return Err(format!("Unsupported literal for {key}")),
        };
        literals.insert(key, value);
    }
    let mut properties = json!({});
    let mut defaults = json!({});
    let mut order = Vec::new();
    for f in &policy.fields {
        let key = &f.parameter;
        let default = literals
            .remove(key.as_str())
            .ok_or_else(|| format!("Unknown or repeated binding: {key}"))?;
        let (property, value) = f.property(default)?;
        order.push(key.clone());
        defaults[key] = value;
        properties[key] = property;
    }
    if order.is_empty()
        || policy.presets.len() > 16
        || policy.name.trim().is_empty()
        || policy.name.len() > 128
        || policy.revision.trim().is_empty()
        || policy.revision.len() > 64
    {
        return Err("Check name, revision, fields and preset count".into());
    }
    let mut names = BTreeSet::new();
    for p in &policy.presets {
        if p.name.trim().is_empty()
            || p.name.len() > 128
            || !names.insert(p.name.trim())
            || p.values.as_object().is_none_or(|o| o.len() != order.len())
            || policy
                .fields
                .iter()
                .any(|f| !f.accepts(&p.values[&f.parameter]))
        {
            return Err(format!("Invalid preset: {}", p.name));
        }
    }
    Ok(Entry {
        source: source.to_owned(),
        part: part.id.name.to_string(),
        descriptor: ModelDescriptor {
            identity: ModelIdentity {
                source: "mucad-wasm-0.7.1".into(),
                id: policy.id,
                revision: policy.revision,
            },
            name: policy.name,
            description: part
                .doc
                .lines
                .iter()
                .map(|line| line.trim_start_matches("///").trim())
                .collect::<Vec<_>>()
                .join(" "),
            schema: json!({"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object",
                "properties":properties,"required":order,"additionalProperties":false}),
            field_order: order,
            defaults,
            presets: policy.presets,
        },
    })
}

fn policies(bytes: &[u8]) -> Result<Vec<Policy>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Catalog {
        models: Vec<Policy>,
    }
    cad_input::preflight(bytes, 64 * 1024).map_err(|d| d.message)?;
    let rows = serde_json::from_slice::<Catalog>(bytes)
        .map_err(|e| e.to_string())?
        .models;
    let mut seen = BTreeSet::new();
    let mut names = BTreeSet::new();
    if !(1..=16).contains(&rows.len())
        || rows
            .iter()
            .any(|r| !identifier(&r.id) || !seen.insert(&r.id) || !names.insert(r.name.trim()))
    {
        return Err("Expected 1–16 distinct model IDs and names".into());
    }
    Ok(rows)
}

fn main() -> Result<(), String> {
    let root = Path::new("examples/microcad");
    let catalog = fs::read(root.join("catalog.json")).map_err(|e| e.to_string())?;
    let entries = policies(&catalog)?
        .into_iter()
        .map(|policy| {
            let file = root.join(format!("{}.mu", policy.id));
            let source =
                fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            if source.len() > 16384 {
                return Err(format!("Oversized source: {}", file.display()));
            }
            describe(policy, &source).map_err(|e| format!("{}: {e}", file.display()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    println!(
        "export default {};",
        serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATALOG: &str = include_str!("../../../examples/microcad/catalog.json");
    const SPACER: &str = include_str!("../../../examples/microcad/spacer.mu");
    const STANDOFF: &str = include_str!("../../../examples/microcad/standoff.mu");

    fn policy(id: &str) -> Policy {
        policies(CATALOG.as_bytes())
            .unwrap()
            .into_iter()
            .find(|row| row.id == id)
            .unwrap()
    }

    fn spacer() -> Policy {
        policy("spacer")
    }

    #[test]
    fn typed_declarations_must_match_binding_and_preset_types() {
        let entry = describe(policy("standoff"), STANDOFF).unwrap();
        let model = entry.descriptor;
        let props = &model.schema["properties"];
        assert_eq!(model.defaults["sides"], 6);
        assert_eq!(model.defaults["drilled"], true);
        assert_eq!(props["sides"]["type"], "integer");
        assert!(props["sides"].get("x-unit").is_none());
        assert_eq!(
            props["drilled"],
            json!({"title":"Through bore","type":"boolean"})
        );
        for (old, new) in [
            ("sides = 6", "sides = 6mm"),
            ("sides = 6", "sides = 6.5"),
            ("sides = 6", "sides = 13"),
            ("drilled = true", "drilled = 1"),
        ] {
            assert!(
                describe(policy("standoff"), &STANDOFF.replace(old, new)).is_err(),
                "{new}"
            );
        }
        for (key, bad) in [
            ("sides", json!(5.5)),
            ("sides", json!(2)),
            ("sides", json!(true)),
            ("drilled", json!("false")),
            ("drilled", json!(0)),
        ] {
            let mut p = policy("standoff");
            p.presets[0].values[key] = bad;
            assert!(describe(p, STANDOFF).is_err());
        }
    }

    #[test]
    fn reject_unknown_or_mixed_controls() {
        for extra in [
            json!({"type":"boolean","minimum":0}),
            json!({"type":"string"}),
            json!({"type":"integer","minimum":1.5,"maximum":10}),
            json!({"type":"integer","minimum":3,"maximum":10,"step":1}),
            json!({"minimum":3,"maximum":10,"step":1,"unit":"cm"}),
        ] {
            let mut field = json!({"parameter":"test","label":"Test"});
            field
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            assert!(serde_json::from_value::<Field>(field).is_err(), "{extra}");
        }
    }

    #[test]
    fn declaration_supplies_defaults_and_docs_but_policy_controls_visibility_and_order() {
        let source = SPACER.replace("length = 12mm", "length = 14.25mm, hidden = 1mm");
        let entry = describe(spacer(), &source).unwrap();
        let model = entry.descriptor;
        assert_eq!(entry.part, "Spacer");
        assert!(model.description.starts_with("Tubular spacer"));
        assert_eq!(model.field_order, ["length", "outer", "bore"]);
        assert_eq!(
            model.defaults,
            json!({"length":14.25,"outer":20.0,"bore":8.0})
        );
        assert!(model.schema["properties"].get("hidden").is_none());
        assert_eq!(model.schema["required"], json!(model.field_order));
        assert_eq!(model.schema["additionalProperties"], false);
    }

    #[test]
    fn reject_unsupported_signatures_and_ambiguous_entry_points() {
        for replacement in [
            "length: Length",
            "length = 12",
            "length = 1cm",
            "length = 0mm",
            "length = 12mm + 1mm",
            "length = 100mm",
            "length = 12mm, length = 2mm",
            "other = 12mm",
        ] {
            assert!(
                describe(spacer(), &SPACER.replace("length = 12mm", replacement)).is_err(),
                "{replacement}"
            );
        }
        for source in [
            SPACER.replace("pub part", "part"),
            SPACER.replace("pub part", "pub sketch"),
            format!("{SPACER}\nSpacer();"),
            format!("{SPACER}\npub part Another(x = 1mm) {{}}"),
        ] {
            assert!(describe(spacer(), &source).is_err(), "{source}");
        }
    }

    #[test]
    fn reject_ambiguous_metadata_and_unreviewed_paths() {
        for (old, new) in [
            ("\"spacer\"", "\"../other\""),
            ("\"spacer\"", "\"mount\""),
            ("Tubular spacer", "Mounting plate"),
            (
                "\"revision\": \"1\"",
                "\"revision\":\"2\",\"revision\":\"1\"",
            ),
            ("\"length\":16", "\"length\":16,\"length\":17"),
            ("\"step\":1", "\"other\":1"),
        ] {
            assert!(
                policies(CATALOG.replace(old, new).as_bytes()).is_err(),
                "{new}"
            );
        }
        assert!(policies(br#"{"models":[]}"#).is_err());
    }

    #[test]
    fn reject_bad_bindings_and_incomplete_or_out_of_range_presets() {
        for values in [
            json!({"length":16,"outer":24}),
            json!({"length":16,"outer":24,"bore":0}),
            json!({"length":16,"outer":24,"bore":"10"}),
            json!({"length":16,"outer":24,"bore":10,"extra":1}),
        ] {
            let mut policy = spacer();
            policy.presets[0].values = values;
            assert!(describe(policy, SPACER).is_err());
        }
        let mut policy = spacer();
        policy.fields[0].parameter = "outer".into();
        assert!(describe(policy, SPACER).is_err());
        let mut policy = spacer();
        let Control::Length { step, .. } = &mut policy.fields[0].control else {
            panic!()
        };
        *step = 0.;
        assert!(describe(policy, SPACER).is_err());
        let mut policy = spacer();
        policy.presets.push(policy.presets[0].clone());
        assert!(describe(policy, SPACER).is_err());
    }
}
