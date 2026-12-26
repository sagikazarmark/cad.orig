//! Inspect reviewed µcad declarations at build time, outside the app workspace.
use mucad_lang_base::Source;
use mucad_lang_parse::ast::{Expression, LiteralKind, Statement, def::WorkbenchKind};
use parameters::descriptor::{ModelDescriptor, ModelIdentity, Preset};
use serde::{Deserialize, Serialize};
use serde_json::json;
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
#[serde(deny_unknown_fields)]
struct Field {
    parameter: String,
    label: String,
    minimum: f64,
    maximum: f64,
    step: f64,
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
        let LiteralKind::Quantity(q) = &literal.literal else {
            return Err(format!("Expected a length for {key}"));
        };
        let value = q
            .value
            .parse::<f64>()
            .map_err(|_| format!("Invalid default for {key}"))?;
        if !value.is_finite() || value <= 0.0 || q.unit.name != "mm" {
            return Err(format!("Expected positive millimetres for {key}"));
        }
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
        if f.label.trim().is_empty()
            || f.label.len() > 128
            || !(0.001..=500.).contains(&f.minimum)
            || f.minimum >= f.maximum
            || f.maximum > 500.
            || f.step <= 0.
            || f.step > f.maximum - f.minimum
            || !(f.minimum..=f.maximum).contains(&default)
        {
            return Err(format!("Invalid field bounds, label or default for {key}"));
        }
        order.push(key.clone());
        defaults[key] = json!(default);
        properties[key] = json!({"type":"number","title":f.label,"x-unit":"mm","x-step":f.step,
            "minimum":f.minimum,"maximum":f.maximum});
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
            || policy.fields.iter().any(|f| {
                p.values[&f.parameter]
                    .as_f64()
                    .is_none_or(|n| !(f.minimum..=f.maximum).contains(&n))
            })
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

    fn spacer() -> Policy {
        policies(CATALOG.as_bytes())
            .unwrap()
            .into_iter()
            .find(|row| row.id == "spacer")
            .unwrap()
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
        policy.fields[0].step = 0.;
        assert!(describe(policy, SPACER).is_err());
        let mut policy = spacer();
        policy.presets.push(policy.presets[0].clone());
        assert!(describe(policy, SPACER).is_err());
    }
}
