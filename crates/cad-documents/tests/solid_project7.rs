use cad_documents::project::Project;
use cad_project::Kind;
use cad_solid::*;
use parameters::Design;
use serde_json::json;

fn plate() -> Document {
    let source = serde_json::from_str(include_str!("../../../examples/solid/plate.json")).unwrap();
    Document::open(&source).unwrap()
}
fn set(d: &mut Document, id: &str, value: f64) {
    let p = d.parameters.iter_mut().find(|p| p.id == id).unwrap();
    p.expr = Expr::Literal {
        unit: Unit::Mm,
        value,
    };
}

#[test]
fn project_snapshot_is_independent() {
    let a = "a".repeat(32);
    let b = "b".repeat(32);
    let mut d = plate();
    let mut p = Project::new(
        "0".repeat(32),
        "Test",
        a.clone(),
        "Original",
        Design::new(&d),
    )
    .unwrap();
    p.derive(b.clone(), "Variant", Kind::Variant).unwrap();
    set(&mut d, "width", 120.);
    p.commit(Design::new(&d)).unwrap();
    assert_ne!(p.live(&a).unwrap().design, p.live(&b).unwrap().design);
    p.trash(&a, true).unwrap();
    let mut saved = serde_json::to_value(&p).unwrap();
    Project::parse(&serde_json::to_vec(&saved).unwrap()).unwrap();
    saved["documents"][0]["design"]["parameters"]["root"]["id"] = json!("missing");
    assert!(Project::parse(&serde_json::to_vec(&saved).unwrap()).is_err());
}

#[cfg(feature = "kernel")]
#[test]
fn edit_and_undo_require_review() {
    use cad_prepare::{Plan, kernel::Material};
    let mut s = Session::new(plate()).unwrap();
    let mut p = Project::new(
        "1".repeat(32),
        "Study",
        "2".repeat(32),
        "Plate",
        Design::new(s.document()),
    )
    .unwrap();
    let measure = |p: &Project| {
        let j = cad_documents::generate(
            &p.current().design,
            p.current().revision,
            cad_kit::Quality::Preview,
            || 0.,
        )
        .unwrap();
        Material::measure(&j).unwrap().stock().clone()
    };
    let stock = measure(&p);
    let mut plan = Plan::seed(&stock, p.active.clone(), 1);
    plan.arrange(&stock, None).unwrap();
    p.save_plan(plan.clone()).unwrap();
    for c in [
        serde_json::from_str(include_str!("../../../examples/solid/width.apply.json")).unwrap(),
        Command {
            expected_revision: 1,
            action: Action::Undo,
        },
    ] {
        s.apply(c).unwrap();
        p.commit(Design::new(s.document())).unwrap();
        let next = measure(&p);
        let rev = p.current().revision;
        assert!(!plan.matches(&next, &p.active, rev));
        assert!(p.save_plan(plan.clone()).is_err());
        let mut reviewed = plan.clone();
        reviewed.reconcile(&next, rev).unwrap();
        if rev == 2 {
            assert!(reviewed.copies[0].plate.is_none())
        }
        assert_eq!(
            Project::parse(&serde_json::to_vec(&p).unwrap())
                .unwrap()
                .project_version,
            2
        );
    }
}
