//! Inspect reviewed µcad declarations at build time, outside the app workspace.
use mucad_lang_base::Source;
use mucad_lang_parse::ast::{
    BinaryOperator, Expression, LiteralKind, Statement, UnaryOperator,
    def::{Workbench, WorkbenchKind},
};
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
    derived: Option<Outputs<Output>>,
    presets: Vec<Preset>,
}

// Preserve the original single-output representation in the definition
// fingerprint so existing square-tube configurations still open.
#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Outputs<T> {
    One(T),
    Many(Vec<T>),
}

// Serde also accepts positional arrays for structs. Require named keys so
// a list of strings cannot be mistaken for a single output.
#[derive(Deserialize)]
#[serde(try_from = "BTreeMap<String, String>")]
struct Output {
    local: String,
    label: String,
    unit: Unit,
}

#[derive(Clone, Copy, PartialEq)]
enum Unit {
    Millimetres,
    SquareMillimetres,
    CubicMillimetres,
}

impl TryFrom<BTreeMap<String, String>> for Output {
    type Error = &'static str;

    fn try_from(mut fields: BTreeMap<String, String>) -> Result<Self, Self::Error> {
        let unit = match fields.remove("unit").as_deref() {
            None | Some("mm") => Unit::Millimetres,
            Some("mm²") => Unit::SquareMillimetres,
            Some("mm³") => Unit::CubicMillimetres,
            _ => return Err("Expected mm, mm² or mm³"),
        };
        if fields.len() != 2 {
            return Err("Expected local and label for a derived value");
        }
        Ok(Self {
            unit,
            local: fields.remove("local").ok_or("Missing local")?,
            label: fields.remove("label").ok_or("Missing label")?,
        })
    }
}

// Project reviewed local dimensions into display data. Only µcad executes
// the part; the editor never receives an expression or a writable binding.
#[derive(Serialize)]
struct Derived {
    #[serde(skip_serializing_if = "Option::is_none")]
    local: Option<String>,
    label: String,
    #[serde(flatten)]
    formula: Formula,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Formula {
    Length {
        base: String,
        offset: String,
        factor: i32,
    },
    Area {
        area: [String; 2],
    },
    Volume {
        volume: [String; 2],
    },
}

fn derived(
    outputs: Outputs<Output>,
    part: &Workbench,
    fields: &[Field],
) -> Option<Outputs<Derived>> {
    let (outputs, single) = match outputs {
        Outputs::One(output) => (vec![output], true),
        Outputs::Many(list) => (list, false),
    };
    if !(1..=8).contains(&outputs.len()) {
        return None;
    }
    let mut units: BTreeMap<_, _> = fields
        .iter()
        .filter(|f| f.visible_if.is_none() && matches!(f.control, Control::Length { .. }))
        .map(|f| (f.parameter.clone(), Unit::Millimetres))
        .collect();
    let mut labels: BTreeSet<_> = fields.iter().map(|f| f.label.trim().to_owned()).collect();
    let statements = &part.body.statements.statements;
    let mut rules = Vec::new();
    for (index, Output { local, label, unit }) in outputs.into_iter().enumerate() {
        let (Statement::LocalAssignment(binding), _) = statements.get(index)? else {
            return None;
        };
        if !identifier(&local)
            || label.trim().is_empty()
            || label.len() > 128
            || !labels.insert(label.trim().to_owned())
            || part
                .parameters
                .parameters
                .iter()
                .any(|p| p.id.name == local)
            || binding.id.name != local
            || binding.ty.is_some()
            || statements[index + 1..].iter().any(
                |(s, _)| matches!(s, Statement::LocalAssignment(other) if other.id.name == local),
            )
        {
            return None;
        }
        // Resolve operands before publishing the local to later assignments.
        let formula = formula(&binding.expr, unit, &units)?;
        units.insert(local.clone(), unit);
        rules.push(Derived {
            local: (!single).then_some(local),
            label,
            formula,
        });
    }
    Some(if single {
        Outputs::One(rules.pop()?)
    } else {
        Outputs::Many(rules)
    })
}

fn one(expr: &Expression, unit: &str) -> Option<()> {
    let Expression::Literal(literal) = expr else {
        return None;
    };
    let LiteralKind::Quantity(q) = &literal.literal else {
        return None;
    };
    (q.unit.name == unit && q.value == "1").then_some(())
}

// µcad 0.7.1 has no Area * Length operator. Accept only the explicit
// conversion (area / 1mm²) * (length / 1mm) * 1mm³, with no rescaling.
fn unscaled<'a>(expr: &'a Expression, unit: &str) -> Option<&'a Expression> {
    let Expression::Bracketed(inner, _) = expr else {
        return None;
    };
    let Expression::BinaryOperation(ratio) = &**inner else {
        return None;
    };
    one(&ratio.rhs, unit)?;
    (ratio.op.value == BinaryOperator::Divide).then_some(&ratio.lhs)
}

