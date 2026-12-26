use daisy::components::button::{Button, ButtonColor};
use dioxus::prelude::*;
use dioxus_parameters::{DescriptorForm, Draft, Findings, FormModel, Validity};
use parameters::Diagnostic;

fn load(text: &str) -> Result<FormModel, Diagnostic> {
    cad_input::preflight(text.as_bytes(), 256 * 1024)?;
    let descriptor = serde_json::from_str(text).map_err(|e| {
        let code = if e.is_data() {
            "descriptor.invalid"
        } else {
            "descriptor.json"
        };
        Diagnostic::error("", code, format!("Check the descriptor JSON: {e}"))
    })?;
    FormModel::new(descriptor)
}

#[test]
fn raw_input_is_checked_before_deserialization() {
    for (text, code) in [
        ("{", "descriptor.json"),
        ("{}", "descriptor.invalid"),
        (r#"{"name":"old","name":"new"}"#, "doc.duplicate"),
        (&" ".repeat(262145), "budget.bytes"),
    ] {
        assert_eq!(load(text).err().unwrap().code, code);
    }
}

#[component]
pub fn Runtime() -> Element {
    let mut source = use_signal(String::new);
    let mut loaded = use_signal(|| None::<Result<FormModel, Diagnostic>>);
    let mut state = use_signal(|| None::<Draft>);
    let mut edits = use_signal(|| 0usize);
    rsx! {
        main { class:"min-h-screen bg-base-200 text-base-content p-4",
            div {class:"mx-auto max-w-5xl",
                header {class:"flex flex-wrap gap-3 justify-between items-center py-4",
                    h1 {class:"text-2xl font-bold", "Part Studio · Runtime forms"}
                    a {class:"link",href:"./","Practice planner"}
                }
                div {class:"grid gap-6 md:grid-cols-2 items-start",
                    section {class:"card bg-base-100 p-5 gap-3 min-w-0",
                        label {class:"font-bold",r#for:"source","Model descriptor"}
                        textarea {id:"source",class:"textarea w-full min-h-64 font-mono text-sm",spellcheck:"false",
                            aria_describedby:"limit",oninput:move |event| source.set(event.value())}
                        p {id:"limit", class:"text-sm","Paste JSON up to 256 KiB. Edits stay in this tab."}
                        Button { color:ButtonColor::Primary,onclick:move |_| {
                            state.set(None);
                            edits.set(0);
                            loaded.set(Some(load(&source.peek())));
                        },"Load model" }
                    }
                    section {class:"card bg-base-100 p-5 gap-3 min-w-0 [overflow-wrap:anywhere]",
                        match loaded() {
                            None => rsx! {h2 {class:"font-bold","No model loaded"} p {"Load a descriptor to edit its parameters and inspect the JSON draft."}},
                            Some(Err(issue)) => rsx! {div {role:"alert","data-code":issue.code.clone(),
                                h2 {class:"font-bold","Couldn’t load model"}
                                p {"{issue.path} {issue.message}"}
                            }},
                            Some(Ok(model)) => rsx! { Inspector {model,state,edits} }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Inspector(
    model: FormModel,
    mut state: Signal<Option<Draft>>,
    mut edits: Signal<usize>,
) -> Element {
    let mut external = use_signal(|| None::<Findings>);
    let descriptor = model.descriptor();
    let values = state
        .read()
        .as_ref()
        .map(Draft::projected)
        .unwrap_or_else(|| descriptor.defaults.clone());
    let status = match state.read().as_ref().map(|d| d.validity) {
        None => "Initializing",
        Some(Validity::Valid) => "Valid",
        Some(Validity::Invalid) => "Invalid",
        Some(Validity::Blocked) => "Blocked",
    };
    let field = descriptor.field_order.first().cloned();
    rsx! {
        h2 {class:"text-xl font-bold","{descriptor.name}"}
        p {"{descriptor.description}"}
        DescriptorForm {model:model.clone(),value:values.clone(),external:external(),
            onchange:move |_| edits+=1,
            onstate:move |next| state.set(Some(next))}
        div {class:"flex justify-between gap-2 items-center",
            h3 {class:"font-semibold","Current draft"}
            output {aria_live:"polite","data-edits":"{edits}","{status}"}
        }
        pre {class:"bg-base-200 p-3 whitespace-pre-wrap break-all text-sm", {serde_json::to_string_pretty(&values).unwrap_or_default()} }
        if let Some(field) = field {
            button {class:"btn btn-sm",onclick:move |_| {
                if let Some(draft) = state.peek().as_ref() {
                    let path = format!("/{}", field.replace('~',"~0").replace('/',"~1"));
                    external.set(Some(Findings {id:draft.id, issues:vec![Diagnostic::error(&path,"demo.field","Example external error. Edit to clear.")] }));
                }
            },"Simulate field error"}
        }
    }
}
