use dioxus::prelude::*;
use schemaform::{DataRevision, FormDefinition, InstanceIdentity, StateRevision};
use schemaform_dioxus::{FindingProjection, FormHandle, use_form};
use serde_json::{Value, json};
use std::{cell::OnceCell, rc::Rc};

#[derive(Debug, PartialEq)]
struct Live {
    data: Value,
    blocked: Vec<(InstanceIdentity, String, String)>,
    visible_validation: usize,
    data_revision: DataRevision,
    state_revision: StateRevision,
}

fn project(form: &FormHandle) -> Live {
    let reader = form.reader();
    let state = reader.read().unwrap();
    assert!(!state.submission_attempted);
    let mut result = Live {
        data: reader.form_data().unwrap(),
        blocked: vec![],
        visible_validation: 0,
        data_revision: state.data_revision,
        state_revision: state.state_revision,
    };
    for finding in state.findings {
        match finding {
            FindingProjection::Parse { target, .. } => {
                let node = form.node(target).unwrap().unwrap().read().unwrap().unwrap();
                assert!(node.parse_blocker.is_some());
                result.blocked.push((
                    target,
                    node.binding.unwrap().as_str().to_owned(),
                    node.edit_buffer.unwrap(),
                ));
            }
            FindingProjection::Validation { .. } => result.visible_validation += 1,
            _ => panic!("unexpected finding: {finding:?}"),
        }
    }
    println!("{result:?}");
    result
}

type Capture = Rc<OnceCell<(FormHandle, Memo<Live>, Memo<Value>)>>;

fn app(capture: Capture) -> Element {
    let definition = use_hook(|| {
        FormDefinition::compile(json!({
            "$schema":"https://json-schema.org/draft/2020-12/schema",
            "type":"object", "additionalProperties":false,
            "properties":{"samples":{"type":"array","items":{"type":"number","minimum":0}}}
        }))
        .unwrap()
    });
    let form = use_form(definition, json!({"samples":[5,8]})).unwrap();
    let observed = form.clone();
    let live = use_memo(move || project(&observed));
    let reader = form.reader();
    let data_only = use_memo(move || reader.form_data().unwrap());
    capture.get_or_init(|| (form, live, data_only));
    rsx! {}
}

fn main() {
    let capture = Capture::default();
    let mut dom = VirtualDom::new_with_props(app, capture.clone());
    dom.rebuild_in_place();
    dom.in_scope(ScopeId::ROOT, || {
        let (form, live, data_only) = capture.get().unwrap();
        let root = form.reader().read().unwrap().root;
        let node = |id| form.node(id).unwrap().unwrap();
        let array = node(node(root).read().unwrap().unwrap().children[0]);
        let first = array.read().unwrap().unwrap().collection_items[0];
        let row = node(first.identity);
        let initial = live.read();
        let data_revision = initial.data_revision;
        let state_revision = initial.state_revision;
        drop(initial);
        row.actions().input_text("5.").unwrap();
        assert_eq!(live.read().data_revision, data_revision);
        assert_ne!(live.read().state_revision, state_revision);
        for (index, values) in [(0, json!([5, 8])), (1, json!([8, 5]))] {
            if index == 1 {
                array.collection_actions().move_down(first.item).unwrap();
            }
            let current = live.read();
            assert_eq!(current.data["samples"], values);
            assert_eq!(
                current.blocked,
                [(first.identity, format!("/samples/{index}"), "5.".into())]
            );
        }
        row.actions().input_text("5.25").unwrap();
        assert_eq!(live.read().data["samples"], json!([8, 5.25]));
        assert!(live.read().blocked.is_empty());
        assert_eq!(data_only.read()["samples"], json!([5, 8]));

        // A valid number can still violate the schema before the first blur.
        row.actions().input_text("-1").unwrap();
        assert_eq!(live.read().data["samples"], json!([8, -1]));
        assert!(live.read().blocked.is_empty());
        assert_eq!(live.read().visible_validation, 0);
        assert!(row.read().unwrap().unwrap().validation_findings.is_empty());
        let default = schemaform::FindingVisibilityPolicy::default();
        form.set_finding_visibility(
            default.with_validation(schemaform::FindingVisibility::Immediate),
        )
        .unwrap();
        assert_eq!(live.read().visible_validation, 1);
        form.set_finding_visibility(default).unwrap();
        assert_eq!(live.read().visible_validation, 0);
        row.actions().blur().unwrap();
        assert_eq!(live.read().visible_validation, 1);
        form.reset().unwrap();
        assert_eq!(live.read().data["samples"], json!([5, 8]));
        assert_eq!(live.read().visible_validation, 0);
        let _ = form.prepare_advisory_submission().unwrap();
        assert!(form.reader().read().unwrap().submission_attempted);
    });
}
