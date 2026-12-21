//! Compiled in a disposable archive by size25.py. Input always comes from the DOM.
use dioxus::prelude::*;

fn main() {
    dioxus::launch(app);
}

fn app() -> Element {
    let result = use_signal(String::new);
    rsx! {
        Probe { result }
        output { id: "result", "{result}" }
    }
}

#[cfg(feature = "json")]
fn schema() -> serde_json::Value {
    serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object", "required": ["code","length"], "additionalProperties": false,
        "properties": {
            "code": {"type":"string","title":"Code","pattern":"^[A-Z]{2}[0-9]{2}$"},
            "length": {"type":"number","title":"Length","minimum":1,"maximum":100}
        }
    })
}

#[cfg(all(feature = "json", not(feature = "resolve")))]
fn data(code: &str) -> serde_json::Value {
    serde_json::json!({"code":code,"length":2.5})
}

#[cfg(feature = "render")]
#[component]
fn Probe(mut result: Signal<String>) -> Element {
    use schemaform_dioxus::{RenderConfiguration, SchemaForm, use_form};
    let definition = use_hook(|| schemaform::FormDefinition::compile(schema()).unwrap());
    let form = use_form(definition, data("AB12")).unwrap();
    let bound = use_hook(|| {
        #[cfg(not(feature = "kit"))]
        let config = RenderConfiguration::default();
        #[cfg(feature = "kit")]
        let config = {
            use daisy::components::{
                schemaform_daisyui as kit, schemaform_daisyui_collection::DaisyuiCollection,
            };
            RenderConfiguration::builder()
                .controls(kit::controls())
                .structure(kit::structure().with_collection(DaisyuiCollection::default()))
                .summary_presenter(kit::findings())
                .local_presenter(kit::findings())
                .build()
        };
        config.bind(&form).unwrap()
    });
    rsx! {
        SchemaForm {
            form: bound,
            on_submit: move |s: schemaform::SubmissionSnapshot| result.set(s.form_data().to_string()),
        }
    }
}

#[cfg(feature = "typed")]
#[component]
fn Probe(mut result: Signal<String>) -> Element {
    use dioform::{Form, FormHandle, use_form_handle};
    #[derive(Form, Clone, PartialEq)]
    struct Point {
        name: String,
        x: f64,
    }
    let form = use_form_handle(|| {
        FormHandle::new(Point {
            name: "A".into(),
            x: 1.,
        })
    });
    let name = form.text(Point::fields().name());
    let x = dioform::use_number(&form, Point::fields().x());
    #[cfg(feature = "fields")]
    let inputs = {
        use daisy::components::input::InputField;
        rsx! {
            InputField { label: "Name", context: name }
            InputField { label: "X", context: x, r#type: "text" }
        }
    };
    #[cfg(not(feature = "fields"))]
    let inputs = rsx! {
        input { name: "name", value: name.value(), oninput: move |e| name.on_input(e.value()) }
        input { name: "x", value: x.value(), oninput: move |e| x.on_input(e.value()) }
    };
    rsx! {
        {inputs}
        button {
            onclick: move |_| {
                if let Some(snapshot) = form.begin_submission().into_started() {
                    let p = snapshot.into_value();
                    result.set(format!("{}:{}", p.name, p.x));
                    form.finish_submission_success();
                } else {
                    result.set("blocked".into());
                }
            },
            "Check"
        }
    }
}

#[cfg(not(any(feature = "typed", feature = "render")))]
#[component]
fn Probe(mut result: Signal<String>) -> Element {
    let mut input = use_signal(|| "AB12".to_string());
    let check = move |_| result.set(evaluate(&input()));
    #[cfg(feature = "button")]
    let submit = {
        use daisy::components::button::Button;
        rsx! { Button { onclick: check, "Check" } }
    };
    #[cfg(not(feature = "button"))]
    let submit = rsx! { button { onclick: check, "Check" } };
    rsx! {
        input { name: "code", value: "{input}", oninput: move |e| input.set(e.value()) }
        {submit}
    }
}

#[cfg(not(any(feature = "typed", feature = "render")))]
fn evaluate(code: &str) -> String {
    #[cfg(any(feature = "shell", feature = "button", feature = "unused"))]
    let out = code;
    #[cfg(any(feature = "small", feature = "fancy"))]
    let out = {
        let pattern = "^[A-Z]{2}[0-9]{2}$";
        #[cfg(feature = "small")]
        let regular = regex::Regex::new(pattern).unwrap().is_match(code);
        #[cfg(feature = "fancy")]
        let fancy = fancy_regex::Regex::new(pattern)
            .unwrap()
            .is_match(code)
            .unwrap();
        #[cfg(feature = "both")]
        let matched = regular && fancy;
        #[cfg(all(feature = "small", not(feature = "both")))]
        let matched = regular;
        #[cfg(all(feature = "fancy", not(feature = "both")))]
        let matched = fancy;
        matched
    };
    #[cfg(all(
        feature = "json",
        not(any(feature = "resolve", feature = "validate", feature = "core"))
    ))]
    let out = {
        let text = serde_json::json!([schema(), data(code)]).to_string();
        serde_json::from_str::<serde_json::Value>(&text).unwrap()[1].clone()
    };
    #[cfg(feature = "resolve")]
    let out = {
        let uri = "https://example.org/root";
        let r = referencing::Registry::new()
            .add(uri, schema())
            .unwrap()
            .prepare()
            .unwrap();
        r.resolver(referencing::uri::from_str(uri).unwrap())
            .lookup(&format!("#/properties/{code}"))
            .map(|r| r.contents()["title"].as_str().unwrap().to_string())
            .unwrap_or_default()
    };
    #[cfg(feature = "validate")]
    let out = {
        #[cfg(not(any(feature = "draft", feature = "builder")))]
        let validator = jsonschema::validator_for(&schema()).unwrap();
        #[cfg(feature = "draft")]
        let validator = jsonschema::draft202012::new(&schema()).unwrap();
        #[cfg(feature = "builder")]
        let validator = {
            let options = jsonschema::draft202012::options();
            #[cfg(feature = "pattern")]
            let options = options.with_pattern_options(jsonschema::PatternOptions::regex());
            #[cfg(feature = "configured")]
            let options = options.should_validate_formats(false);
            options.build(&schema()).unwrap()
        };
        let instance = data(code);
        #[cfg(not(feature = "iterate"))]
        match validator.validate(&instance) {
            Ok(_) => instance.to_string(),
            Err(error) => format!("blocked: {error}"),
        }
        #[cfg(feature = "iterate")]
        {
            let mut errors = String::new();
            for error in validator.iter_errors(&instance) {
                errors.push_str(&error.to_string());
            }
            if errors.is_empty() {
                instance.to_string()
            } else {
                format!("blocked: {errors}")
            }
        }
    };
    #[cfg(feature = "core")]
    let out = {
        use schemaform::{FormDefinition, SubmissionOutcome};
        let definition = FormDefinition::compile(schema()).unwrap();
        let mut form = definition.create_form(data("AB12")).unwrap();
        let field = form
            .node(form.view().root())
            .unwrap()
            .children()
            .next()
            .unwrap();
        let _ = form.user().input_text(field, code).unwrap();
        match form.prepare_submission().into_parts().1 {
            SubmissionOutcome::Ready(snapshot) => snapshot.form_data().to_string(),
            SubmissionOutcome::Blocked(_) => "blocked".to_string(),
        }
    };
    out.to_string()
}
