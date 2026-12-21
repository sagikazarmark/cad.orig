use dioxus::prelude::*;
use schemaform::{
    ExternalFinding, ExternalFindingBatch, FormDefinition, JsonPointer, SubmissionSnapshot,
};
use schemaform_dioxus::{FindingProjection, FormHandle, RenderConfiguration, SchemaForm, use_form};
use serde_json::{Value, json};

fn main() {
    dioxus::launch(app);
}

fn app() -> Element {
    let mut group = use_signal(|| false);
    let mut nullable = use_signal(|| false);
    rsx! {
        button { onclick: move |_| group.set(true), "Ordinary object" }
        button { onclick: move |_| { group.set(true); nullable.set(true); }, "Nullable object" }
        if group() {
            Objects { key: "{nullable}", nullable: nullable() }
        } else {
            Samples {}
        }
    }
}

// Keep this subscription separate from the presentation reader below.
#[cfg(feature = "upgraded")]
fn project(form: &FormHandle) -> Value {
    let state = form.reader().snapshot().unwrap();
    let edits: Vec<_> = state
        .blocked_edits
        .iter()
        .map(|edit| {
            json!([
                format!("{:?}", edit.target),
                edit.binding.as_str(),
                edit.text
            ])
        })
        .collect();
    json!({
        "data":state.form_data, "edits":edits,
        "valid":matches!(state.validation_outcome, schemaform::form::ValidationOutcome::Valid),
        "blocking":state.has_blocking_findings
    })
}

#[cfg(not(feature = "upgraded"))]
fn project(form: &FormHandle) -> Value {
    let reader = form.reader();
    let mut edits = Vec::new();
    for finding in reader.read().unwrap().findings {
        if let FindingProjection::Parse { target, .. } = finding {
            let node = form.node(target).unwrap().unwrap().read().unwrap().unwrap();
            edits.push(json!([
                format!("{target:?}"),
                node.binding.unwrap().as_str(),
                node.edit_buffer.unwrap()
            ]));
        }
    }
    json!({"data":reader.form_data().unwrap(), "edits":edits})
}

#[component]
fn Samples() -> Element {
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
    let ui = form.reader().read().unwrap();
    assert!(!ui.submission_attempted);
    let visible = ui
        .findings
        .iter()
        .filter(|f| matches!(f, FindingProjection::Validation { .. }))
        .count();
    let bound = use_hook(|| RenderConfiguration::default().bind(&form).unwrap());
    let reset = form.clone();
    let diagnose = move |blocking: bool| {
        let pointer = JsonPointer::parse("/samples/0").unwrap();
        let finding = if blocking {
            ExternalFinding::blocking("host", pointer, json!({}))
        } else {
            ExternalFinding::advisory("host", pointer, json!({}))
        };
        form.apply_external_findings(ExternalFindingBatch::new(
            "remote",
            ui.data_revision,
            [finding],
        ))
        .unwrap();
    };
    let block = diagnose.clone();
    rsx! {
        h2 { "Schemaform · samples" }
        button { onclick: move |_| { reset.reset().unwrap(); }, "Reset" }
        button { onclick: move |_| block(true), "Blocking" }
        button { onclick: move |_| diagnose(false), "Advisory" }
        SchemaForm { form: bound, on_submit: move |_| {} }
        p { "Visible validation findings: " output { id: "visible", "{visible}" } }
        pre { id: "live", {live().to_string()} }
    }
}

#[cfg(feature = "upgraded")]
struct Group;

#[cfg(feature = "upgraded")]
impl schemaform_dioxus::FixedObjectRenderer for Group {
    fn fixed_object(&self, context: schemaform_dioxus::FixedObjectContext) -> Element {
        let p = context.presentation;
        let described = p.described_by();
        let help = p.present_help();
        let findings = p.present_findings();
        rsx! {
            fieldset {
                id: p.element_id, tabindex: "-1", "aria-invalid": p.invalid,
                "aria-describedby": described, class: "custom",
                legend { "{p.label} " for action in p.presence { {action.present()} } }
                {help}
                if let Some(value) = p.incompatible_value { output { "{value}" } }
                div { class: "fields", {context.children} }
                {findings}
            }
        }
    }
}

#[component]
fn Objects(nullable: bool) -> Element {
    let definition = use_hook(|| {
        let kind = if nullable {
            json!(["object", "null"])
        } else {
            json!("object")
        };
        FormDefinition::compile(json!({
            "$schema":"https://json-schema.org/draft/2020-12/schema",
            "type":"object", "additionalProperties":false,
            "properties":{"options":{"type":kind,"additionalProperties":false,
                "properties":{"n":{"type":"number","title":"Amount"}}}}
        }))
        .map_err(|e| e.to_string())
    });
    let definition = match definition {
        Ok(d) => d,
        Err(message) => return rsx! { output { id: "compile", "{message}" } },
    };
    let form = use_form(definition, json!({})).unwrap();
    let bound = use_hook(|| {
        let config = RenderConfiguration::builder();
        #[cfg(feature = "upgraded")]
        let config = config
            .structure(schemaform_dioxus::StructureRenderers::default().with_fixed_object(Group));
        config.build().bind(&form).unwrap()
    });
    let data = project(&form)["data"].to_string();
    let mut saved = use_signal(String::new);
    let reload = form.clone();
    let incompatible = form.clone();
    rsx! {
        h2 { "Schemaform · options (nullable: {nullable})" }
        SchemaForm {
            form: bound,
            on_submit: move |s: SubmissionSnapshot| saved.set(s.form_data().to_string()),
            on_error: move |e| -> () { panic!("adapter: {e:?}") }
        }
        p { "JSON: " output { id: "data", "{data}" } }
        p { "Submitted: " output { id: "saved", "{saved}" } }
        button { onclick: move |_| {
            reload.reinitialize(serde_json::from_str(&saved()).unwrap()).unwrap();
        }, "Reload JSON" }
        button { onclick: move |_| {
            incompatible.reinitialize(json!({"options":null})).unwrap();
        }, "Load null" }
        button { onclick: move |_| { form.set_read_only(true).unwrap(); }, "Read only" }
    }
}
