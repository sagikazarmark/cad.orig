//! Short-lived transaction across the solid command and project boundaries.
use super::*;
use crate::project::{self, Project};

#[derive(Clone, Debug, PartialEq)]
pub struct Authority {
    mount: usize,
    document: Option<(String, String, u32)>,
}

impl Authority {
    pub fn capture(mount: usize, project: Option<&Project>) -> Self {
        Self {
            mount,
            document: project.map(|p| (p.id.clone(), p.active.clone(), p.current().revision)),
        }
    }
}

pub enum Request<'a> {
    First(Document, String),
    Edit(&'a Session, Command),
}

pub struct Accepted {
    pub session: Session,
    pub design: Design,
    pub affected: BTreeSet<String>,
}

pub fn explain(d: Diagnostic) -> String {
    format!("{} {} · {}", d.code, d.path, d.message)
}

/// First-primitive input has no graph yet. Evaluate in order using the
/// same parser and evaluator, allowing references to earlier dimensions.
pub fn initial_values(fields: &[(String, String)]) -> Vec<Result<(Unit, f64), String>> {
    let mut doc = Document {
        parameters: vec![],
        history: vec![],
        root: Link {
            id: String::new(),
            role: Role::Solid,
        },
    };
    let mut values = BTreeMap::new();
    fields
        .iter()
        .map(|(key, text)| {
            let expr = doc.parse_expression(text).map_err(explain)?;
            let value = expr.eval(&values, "/expr", key).map_err(explain)?;
            if !matches!(expr, Expr::Ref { .. }) {
                doc.parameters.push(Parameter {
                    id: key.clone(),
                    symbol: key.clone(),
                    label: key.clone(),
                    expr,
                });
                values.insert(key.clone(), value);
            }
            Ok(value)
        })
        .collect()
}

/// Caller holds exclusive access through publication; never await a save here.
pub fn accept(
    expected: &Authority,
    mount: usize,
    project: &mut Option<Project>,
    request: Request,
) -> Result<Accepted, String> {
    let mut staged = project.clone();
    let (session, affected, new_id) = match request {
        Request::First(doc, id) => (
            Session::new(doc).map_err(explain)?,
            BTreeSet::new(),
            Some(id),
        ),
        Request::Edit(current, command) => {
            if let Some(p) = &staged
                && Document::open(&p.current().design).map_err(explain)? != *current.document()
            {
                return Err("Source changed; reopen the part".into());
            }
            let mut session = current.clone();
            let change = session.apply(command).map_err(explain)?;
            if session.document() == current.document() {
                return Err("No change to apply".into());
            }
            (session, change.affected, None)
        }
    };
    let design = project::checked(Design::new(session.document()))?;
    if let Some(p) = &mut staged {
        if let Some(id) = new_id {
            p.add(id, "New part", design.clone())?;
        } else {
            p.commit(design.clone())?;
        }
        if serde_json::to_vec(p).map_err(|e| e.to_string())?.len() > project::PROJECT_BYTES {
            return Err("Project exceeds 9 MiB".into());
        }
    }
    if *expected != Authority::capture(mount, project.as_ref()) {
        return Err("Document changed; reopen the part".into());
    }
    *project = staged;
    Ok(Accepted {
        session,
        design,
        affected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project() -> Option<Project> {
        Some(
            Project::new(
                "a".repeat(32),
                "Test",
                "b".repeat(32),
                "One",
                Design::new(&Document::default()),
            )
            .unwrap(),
        )
    }
    fn command(s: &Session, action: Action) -> Request<'_> {
        Request::Edit(
            s,
            Command {
                expected_revision: s.revision(),
                action,
            },
        )
    }
    fn change(s: &Session) -> Request<'_> {
        let mut parameter = s.document().parameters[0].clone();
        parameter.id = "new".into();
        parameter.symbol = "new".into();
        command(
            s,
            Action::Batch {
                edits: vec![Edit::Add { parameter }],
            },
        )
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

    #[test]
    fn first_is_a_valid_non_undoable_baseline_and_add_is_atomic() {
        let mut p = project();
        let mut s = None;
        for i in 1..8 {
            let a = Authority::capture(i, p.as_ref());
            s = Some(
                accept(
                    &a,
                    i,
                    &mut p,
                    Request::First(Document::default(), format!("{i:032}")),
                )
                .unwrap()
                .session,
            );
        }
        let s = s.unwrap();
        assert_eq!((s.revision(), s.history_lengths()), (0, (0, 0)));
        let before = serde_json::json!(p);
        let a = Authority::capture(8, p.as_ref());
        assert!(accept(&a, 8, &mut p, command(&s, Action::Undo)).is_err());
        assert!(
            accept(
                &a,
                8,
                &mut p,
                Request::First(Document::default(), "f".repeat(32))
            )
            .is_err()
        );
        assert_eq!(before, serde_json::json!(p));
    }
    #[test]
    fn project_rejects_semantic_success_without_consuming_history_or_ids() {
        let mut p = project();
        p.as_mut().unwrap().documents[0].revision = u32::MAX;
        let s = Session::new(Document::default()).unwrap();
        let a = Authority::capture(0, p.as_ref());
        let before = serde_json::json!(p);
        assert!(matches!(accept(&a,0,&mut p,change(&s)),Err(e) if e.contains("exhausted")));
        assert!(!s.reserved("new"));
        assert_eq!(before, serde_json::json!(p));
        p.as_mut().unwrap().documents[0].revision = 1;
        assert!(accept(&a, 0, &mut p, change(&s)).is_err());
        let a = Authority::capture(0, p.as_ref());
        assert!(accept(&a, 2, &mut p, change(&s)).is_err());
        let mut s = accept(&a, 0, &mut p, change(&s)).unwrap().session;
        for (action, lengths) in [(Action::Undo, (0, 1)), (Action::Redo, (1, 0))] {
            let a = Authority::capture(0, p.as_ref());
            let old = s.history_lengths();
            assert!(accept(&a, 1, &mut p, command(&s, action.clone())).is_err());
            assert_eq!(s.history_lengths(), old);
            s = accept(&a, 0, &mut p, command(&s, action)).unwrap().session;
            assert_eq!(s.history_lengths(), lengths);
            assert_eq!(
                p.as_ref().unwrap().current().revision as u64,
                s.revision() + 1
            );
        }
    }
}
