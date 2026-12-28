//! Evaluate inline dimensions before a solid document exists.
use crate::{Document, Expr, Link, Parameter, Role, Sketch, Unit, compile::name};
use parameters::Diagnostic;
use std::collections::{BTreeMap, BTreeSet};

pub fn explain(d: Diagnostic) -> String {
    format!("{} {} · {}", d.code, d.path, d.message)
}

fn blank(parameters: Vec<Parameter>) -> Document {
    Document {
        parameters,
        history: vec![],
        root: Link {
            id: String::new(),
            role: Role::Solid,
        },
    }
}

/// Local to the new-part editor. A row keeps its ID even across empty slots.
/// The first real document is still checked in full by Session::new.
#[derive(Clone, Default)]
pub struct FirstDimensions {
    rows: [(String, String); 8],
    parameters: Vec<Parameter>,
    values: BTreeMap<String, (Unit, f64)>,
}

#[derive(Debug)]
pub enum DimensionError {
    Symbol(usize, String),
    Expression(usize, String),
    Table(String),
}

impl FirstDimensions {
    pub fn rows(&self) -> &[(String, String)] {
        &self.rows
    }

    pub fn parameters(&self) -> &[Parameter] {
        &self.parameters
    }

    pub fn values(&self) -> &BTreeMap<String, (Unit, f64)> {
        &self.values
    }

    pub fn stage(
        &self,
        rows: &[(String, String)],
        sketch: Option<&Sketch>,
    ) -> Result<Self, DimensionError> {
        use DimensionError::*;
        let rows: &[_; 8] = rows
            .try_into()
            .map_err(|_| Table("Use eight dimension rows".into()))?;
        let mut doc = blank(vec![]);
        let mut values = BTreeMap::new();
        let mut work = 0;
        // An unchanged formula must not acquire a different driver when
        // two rows swap symbols. References always point to earlier rows.
        let mut bound: BTreeSet<_> = sketch
            .into_iter()
            .flat_map(Sketch::dimensions)
            .map(str::to_owned)
            .collect();
        let mut prior_work = 0;
        for parameter in self.parameters.iter().rev() {
            if bound.contains(&parameter.id) {
                parameter
                    .expr
                    .inspect(&mut bound, 1, &mut prior_work)
                    .map_err(|why| Table(why.into()))?;
            }
        }
        for (i, (symbol, text)) in rows.iter().enumerate() {
            let id = format!("p{}", i + 1);
            let old = &self.rows[i].0;
            if old != symbol && bound.contains(&id) {
                return Err(Symbol(
                    i,
                    format!(
                        "Remove the sketch dimension using {old} before changing its symbol or row."
                    ),
                ));
            }
            if symbol.is_empty() && text.is_empty() {
                continue;
            }
            if !name(symbol)
                || symbol.as_bytes()[0].is_ascii_digit()
                || doc.parameters.iter().any(|p| p.symbol == *symbol)
            {
                return Err(Symbol(
                    i,
                    "Choose a unique ASCII symbol starting with a letter or _.".into(),
                ));
            }
            let expr = doc
                .parse_expression(text)
                .map_err(|d| Expression(i, explain(d)))?;
            expr.inspect(&mut BTreeSet::new(), 1, &mut work)
                .map_err(|e| Expression(i, e.into()))?;
            let reading = expr
                .eval(&values, "/expr", &id)
                .map_err(|d| Expression(i, explain(d)))?;
            values.insert(id.clone(), reading);
            doc.parameters.push(Parameter {
                id,
                symbol: symbol.clone(),
                label: symbol.clone(),
                expr,
            });
        }
        if let Some(sketch) = sketch {
            sketch.solve(&self.values).map_err(|d| Table(explain(d)))?;
            sketch.solve(&values).map_err(|d| Table(explain(d)))?;
            sketch
                .check_directions("Staged sketch", sketch, &self.values, &values)
                .map_err(|d| Table(explain(d)))?;
        }
        Ok(Self {
            rows: rows.clone(),
            parameters: doc.parameters,
            values,
        })
    }