fn formula(expr: &Expression, unit: Unit, units: &BTreeMap<String, Unit>) -> Option<Formula> {
    let operand = |expr: &Expression, expected| {
        let Expression::SymbolPath(path) = expr else {
            return None;
        };
        let [id] = path.parts.as_slice() else {
            return None;
        };
        if path.prefix.is_some() {
            return None;
        }
        (units.get(id.name.as_str()) == Some(&expected)).then(|| id.name.to_string())
    };
    let length = |expr: &Expression| operand(expr, Unit::Millimetres);
    let Expression::BinaryOperation(root) = expr else {
        return None;
    };
    if unit == Unit::CubicMillimetres {
        let Expression::BinaryOperation(product) = &*root.lhs else {
            return None;
        };
        if root.op.value != BinaryOperator::Multiply || product.op.value != BinaryOperator::Multiply
        {
            return None;
        }
        one(&root.rhs, "mm³")?;
        return Some(Formula::Volume {
            volume: [
                operand(unscaled(&product.lhs, "mm²")?, Unit::SquareMillimetres)?,
                length(unscaled(&product.rhs, "mm")?)?,
            ],
        });
    }
    if unit == Unit::SquareMillimetres {
        if root.op.value != BinaryOperator::Multiply {
            return None;
        }
        return Some(Formula::Area {
            area: [length(&root.lhs)?, length(&root.rhs)?],
        });
    }
    let sign = match root.op.value {
        BinaryOperator::Add => 1,
        BinaryOperator::Subtract => -1,
        _ => return None,
    };
    let Expression::BinaryOperation(product) = &*root.rhs else {
        return None;
    };
    let Expression::Literal(literal) = &*product.rhs else {
        return None;
    };
    let LiteralKind::Float(scale) = &literal.literal else {
        return None;
    };
    let n: f64 = scale.value.parse().ok()?;
    if product.op.value != BinaryOperator::Multiply || !(1.0..=16.0).contains(&n) || n.fract() != 0.
    {
        return None;
    }
    let base = length(&root.lhs)?;
    let offset = length(&product.lhs)?;
    (base != offset).then_some(Formula::Length {
        base,
        offset,
        factor: sign * n as i32,
    })
}

#[derive(Deserialize)]
struct Field {
    parameter: String,
    label: String,
    #[serde(default, deserialize_with = "condition")]
    visible_if: Option<(String, Value)>,
    #[serde(flatten)]
    control: Control,
}

fn condition<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Option<(String, Value)>, D::Error> {
    let mut rule = BTreeMap::deserialize(input)?;
    if rule.len() != 1 {
        return Err(serde::de::Error::custom(
            "Expected one visible_if condition",
        ));
    }
    Ok(rule.pop_first())
}

// Keep the original length policy. Removing a unit in the source must
// never silently turn a published dimension into an integer count.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Control {
    Length {
        minimum: f64,
        maximum: f64,
        step: f64,
    },
    Scalar(Scalar),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Scalar {
    Angle {
        minimum: f64,
        maximum: f64,
        step: f64,
    },
    Integer {
        minimum: u16,
        maximum: u16,
    },
    Boolean {},
    Choice {
        options: Vec<String>,
    },
}

enum DefaultValue {
    Length(f64),
    Angle(f64),
    Integer(u16),
    Boolean(bool),
    Choice(String),
}

