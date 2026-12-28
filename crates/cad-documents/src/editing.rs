//! Short-lived transaction across the solid command and project boundaries.
use crate::project::{self, Project};
use cad_solid::editing::explain;
use cad_solid::{Command, Document, Session};
use parameters::Design;
use std::collections::BTreeSet;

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

/// Caller holds exclusive access through publication; never await a save here.
pub fn accept(
    expected: &Authority,
    mount: usize,
    project: &mut Option<Project>,
    request: Request,
) -> Result<Accepted, String> {
    // Compatibility entry point for non-graphical callers. Browser
    // publication always supplies an exact candidate validator instead.
    let protected =
        matches!(&request, Request::Edit(current,_) if current.document().has_profiles());
    accept_checked(expected, mount, project, request, |design| {
        if protected || crate::open_solid(design).map_err(explain)?.has_profiles() {
            return Err("Check profile geometry before applying".into());
        }
        Ok(())
    })
}

/// Run the same command and project checks on disposable state. The bool
/// indicates whether publication must also validate the exact candidate.
pub fn preview(
    expected: &Authority,
    mount: usize,
    project: &Option<Project>,
    request: Request<'_>,
) -> Result<(Design, bool), String> {
    let proposal = accept_checked(expected, mount, &mut project.clone(), request, |_| Ok(()))?;
    Ok((proposal.design, true))
}

pub fn accept_checked(
    expected: &Authority,
    mount: usize,
    project: &mut Option<Project>,
    request: Request<'_>,
    validate: impl FnOnce(&Design) -> Result<(), String>,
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
                && crate::open_solid(&p.current().design).map_err(explain)? != *current.document()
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
    }
    if *expected != Authority::capture(mount, project.as_ref()) {
        return Err("Document changed; reopen the part".into());
    }
    validate(&design)?;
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
    use cad_solid::{Action, Edit};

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
    fn primitive_rejection_preserves_the_saved_revision() {
        let mut p = project();
        let s = Session::new(Document::default()).unwrap();
        let before = p.clone();
        let authority = Authority::capture(1, p.as_ref());
        let result = accept_checked(&authority, 1, &mut p, change(&s), |_| {
            Err("Build failed".into())
        });
        assert!(matches!(result,Err(error) if error=="Build failed"));
        assert_eq!(p, before);
        assert_eq!(s.history_lengths(), (0, 0));
    }

    #[test]
    fn rejected_profile_redo_preserves_project_and_stacks() {
        let design: Design =
            serde_json::from_str(include_str!("../../../examples/sketch/mount.json")).unwrap();
        let mut p = Some(
            Project::new(
                "a".repeat(32),
                "Test",
                "b".repeat(32),
                "One",
                design.clone(),
            )
            .unwrap(),
        );
        let authority = |project: &Option<Project>| Authority::capture(1, project.as_ref());
        let mut s = Session::new(Document::open(&design).unwrap()).unwrap();
        assert!(accept(&authority(&p), 1, &mut p, change(&s)).is_err());
        for undo in [false, true] {
            let request = if undo {
                command(&s, Action::Undo)
            } else {
                change(&s)
            };
            s = accept_checked(&authority(&p), 1, &mut p, request, |_| Ok(()))
                .unwrap()
                .session;
        }
        let before = p.clone();
        let (candidate, needed) =
            preview(&authority(&p), 1, &p, command(&s, Action::Redo)).unwrap();
        assert!(needed);
        assert_ne!(candidate, design);
        let failure = accept_checked(&authority(&p), 1, &mut p, command(&s, Action::Redo), |d| {
            assert_eq!(d, &candidate);
            Err("invalid shell".into())
        });
        assert_eq!(failure.err().as_deref(), Some("invalid shell"));
        assert_eq!(before, p);
        assert_eq!(s.history_lengths(), (0, 1));
        assert_eq!(s.revision(), 2);
        let accepted = accept_checked(&authority(&p), 1, &mut p, command(&s, Action::Redo), |_| {
            Ok(())
        })
        .unwrap();
        assert_eq!(accepted.design, candidate);
        assert_eq!(accepted.session.history_lengths(), (1, 0));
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
    fn unsupported_source_version_cannot_be_replaced_by_a_session_edit() {
        let mut p = project();
        let s = Session::new(Document::default()).unwrap();
        let a = Authority::capture(0, p.as_ref());
        p.as_mut().unwrap().documents[0].design.model_version = 1;
        let before = serde_json::json!(p);
        assert!(accept(&a, 0, &mut p, change(&s)).is_err());
        assert_eq!(serde_json::json!(p), before);
        assert_eq!((s.revision(), s.history_lengths()), (0, (0, 0)));
        assert!(!s.reserved("new"));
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
