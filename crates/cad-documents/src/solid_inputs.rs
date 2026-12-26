//! Project selected native length parameters into a runtime form. Bindings
//! are local to one validated source, never instructions carried by a form.
use cad_solid::{Action, Command, Document, Edit, Expr, Session, Unit};
use parameters::{
    Design, Diagnostic,
    descriptor::{ModelDescriptor, ModelIdentity},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub mod package;

struct Binding {
    id: String,
    affected: BTreeSet<String>,
    range: Option<std::ops::RangeInclusive<f64>>,
}

pub struct SolidInputs {
    source: Session,
    descriptor: ModelDescriptor,
    bindings: BTreeMap<String, Binding>,
}

/// A checked proposal still needs a successful kernel build. Only `design`
/// crosses the worker boundary. Derived readings never become overrides.
#[derive(Clone, Debug)]
pub struct Proposal {
    pub design: Design,
    pub overrides: Value,
    pub derived_mm: Vec<(String, f64)>,
}

fn pointer(field: &str) -> String {
    format!("/{}", field.replace('~', "~0").replace('/', "~1"))
}

impl SolidInputs {
    /// Ordered (public field, stable parameter ID) pairs. This first adapter
    /// is deliberately restricted to positive, literal millimetre lengths.
    pub fn new(
        design: &Design,
        identity: ModelIdentity,
        name: &str,
        description: &str,
        fields: &[(&str, &str)],
    ) -> Result<Self, Diagnostic> {
        let doc = Document::open(design)?;
        let plan = doc.compile()?;
        if fields.is_empty() || fields.len() > doc.parameters.len() {
            return Err(Diagnostic::error(
                "",
                "binding.count",
                "Select one or more distinct dimensions.",
            ));
        }
        let mut bindings = BTreeMap::new();
        let mut used = BTreeSet::new();
        let mut properties = json!({});
        let mut defaults = json!({});
        let mut order = Vec::new();
        for &(field, id) in fields {
            let invalid = |message| Diagnostic::error(&pointer(field), "binding.invalid", message);
            if field.trim().is_empty()
                || field.len() > 256
                || bindings.contains_key(field)
                || !used.insert(id)
            {
                return Err(invalid("Each input needs a unique field and parameter ID."));
            }
            let parameter = doc
                .parameters
                .iter()
                .find(|p| p.id == id)
                .ok_or_else(|| invalid("Select an existing parameter ID."))?;
            let Expr::Literal {
                value,
                unit: Unit::Mm,
            } = parameter.expr
            else {
                return Err(invalid(
                    "Select a literal millimetre dimension. Formulas are read-only.",
                ));
            };
            if value <= 0. {
                return Err(invalid("Select a positive length."));
            }
            let mut affected = BTreeSet::from([id.to_owned()]);
            plan.include_consumers(&mut affected);
            bindings.insert(
                field.to_owned(),
                Binding {
                    id: id.into(),
                    affected,
                    range: None,
                },
            );
            properties[field] = json!({
                "type":"number", "title":parameter.label, "x-unit":"mm",
                "exclusiveMinimum":0, "x-step":0.1
            });
            defaults[field] = value.into();
            order.push(field.to_owned());
        }
        Ok(Self {
            source: Session::new(doc)?,
            descriptor: ModelDescriptor {
                identity,
                name: name.into(),
                description: description.into(),
                schema: json!({
                    "$schema":"https://json-schema.org/draft/2020-12/schema",
                    "type":"object","properties":properties,"required":order,"additionalProperties":false
                }),
                defaults,
                field_order: order,
                presets: vec![],
            },
            bindings,
        })
    }

    pub fn descriptor(&self) -> &ModelDescriptor {
        &self.descriptor
    }

    /// Evaluate a complete canonical draft against the immutable original.
    /// `previous` is the last accepted form data, used only for diagnostics.
    pub fn evaluate(
        &self,
        values: &Value,
        previous: Option<&Value>,
    ) -> Result<Proposal, Diagnostic> {
        let Some(map) = values.as_object() else {
            return Err(Diagnostic::error(
                "",
                "binding.object",
                "Supply the model's dimensions.",
            ));
        };
        if map.keys().any(|key| !self.bindings.contains_key(key)) {
            return Err(Diagnostic::error(
                "",
                "binding.unknown",
                "Only published dimensions can be set.",
            ));
        }
        let mut overrides = json!({});
        let mut edits = Vec::new();
        for (field, binding) in &self.bindings {
            let value = values[field]
                .as_f64()
                .filter(|v| v.is_finite() && *v > 0.)
                .ok_or_else(|| {
                    Diagnostic::error(
                        &pointer(field),
                        "binding.length",
                        "Enter a positive length in mm.",
                    )
                })?;
            if let Some(range) = &binding.range
                && !range.contains(&value)
            {
                return Err(Diagnostic::error(
                    &pointer(field),
                    "binding.range",
                    format!(
                        "Enter a length from {} to {} mm.",
                        range.start(),
                        range.end()
                    ),
                ));
            }
            if Some(value) != self.descriptor.defaults[field].as_f64() {
                overrides[field] = value.into();
                edits.push(Edit::Set {
                    id: binding.id.clone(),
                    expr: Expr::Literal {
                        value,
                        unit: Unit::Mm,
                    },
                });
            }
        }
        let mut session = self.source.clone();
        let plan = if edits.is_empty() {
            session.document().compile()?
        } else {
            session
                .apply(Command {
                    expected_revision: 0,
                    action: Action::Batch { edits },
                })
                .map_err(|d| self.project(d, values, previous))?
                .plan
        };
        let doc = session.document();
        let derived_mm = doc
            .parameters
            .iter()
            .filter(|p| !matches!(p.expr, Expr::Literal { .. }))
            .filter_map(|p| match plan.values.get(&p.id) {
                Some((Unit::Mm, value)) => Some((p.label.clone(), *value)),
                _ => None,
            })
            .collect();
        Ok(Proposal {
            design: Design::new(doc),
            overrides,
            derived_mm,
        })
    }

    /// Native paths refer to the unchanged parameter and history arrays.
    /// Attribute a feature failure only to a unique changed dependency.
    /// Ambiguous or unknown paths belong in the form summary.
    pub fn project(
        &self,
        mut issue: Diagnostic,
        values: &Value,
        previous: Option<&Value>,
    ) -> Diagnostic {
        let doc = self.source.document();
        let mut path = issue.path.split('/');
        let target = match (
            path.next(),
            path.next(),
            path.next().and_then(|i| i.parse::<usize>().ok()),
        ) {
            (Some(""), Some("parameters"), Some(i)) => doc.parameters.get(i).map(|p| &p.id),
            (Some(""), Some("history"), Some(i)) => doc.history.get(i).map(|f| &f.id),
            _ => None,
        };
        let baseline = previous.unwrap_or(&self.descriptor.defaults);
        let mut matches = self.bindings.iter().filter(|(field, binding)| {
            target.is_some_and(|id| {
                id == &binding.id
                    || (binding.affected.contains(id)
                        && values[*field].as_f64() != baseline[*field].as_f64())
            })
        });
        issue.path = match (matches.next(), matches.next()) {
            (Some((field, _)), None) => pointer(field),
            _ => String::new(),
        };
        issue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mount() -> Design {
        serde_json::from_str(include_str!("../../../examples/sketch/mount.json")).unwrap()
    }

    fn bind(source: &Design, fields: &[(&str, &str)]) -> Result<SolidInputs, Diagnostic> {
        SolidInputs::new(
            source,
            ModelIdentity {
                source: "native".into(),
                id: "mount".into(),
                revision: "1".into(),
            },
            "Plate",
            "Test fixture",
            fields,
        )
    }

    #[test]
    fn reject_invalid_sources_and_bindings() {
        for fields in [
            &[][..],
            &[("a", "missing")],
            &[("a", "x")],
            &[("a", "bore")],
            &[("", "width")],
            &[("a", "width"), ("b", "width")],
            &[("a", "width"), ("a", "height")],
        ] {
            assert!(bind(&mount(), fields).is_err(), "{fields:?}");
        }
        let mut bad = mount();
        bad.parameters["parameters"][2]["id"] = json!("width");
        assert!(bind(&bad, &[("a", "width")]).is_err());
        let mut bad = mount();
        bad.model_version += 1;
        assert!(bind(&bad, &[("a", "width")]).is_err());
        for (unit, value) in [("deg", 1.), ("scalar", 1.), ("mm", 0.), ("mm", -1.)] {
            let mut source = mount();
            source.parameters["parameters"].as_array_mut().unwrap().push(json!({
                "id":"other","label":"Other","symbol":"other","expr":{"literal":{"unit":unit,"value":value}}
            }));
            assert_eq!(
                bind(&source, &[("a", "other")]).err().unwrap().code,
                "binding.invalid"
            );
        }
    }

    #[test]
    fn reject_incomplete_or_unpublished_inputs() {
        let inputs = bind(&mount(), &[("size", "width")]).unwrap();
        for value in [
            json!({}),
            json!({"size":"80"}),
            json!({"size":null}),
            json!({"size":0}),
            json!({"size":-2}),
        ] {
            assert_eq!(inputs.evaluate(&value, None).unwrap_err().path, "/size");
        }
        for key in ["x", "dia", "width"] {
            let draft = json!({"size":80,key:7});
            assert_eq!(
                inputs.evaluate(&draft, None).unwrap_err().code,
                "binding.unknown"
            );
        }
        assert_eq!(
            inputs.evaluate(&json!([]), None).unwrap_err().code,
            "binding.object"
        );
    }

    #[test]
    fn recompute_from_source_by_id_preserving_formulas_and_seeds() {
        let mut source = mount();
        source.parameters["parameters"]
            .as_array_mut()
            .unwrap()
            .reverse();
        source.parameters["parameters"][5]["symbol"] = json!("span");
        let inputs = bind(&source, &[("width", "width"), ("gauge", "depth")]).unwrap();
        let descriptor = inputs.descriptor();
        assert_eq!(descriptor.field_order, ["width", "gauge"]);
        assert_eq!(descriptor.defaults, json!({"width":80.,"gauge":6.}));
        let initial = inputs.evaluate(&descriptor.defaults, None).unwrap();
        assert_eq!(initial.overrides, json!({}));
        assert_eq!(initial.derived_mm, [("Bore center U".into(), 68.)]);
        let draft = json!({"width":100,"gauge":7.5});
        let next = inputs.evaluate(&draft, None).unwrap();
        assert_eq!(next.overrides, json!({"width":100.,"gauge":7.5}));
        assert_eq!(next.derived_mm, [("Bore center U".into(), 88.)]);
        let mut expected = initial.design.clone();
        expected.parameters["parameters"][5]["expr"]["literal"]["value"] = json!(100.);
        expected.parameters["parameters"][3]["expr"]["literal"]["value"] = json!(7.5);
        assert_eq!(next.design, expected);
        let plan = Document::open(&next.design).unwrap().compile().unwrap();
        assert_eq!(plan.solutions["bore"].sketch.points[1].u, 88.);
        assert_eq!(plan.values["width"].1 - plan.values["x"].1, 12.);
        let reset = inputs
            .evaluate(&json!({"width":80,"gauge":6}), Some(&draft))
            .unwrap();
        assert_eq!(reset.design, initial.design);
        assert_eq!(reset.overrides, json!({}));
    }

    #[test]
    fn map_native_diagnostics_only_to_unambiguous_dependencies() {
        let inputs = bind(&mount(), &[("w/~", "width"), ("hole", "dia")]).unwrap();
        let draft = json!({"w/~":12,"hole":8});
        let err = inputs.evaluate(&draft, None).unwrap_err();
        assert_eq!(err.code, "sketch.branch");
        assert_eq!(err.path, "/w~1~0");
        let invalid = json!({"w/~":100,"hole":24});
        let err = inputs.evaluate(&invalid, None).unwrap_err();
        assert_eq!(err.code, "profile.clearance");
        assert_eq!(err.path, "");
        let previous = json!({"w/~":100,"hole":8});
        assert_eq!(
            inputs.evaluate(&invalid, Some(&previous)).unwrap_err().path,
            "/hole"
        );
        for (path, field) in [
            ("/parameters/0/expr", "/w~1~0"),
            ("/parameters/3/expr", "/w~1~0"),
            ("/history/3/op", "/w~1~0"),
            ("/history/30", ""),
            ("/root", ""),
        ] {
            let issue = Diagnostic::error(path, "build.failure", "Rejected");
            let result = inputs.project(issue, &draft, None);
            assert_eq!(result.path, field);
            assert_eq!(result.code, "build.failure");
        }
    }

    #[cfg(feature = "kernel")]
    #[test]
    fn build_both_plate_widths() {
        let inputs = bind(&mount(), &[("width", "width")]).unwrap();
        let volumes = [80., 100.].map(|width| {
            let proposal = inputs.evaluate(&json!({"width":width}), None).unwrap();
            let job =
                crate::generate(&proposal.design, 1, cad_kit::Quality::Preview, || 0.).unwrap();
            assert_eq!(job.scene.bounds()[1][0], width as f32);
            job.manifest["parts"][0]["volume_mm3"].as_f64().unwrap()
        });
        assert!((volumes[1] - volumes[0] - 6000.).abs() < 1e-6);
    }
}