impl Field {
    fn property(&self, default: DefaultValue) -> Result<(Value, Value), String> {
        let label = &self.label;
        if label.trim().is_empty() || label.len() > 128 {
            return Err(format!("Invalid field label for {}", self.parameter));
        }
        match (&self.control, default) {
            (
                &Control::Length {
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
            (
                &Control::Scalar(Scalar::Angle {
                    minimum,
                    maximum,
                    step,
                }),
                DefaultValue::Angle(n),
            ) if minimum >= -360.
                && maximum <= 360.
                && minimum + step > minimum
                && maximum - step < maximum
                && ((maximum - minimum) / step).is_finite()
                && step <= maximum - minimum
                && (minimum..=maximum).contains(&n) =>
            {
                Ok((
                    json!({"type":"number","title":label,"x-unit":"°","x-step":step,"x-slider":true,
                    "minimum":minimum,"maximum":maximum}),
                    json!(n),
                ))
            }
            (&Control::Scalar(Scalar::Integer { minimum, maximum }), DefaultValue::Integer(n))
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
            (Control::Scalar(Scalar::Choice { options }), DefaultValue::Choice(s))
                if (2..=16).contains(&options.len())
                    && options.iter().all(|option| identifier(option))
                    && options.iter().collect::<BTreeSet<_>>().len() == options.len()
                    && options.contains(&s) =>
            {
                Ok((
                    json!({"type":"string","title":label,"enum":options}),
                    json!(s),
                ))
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
            }
            | Control::Scalar(Scalar::Angle {
                minimum, maximum, ..
            }) => value
                .as_f64()
                .is_some_and(|n| (minimum..=maximum).contains(&n)),
            Control::Scalar(Scalar::Integer { minimum, maximum }) => value
                .as_u64()
                .is_some_and(|n| (u64::from(minimum)..=u64::from(maximum)).contains(&n)),
            Control::Scalar(Scalar::Boolean {}) => value.is_boolean(),
            Control::Scalar(Scalar::Choice { ref options }) => {
                options.iter().any(|option| value == option)
            }
        }
    }
}

#[derive(Serialize)]
struct Entry {
    part: String,
    descriptor: ModelDescriptor,
    source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    derived: Option<Outputs<Derived>>,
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
        // µcad parses a negative angle as unary minus on a quantity.
        // Do not evaluate general expressions or allow signed lengths/counts.
        let (expr, negative) = match &parameter.default {
            Some(Expression::UnaryOperation(op)) if op.op.value == UnaryOperator::Minus => {
                (Some(op.rhs.as_ref()), true)
            }
            other => (other.as_ref(), false),
        };
        let Some(Expression::Literal(literal)) = expr else {
            return Err(format!("Expected a literal default for {key}"));
        };
        let value = match &literal.literal {
            LiteralKind::Quantity(q) if q.unit.name == "°" => {
                let degrees = q
                    .value
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| format!("Expected degrees for {key}"))?;
                DefaultValue::Angle(if negative { -degrees } else { degrees })
            }
            _ if negative => return Err(format!("Only angles can be negative: {key}")),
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
            LiteralKind::String(s) if identifier(&s.content) => {
                DefaultValue::Choice(s.content.clone())
            }
            _ => return Err(format!("Unsupported literal for {key}")),
        };
        literals.insert(key, value);
    }
    let mut properties = json!({});
    let mut defaults = json!({});
    let mut order = Vec::new();
    for (index, f) in policy.fields.iter().enumerate() {
        let key = &f.parameter;
        let default = literals
            .remove(key.as_str())
            .ok_or_else(|| format!("Unknown or repeated binding: {key}"))?;
        let (mut property, value) = f.property(default)?;
        if let Some((name, expected)) = &f.visible_if {
            // An earlier, always-visible switch or choice stays reachable
            // regardless of the state of any dependent control.
            if !policy.fields[..index].iter().any(|other| {
                other.parameter == *name
                    && other.visible_if.is_none()
                    && matches!(
                        other.control,
                        Control::Scalar(Scalar::Boolean {} | Scalar::Choice { .. })
                    )
                    && other.accepts(expected)
            }) {
                return Err(format!("Invalid visible_if for {key}: {name}"));
            }
            property["x-visible-if"] = json!({(name):expected});
        }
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
    // The worker compiles defaults and presets at startup. Make sure that
    // every choice will be exercised, including options added in later edits.
    for field in &policy.fields {
        if let Control::Scalar(Scalar::Choice { options }) = &field.control {
            let key = &field.parameter;
            for option in options {
                if defaults[key] != *option
                    && !policy.presets.iter().any(|p| p.values[key] == *option)
                {
                    return Err(format!("Missing preset for {key} = {option}"));
                }
            }
        }
    }
    Ok(Entry {
        derived: policy
            .derived
            .map(|output| {
                derived(output, part, &policy.fields).ok_or("Unsupported derived dimension")
            })
            .transpose()?,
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
    const SOCKET: &str = include_str!("../../../examples/microcad/socket.mu");
    const GUIDE: &str = include_str!("../../../examples/microcad/guide.mu");
    const SLOT: &str = include_str!("../../../examples/microcad/slot.mu");
    const TUBE: &str = include_str!("../../../examples/microcad/tube.mu");
    const FRAME: &str = include_str!("../../../examples/microcad/frame.mu");
    const TRAY: &str = include_str!("../../../examples/microcad/tray.mu");
    const BIN: &str = include_str!("../../../examples/microcad/bin.mu");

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
    fn derived_length_follows_the_local_assignment_and_is_never_an_input() {
        let tube = describe(policy("tube"), TUBE).unwrap();
        assert_eq!(
            json!(tube.derived),
            json!({"label":"Inside width","base":"outer","offset":"wall","factor":-2})
        );
        assert_eq!(tube.descriptor.field_order, ["outer", "wall", "length"]);
        assert!(tube.descriptor.defaults.get("inner").is_none());
        assert!(tube.descriptor.schema["properties"].get("inner").is_none());
        let source = TUBE.replace("outer - wall * 2.0", "length + wall * 3.0");
        let result = json!(describe(policy("tube"), &source).unwrap().derived);
        assert_eq!(result["base"], "length");
        assert_eq!(result["factor"], 3);
        // Keep existing catalog entries and their definition hashes intact.
        assert!(
            json!(describe(spacer(), SPACER).unwrap())
                .get("derived")
                .is_none()
        );
    }

    #[test]
    fn chained_lengths_use_source_order_and_cannot_override_inputs() {
        let frame = describe(policy("frame"), FRAME).unwrap();
        assert_eq!(frame.descriptor.field_order, ["outer", "rim", "ledge"]);
        assert_eq!(
            json!(frame.derived),
            json!([
                {"local":"recess","label":"Recess width","base":"outer","offset":"rim","factor":-2},
                {"local":"opening","label":"Opening width","base":"recess","offset":"ledge","factor":-2}
            ])
        );
        for (old, new) in [
            ("outer - rim", "opening - rim"),
            ("recess - ledge", "opening - ledge"),
            ("recess - ledge", "unknown - ledge"),
            ("opening =", "recess ="),
            ("recess =", "extra = 6mm; recess ="),
            ("ledge = 4mm", "ledge = 4mm, opening = 2mm"),
        ] {
            assert!(
                describe(policy("frame"), &FRAME.replace(old, new)).is_err(),
                "{new}"
            );
        }
        let mut p = policy("frame");
        let Some(Outputs::Many(outputs)) = &mut p.derived else {
            panic!()
        };
        outputs.reverse();
        assert!(describe(p, FRAME).is_err());
        let mut p = policy("frame");
        let Some(Outputs::Many(outputs)) = &mut p.derived else {
            panic!()
        };
        outputs[1].label = " Recess width ".into();
        assert!(describe(p, FRAME).is_err());
    }

    #[test]
    fn areas_multiply_two_lengths_and_stay_out_of_inputs() {
        let entry = describe(policy("tray"), TRAY).unwrap();
        assert_eq!(entry.descriptor.field_order, ["width", "depth", "wall"]);
        assert_eq!(
            json!(entry.derived)[2],
            json!({"local":"floor_area","label":"Floor area","area":["inside_width","inside_depth"]})
        );
        for (expr, operands) in [
            ("width * depth", ["width", "depth"]),
            (
                "inside_width * inside_width",
                ["inside_width", "inside_width"],
            ),
        ] {
            let source = TRAY.replace("inside_width * inside_depth", expr);
            let entry = describe(policy("tray"), &source).unwrap();
            assert_eq!(json!(entry.derived)[2]["area"], json!(operands));
        }
    }

    #[test]
    fn reject_ambiguous_units_and_area_dependencies() {
        for unit in ["mm2", "cm²", "mm3", "cm³", "°", ""] {
            let invalid = json!({"local":"floor_area","label":"Floor area","unit":unit});
            assert!(serde_json::from_value::<Output>(invalid).is_err());
        }
        for expr in [
            "inside_width + inside_depth",
            "inside_width / inside_depth",
            "inside_width * 2.0",
            "inside_width * 2mm",
            "inside_width * unknown",
            "inside_width * floor_area",
            "inside_width * inside_depth * wall",
        ] {
            let source = TRAY.replace("inside_width * inside_depth", expr);
            assert!(describe(policy("tray"), &source).is_err(), "{expr}");
        }
        let mut p = policy("tray");
        let Some(Outputs::Many(outputs)) = &mut p.derived else {
            panic!()
        };
        outputs[2].unit = Unit::Millimetres;
        assert!(describe(p, TRAY).is_err());
        for (unit, expr) in [
            (Unit::Millimetres, "floor_area - wall * 2.0"),
            (Unit::SquareMillimetres, "floor_area * wall"),
        ] {
            let mut p = policy("tray");
            let Some(Outputs::Many(outputs)) = &mut p.derived else {
                panic!()
            };
            outputs.push(Output {
                local: "extra".into(),
                label: "Extra".into(),
                unit,
            });
            let source = TRAY.replace("std::assert", &format!("extra = {expr}; std::assert"));
            assert!(describe(p, &source).is_err_and(|e| e.contains("derived")));
        }
    }

    #[test]
    fn volume_uses_an_earlier_area_and_a_length() {
        let entry = describe(policy("bin"), BIN).unwrap();
        assert_eq!(entry.descriptor.field_order, ["side", "height", "wall"]);
        assert_eq!(
            json!(entry.derived)[3],
            json!({"local":"capacity","label":"Capacity","volume":["floor_area","inside_height"]})
        );
        let source = BIN.replace("inside_height / 1mm", "height / 1mm");
        let changed = describe(policy("bin"), &source).unwrap();
        assert_eq!(
            json!(changed.derived)[3]["volume"],
            json!(["floor_area", "height"])
        );
    }

    #[test]
    fn volume_rejects_rescaling_wrong_units_and_unresolved_operands() {
        for expr in [
            "floor_area * inside_height",
            "(floor_area / 2mm²) * (inside_height / 1mm) * 1mm³",
            "(floor_area / 1mm²) * (inside_height / 1cm) * 1mm³",
            "(floor_area / 1mm²) * (inside_height / 1mm) * 2mm³",
            "(floor_area / 1mm²) * (inside_height / 1mm) * 1mm²",
            "(floor_area * 1mm²) * (inside_height / 1mm) * 1mm³",
            "(floor_area / 1mm²) + (inside_height / 1mm) * 1mm³",
            "(inside / 1mm²) * (inside_height / 1mm) * 1mm³",
            "(floor_area / 1mm²) * (floor_area / 1mm) * 1mm³",
            "(floor_area / 1mm²) * (capacity / 1mm) * 1mm³",
            "(unknown / 1mm²) * (inside_height / 1mm) * 1mm³",
        ] {
            let source = BIN.replace("(floor_area / 1mm²) * (inside_height / 1mm) * 1mm³", expr);
            assert!(
                describe(policy("bin"), &source).is_err_and(|e| e.contains("derived")),
                "{expr}"
            );
        }
    }

    #[test]
    fn each_derived_length_requires_named_keys() {
        for bad in [
            json!(["inner", "Inside width"]),
            json!([["inner", "Inside width"]]),
            json!([{"local":"inner","label":"Inside width","other":true}]),
            json!({"local":"inner","title":"Inside width"}),
        ] {
            assert!(serde_json::from_value::<Outputs<Output>>(bad).is_err());
        }
    }

    #[test]
    fn bound_the_number_of_calculated_lengths() {
        for count in [0, 1, 8, 9] {
            let mut p = policy("frame");
            let mut assignments = String::new();
            let mut base = "outer".to_owned();
            let mut outputs = Vec::new();
            for i in 0..count {
                let local = format!("size{i}");
                assignments.push_str(&format!("{local} = {base} + rim * 1.0; "));
                base = local.clone();
                outputs.push(Output {
                    unit: Unit::Millimetres,
                    local,
                    label: format!("Size {i}"),
                });
            }
            p.derived = Some(Outputs::Many(outputs));
            let source = FRAME.replacen('{', &format!("{{ {assignments}"), 1);
            assert_eq!(describe(p, &source).is_ok(), (1..=8).contains(&count));
        }
    }

    #[test]
    fn reject_unsupported_or_ambiguous_derived_lengths() {
        for expression in [
            "outer - inner * 2.0",
            "outer - outer * 2.0",
            "unknown - wall * 2.0",
            "outer - other::wall * 2.0",
            "outer - wall / 2.0",
            "outer - wall * 2mm",
            "outer - wall * 0.0",
            "outer - wall * 1.5",
            "outer - wall * 17.0",
            "outer - wall * length",
            "outer - wall * 2.0; inner = 3mm",
            "outer - wall * 2.0 + 1mm",
        ] {
            let source = TUBE.replace("outer - wall * 2.0", expression);
            assert!(describe(policy("tube"), &source).is_err(), "{expression}");
        }
        let mut p = policy("tube");
        p.derived = Some(Outputs::One(Output {
            unit: Unit::Millimetres,
            local: "inner".into(),
            label: "Wall thickness".into(),
        }));
        assert!(describe(p, TUBE).is_err());
        let mut p = policy("tube");
        p.derived = Some(Outputs::One(Output {
            unit: Unit::Millimetres,
            local: "outer".into(),
            label: "Inside width".into(),
        }));
        assert!(describe(p, TUBE).is_err());
        let mut p = policy("tube");
        p.presets[0].values["inner"] = json!(14);
        assert!(describe(p, TUBE).is_err());
        for (id, source, expr) in [
            ("guide", GUIDE, "length - pitch * 2.0"),
            ("slot", SLOT, "angle - width * 2.0"),
        ] {
            let mut p = policy(id);
            p.derived = policy("tube").derived;
            let source = source.replacen('{', &format!("{{ inner = {expr};"), 1);
            assert!(describe(p, &source).is_err_and(|e| e.contains("derived")));
        }
    }

    #[test]
    fn signed_degrees_have_a_bounded_slider_and_keep_their_unit() {
        for (literal, degrees) in [("0°", 0.), ("-22.25°", -22.25), ("90°", 90.)] {
            let model = describe(policy("slot"), &SLOT.replace("30°", literal))
                .unwrap()
                .descriptor;
            assert_eq!(model.defaults["angle"].as_f64(), Some(degrees));
            let angle = &model.schema["properties"]["angle"];
            assert_eq!(angle["type"], "number");
            assert_eq!(angle["x-unit"], "°");
            assert_eq!(angle["x-step"], 0.5);
            assert_eq!(angle["x-slider"], true);
        }
        for literal in [
            "30",
            "30mm",
            "30rad",
            "-91°",
            "90.5°",
            "15° + 15°",
            "-(30°)",
        ] {
            assert!(
                describe(policy("slot"), &SLOT.replace("30°", literal)).is_err(),
                "{literal}"
            );
        }
        for literal in ["-32mm", "32°"] {
            assert!(
                describe(
                    policy("slot"),
                    &SLOT.replace("length = 32mm", &format!("length = {literal}"))
                )
                .is_err()
            );
        }
        for bad in [json!("-45°"), json!(-91), json!(false)] {
            let mut p = policy("slot");
            p.presets[1].values["angle"] = bad;
            assert!(describe(p, SLOT).is_err());
        }
    }

    #[test]
    fn reject_invalid_degree_slider_ranges() {
        for (minimum, maximum, step) in [
            (-361., 90., 1.),
            (-90., 361., 1.),
            (20., 20., 1.),
            (-90., 90., 0.),
            (-90., 90., 1e-30),
            (-90., 90., 181.),
        ] {
            let mut p = policy("slot");
            p.fields[0].control = Control::Scalar(Scalar::Angle {
                minimum,
                maximum,
                step,
            });
            assert!(describe(p, SLOT).is_err());
        }
    }

    #[test]
    fn visibility_keeps_hidden_parameters_required_and_typed() {
        let model = describe(policy("guide"), GUIDE).unwrap().descriptor;
        assert_eq!(
            model.schema["properties"]["pitch"]["x-visible-if"],
            json!({"paired":true})
        );
        assert_eq!(model.schema["required"], json!(model.field_order));
        assert_eq!(model.presets[0].values["paired"], false);
        for bad in [json!(null), json!("20"), json!(81)] {
            let mut p = policy("guide");
            p.presets[0].values["pitch"] = bad;
            assert!(describe(p, GUIDE).is_err());
        }
        let mut p = policy("socket");
        p.fields[1].visible_if = Some(("profile".into(), json!("Round")));
        assert!(describe(p, SOCKET).is_ok());
    }

    #[test]
    fn reject_ambiguous_or_unreachable_visibility_rules() {
        for bad in ["null", "true", "{}", r#"{"paired":true,"height":10}"#] {
            let text = CATALOG.replace(r#"{"paired":true}"#, bad);
            assert!(policies(text.as_bytes()).is_err(), "{bad}");
        }
        for (name, value) in [
            ("paired", json!("true")),
            ("pitch", json!(32)),
            ("length", json!(60)),
            ("private", json!(true)),
        ] {
            let mut p = policy("guide");
            p.fields[4].visible_if = Some((name.into(), value));
            assert!(describe(p, GUIDE).is_err());
        }
        let mut p = policy("guide");
        p.fields.swap(3, 4);
        assert!(describe(p, GUIDE).is_err());
        let mut p = policy("socket");
        p.fields[1].visible_if = Some(("profile".into(), json!("Other")));
        assert!(describe(p, SOCKET).is_err());
    }

    #[test]
    fn choices_preserve_order_and_require_a_reviewed_example_for_every_option() {
        let model = describe(policy("socket"), SOCKET).unwrap().descriptor;
        assert_eq!(model.defaults["profile"], "Hexagonal");
        assert_eq!(
            model.schema["properties"]["profile"],
            json!({"title":"Bore shape","type":"string","enum":["Round","Square","Hexagonal"]})
        );
        for replacement in ["\"Other\"", "true", "1", "\"Hexagonal\" + \"\""] {
            let source = SOCKET.replacen("\"Hexagonal\"", replacement, 1);
            assert!(
                describe(policy("socket"), &source).is_err(),
                "{replacement}"
            );
        }
        for bad in [json!("round"), json!(1), json!(false), json!(["Round"])] {
            let mut p = policy("socket");
            p.presets[0].values["profile"] = bad;
            assert!(describe(p, SOCKET).is_err());
        }
        let mut p = policy("socket");
        p.presets.pop();
        assert!(describe(p, SOCKET).is_err_and(|e| e.contains("Missing preset")));
    }

    #[test]
    fn choices_are_distinct_literal_tokens() {
        for bad in [
            "Round",
            "",
            "Two words",
            "a\"b",
            "{x}",
            "a\\b",
            "123",
            &"X".repeat(65),
        ] {
            let mut p = policy("socket");
            let Control::Scalar(Scalar::Choice { options }) = &mut p.fields[0].control else {
                panic!()
            };
            options[1] = bad.into();
            p.presets[1].values["profile"] = json!(bad);
            assert!(describe(p, SOCKET).is_err(), "{bad}");
        }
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
            json!({"type":"choice"}),
            json!({"type":"choice","options":["A","B"],"step":1}),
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