    /// Inline fields can refer to the table and earlier fields. Match the
    /// first-solid form's symbol allocation when a table uses e.g. "depth".
    pub fn readings(&self, fields: &[(String, String)]) -> Vec<Result<(Unit, f64), String>> {
        let mut doc = blank(self.parameters.clone());
        let mut values = self.values.clone();
        fields
            .iter()
            .map(|(key, text)| {
                let expr = doc.parse_expression(text).map_err(explain)?;
                let value = expr.eval(&values, "/expr", key).map_err(explain)?;
                if !matches!(expr, Expr::Ref { .. }) {
                    let symbol = dimension_symbol(&doc, key);
                    let id = format!("_field{}", doc.parameters.len());
                    doc.parameters.push(Parameter {
                        id: id.clone(),
                        symbol: symbol.clone(),
                        label: symbol,
                        expr,
                    });
                    values.insert(id, value);
                }
                Ok(value)
            })
            .collect()
    }
}

pub fn dimension_symbol(doc: &Document, key: &str) -> String {
    (1..)
        .map(|i| {
            if i == 1 {
                key.to_owned()
            } else {
                format!("{key}{i}")
            }
        })
        .find(|name| !doc.parameters.iter().any(|p| p.symbol == *name))
        .unwrap()
}

pub fn initial_values(fields: &[(String, String)]) -> Vec<Result<(Unit, f64), String>> {
    FirstDimensions::default().readings(fields)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Command, Edit, Session};

    #[test]
    fn staged_alias_preserves_direction_even_when_seeds_are_aligned() {
        let sketch: Sketch = serde_json::from_value(serde_json::json!({
            "plane":"xy","lines":[],"circles":[],"profiles":[],
            "points":[{"id":"a","u":0,"v":0},{"id":"b","u":0,"v":10}],
            "constraints":[{"id":"span","rule":{"distance":{"start":"a","end":"b","axis":"u","value":"p2"}}}]
        })).unwrap();
        let mut rows = FirstDimensions::default().rows().to_vec();
        rows[0] = ("width".into(), "5mm".into());
        rows[1] = ("alias".into(), "width".into());
        let previous = FirstDimensions::default().stage(&rows, None).unwrap();
        for expr in ["0mm", "-5mm"] {
            rows[0].1 = expr.into();
            assert!(
                matches!(previous.stage(&rows,Some(&sketch)),Err(DimensionError::Table(e)) if e.contains("sketch.branch"))
            );
        }
    }

    #[test]
    fn swapping_indirect_drivers_cannot_redirect_unchanged_constraints() {
        let sketch: Sketch = serde_json::from_value(serde_json::json!({
            "plane":"xy","lines":[],"circles":[],"profiles":[],
            "points":[{"id":"a","u":0,"v":0},{"id":"b","u":80,"v":0}],
            "constraints":[{"id":"span","rule":{"distance":{"start":"a","end":"b","axis":"u","value":"p4"}}}]
        })).unwrap();
        let blank = FirstDimensions::default();
        let mut rows = blank.rows().to_vec();
        rows[0] = ("width".into(), "80mm".into());
        rows[1] = ("height".into(), "50mm".into());
        rows[2] = ("alias".into(), "width".into());
        rows[3] = ("drive".into(), "alias + 0mm".into());
        let first = blank.stage(&rows, None).unwrap();
        rows[0].0 = "height".into();
        rows[1].0 = "width".into();
        assert!(matches!(
            first.stage(&rows, Some(&sketch)),
            Err(DimensionError::Symbol(0, _))
        ));
        let mut rows = first.rows().to_vec();
        rows[2].1 = "height".into();
        let changed = first.stage(&rows, Some(&sketch)).unwrap();
        assert_eq!(changed.values()["p4"], (Unit::Mm, 50.));
    }

    #[test]
    fn staging_never_remaps_a_used_row_or_invalidates_the_sketch() {
        let sketch: Sketch = serde_json::from_value(serde_json::json!({
            "plane":"xy","lines":[],"circles":[],"profiles":[],
            "points":[{"id":"a","u":0,"v":0},{"id":"b","u":80,"v":0}],
            "constraints":[{"id":"ref","rule":{"fixed":{"point":"a"}}},
                {"id":"span","rule":{"distance":{"start":"a","end":"b","axis":"u","value":"p1"}}}]
        }))
        .unwrap();
        let mut rows = FirstDimensions::default().rows().to_vec();
        rows[0] = ("width".into(), "80mm".into());
        let previous = FirstDimensions::default().stage(&rows, None).unwrap();
        for (symbol, expr) in [
            ("", ""),
            ("height", "80mm"),
            ("width", "1deg"),
            ("width", "-80mm"),
        ] {
            rows[0] = (symbol.into(), expr.into());
            assert!(previous.stage(&rows, Some(&sketch)).is_err());
        }
        rows[0] = ("width".into(), "100mm".into());
        let current = previous.stage(&rows, Some(&sketch)).unwrap();
        assert_eq!(
            sketch.solve(current.values()).unwrap().sketch.points[1].u,
            100.
        );
        assert_eq!(previous.values()["p1"], (Unit::Mm, 80.));
        assert_eq!(sketch.points[1].u, 80.);
    }

    #[test]
    fn staged_rows_keep_ids_types_aliases_and_first_field_scope() {
        let blank = FirstDimensions::default();
        let mut rows = blank.rows().to_vec();
        rows[0] = ("width".into(), "80mm".into());
        rows[2] = ("depth".into(), "width - 12mm".into());
        rows[3] = ("alias".into(), "depth".into());
        let staged = blank.stage(&rows, None).unwrap();
        assert_eq!(staged.parameters()[1].id, "p3");
        assert_eq!(staged.values()["p4"], (Unit::Mm, 68.));
        let fields = [
            ("depth".into(), "alias / 2".into()),
            ("height".into(), "depth2 + depth".into()),
        ];
        assert_eq!(
            staged.readings(&fields),
            [Ok((Unit::Mm, 34.)), Ok((Unit::Mm, 102.))]
        );
        for (symbol, text) in [
            ("width", "1mm"),
            ("1bad", "1"),
            ("", "5"),
            ("a", "later"),
            ("a", "1mm / 0"),
            ("a", "1mm + 1deg"),
        ] {
            rows[1] = (symbol.into(), text.into());
            assert!(staged.stage(&rows, None).is_err());
        }
        assert_eq!(staged.values()["p4"], (Unit::Mm, 68.));
        assert!(blank.parameters().is_empty());
    }

    #[test]
    fn inline_dimensions_preserve_types_and_session_budget() {
        let fields = [
            ("width", "20mm"),
            ("depth", "width / 2"),
            ("height", "5"),
            ("incomplete", "width /"),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()));
        let values = initial_values(&fields);
        assert_eq!(
            values[..3],
            [
                Ok((Unit::Mm, 20.)),
                Ok((Unit::Mm, 10.)),
                Ok((Unit::Scalar, 5.))
            ]
        );
        assert!(values[3].as_ref().unwrap_err().contains("byte"));
        let mut s = Session::new(Document::default()).unwrap();
        for i in 0..128 {
            s.apply(Command {
                expected_revision: i,
                action: Action::Batch {
                    edits: vec![Edit::Formula {
                        id: "size".into(),
                        text: format!("{}mm", i + 1),
                    }],
                },
            })
            .unwrap();
        }
        assert_eq!(s.history_lengths(), (64, 0));
        assert!(!s.reserved("new"));
        assert_eq!(s.document().parameters.len(), 1);
    }
}
