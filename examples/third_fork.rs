//! Integration check installed only in the extended checkout.
use cad_documents::project::Project;
use cad_project::Kind;
use generators::third::Stand;
use parameters::Design;

#[test]
fn third_family_fork() {
    let stand = Design::new(&Stand::default());
    let mut project = Project::new("0".repeat(32), "Test", "1".repeat(32), "One", stand).unwrap();
    project.derive("2".repeat(32), "Copy", Kind::Fork).unwrap();
    assert_eq!(project.current().design.model, "assembly");
    let reopened = Project::parse(&serde_json::to_vec(&project).unwrap()).unwrap();
    assert_eq!(reopened, project);
}
