use dioxus::prelude::*;
use schemaform::{CompileError, FormDefinition, SubmissionOutcome, form::ValidationOutcomeView};
use schemaform_dioxus::{
    BuiltinControlRenderer, ControlMatcher, ControlRegistry, RenderConfiguration, SchemaForm,
    use_form,
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

fn schema(kind: Value) -> Value {
    json!({
        "$schema":"https://json-schema.org/draft/2020-12/schema",
        "type":"object", "additionalProperties":false,
        "properties":{"options":{"type":kind,"additionalProperties":false,
            "properties":{"n":{"type":"number"}}}}
    })
}

#[derive(Default)]
struct Matched(Mutex<Vec<String>>);

impl ControlMatcher for Matched {
    fn matches(&self, node: schemaform::definition::DefinitionNodeView<'_>) -> bool {
        self.0
            .lock()
            .unwrap()
            .push(node.binding().unwrap().as_str().to_owned());
        true
    }
}

fn app((seed, matched): (Value, Arc<Matched>)) -> Element {
    let definition = use_hook(|| FormDefinition::compile(schema(json!("object"))).unwrap());
    let form = use_form(definition, seed).unwrap();
    let bound = use_hook(|| {
        let controls =
            ControlRegistry::empty().matcher(1, matched, Arc::new(BuiltinControlRenderer));
        RenderConfiguration::builder()
            .controls(controls)
            .build()
            .bind(&form)
            .unwrap()
    });
    rsx! { SchemaForm { form: bound, on_submit: move |_| {} } }
}

fn main() {
    let nullable = schema(json!(["object", "null"]));
    let Err(CompileError::Capability(report)) = FormDefinition::compile(nullable.clone()) else {
        panic!("expected a capability error");
    };
    assert!(report.findings().any(|f| f.is_blocking()
        && f.instance_location().as_str() == "/options"
        && f.code() == "validation.type.ambiguous"));
    let analysis = FormDefinition::compiler(nullable).analyze().unwrap();
    assert!(analysis.capability_report().is_blocking());
    let optional = FormDefinition::compile(schema(json!("object"))).unwrap();
    for seed in [
        json!({}),
        json!({"options":null}),
        json!({"options":{}}),
        json!({"options":{"n":3}}),
    ] {
        let matched = Arc::new(Matched::default());
        let mut dom = VirtualDom::new_with_props(app, (seed.clone(), matched.clone()));
        dom.rebuild_in_place();
        assert_eq!(*matched.0.lock().unwrap(), ["/options/n"]);
        for (lenient, definition) in [(false, &optional), (true, analysis.definition())] {
            let mut form = definition.create_form(seed.clone()).unwrap();
            let valid = matches!(
                form.view().validation_outcome(),
                ValidationOutcomeView::Valid
            );
            assert_eq!(valid, lenient || seed.get("options") != Some(&Value::Null));
            let round_trip: Value =
                serde_json::from_slice(&serde_json::to_vec(form.form_data()).unwrap()).unwrap();
            assert_eq!(round_trip, seed);
            form.reinitialize(round_trip).unwrap();
            let child = form
                .node(form.view().root())
                .unwrap()
                .children()
                .next()
                .unwrap();
            assert!(form.user().set_null(child).is_err());
            if !lenient {
                match seed.get("options") {
                    None => {
                        form.user().materialize(child).unwrap();
                    }
                    Some(Value::Null) => {
                        form.user().replace_value(child, json!({})).unwrap();
                    }
                    Some(_) => {
                        form.user().remove_value(child).unwrap();
                    }
                }
            } else {
                form.try_transact(|tx| {
                    tx.set(
                        &schemaform::JsonPointer::parse("/options").unwrap(),
                        json!({"n":9}),
                    );
                    Ok::<_, ()>(())
                })
                .unwrap();
            }
            assert_ne!(form.form_data(), &seed);
            let _ = form.reset();
            assert_eq!(form.form_data(), &seed);
            let outcome = form.prepare_submission().into_parts().1;
            let ready = matches!(outcome, SubmissionOutcome::Ready(_));
            assert_eq!(ready, valid && !lenient);
            if let SubmissionOutcome::Ready(snapshot) = outcome {
                assert_eq!(snapshot.form_data(), &seed);
            }
            println!("{seed} nullable/lenient={lenient} valid={valid} ready={ready}");
        }
    }

    let mut array = schema(json!("object"));
    array["properties"]["options"] = json!({"type":["array","null"],"items":{"type":"number"}});
    assert!(matches!(
        FormDefinition::compile(array),
        Err(CompileError::Capability(_))
    ));
    let mut scalar = schema(json!("object"));
    scalar["properties"]["options"] = json!({"type":["number","null"]});
    let mut form = FormDefinition::compile(scalar)
        .unwrap()
        .create_form(json!({}))
        .unwrap();
    let child = form
        .node(form.view().root())
        .unwrap()
        .children()
        .next()
        .unwrap();
    form.user().set_null(child).unwrap();
    assert_eq!(form.form_data(), &json!({"options":null}));
    form.user().remove_value(child).unwrap();
    assert_eq!(form.form_data(), &json!({}));
}
