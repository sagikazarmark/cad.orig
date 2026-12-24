//! Project Schemaform's canonical document and any blocked edits for a live host.
use daisy::components::{
    button::Button, schemaform_daisyui as kit, schemaform_daisyui_collection::DaisyuiCollection,
};
use daisy::components::{
    native_select::{NativeSelect, NativeSelectOption},
    slider::Slider,
};
use dioxus::prelude::*;
use parameters::{Design, Diagnostic, Spec};
use schemaform::ui::v1 as ui;
use schemaform::{
    ExternalFinding, ExternalFindingBatch, FindingVisibility, FindingVisibilityPolicy,
    FormDefinition, JsonPointer,
};
use schemaform_dioxus::*;
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Clone)]
struct Hints {
    schema: Value,
    current: Memo<Design>,
    advanced: Signal<bool>,
}

impl ControlMatcher for Live {
    fn matches(&self, _: schemaform::definition::DefinitionNodeView<'_>) -> bool {
        true
    }
}
impl ControlRenderer for Live {
    fn render(&self, context: ControlRenderContext) -> Element {
        rsx! { Annotated {context} }
    }
}

#[component]
fn Annotated(context: ControlRenderContext) -> Element {
    let Hints {
        schema,
        current,
        advanced,
    } = use_context::<Hints>();
    let path = context.control().name.clone();
    let Some(node) = context.node().read().ok().flatten() else {
        return rsx! {};
    };
    let mut field = &schema;
    for key in path.split('/').skip(1) {
        field = if field["type"] == "array" {
            &field["items"]
        } else {
            &field["properties"][key]
        };
    }
    let data = current.read();
    let parent = path.rsplit_once('/').unwrap().0;
    let siblings = data.parameters.pointer(parent).unwrap_or(&Value::Null);
    let matches = |key: &str| {
        field[key]
            .as_object()
            .is_some_and(|rule| rule.iter().all(|(k, v)| siblings[k] == *v))
    };
    let invalid = context.presentation().invalid || node.parse_blocker.is_some();
    if !invalid && field.get("x-visible-if").is_some() && !matches("x-visible-if") {
        return rsx! {};
    }
    let disabled = !invalid && matches("x-disabled-if");
    let hidden = !invalid && field["x-advanced"] == true && !advanced();
    let step = field["x-step"].as_f64().unwrap_or(1.);
    let lo = field["minimum"].as_f64().unwrap_or(f64::MIN);
    let hi = field["maximum"].as_f64().unwrap_or(f64::MAX);
    let number = node.current_data.as_ref().and_then(Value::as_f64);
    let label = field["title"].as_str().unwrap_or(&node.label);
    let slider_label = label.split(" (").next().unwrap();
    let edit = context.clone();
    let slider = context.clone();
    let widget = kit::DaisyuiControlRenderer::default()
        .density(kit::Density::Compact)
        .render(context);
    rsx! {
        fieldset { disabled, hidden, "data-path":path, class:"min-w-0",
            div { onkeydown:move |event| {
                // Arrow keys belong to the IME while choosing a candidate.
                if event.is_composing() { return; }
                let Some(n)=number else {return};
                let delta=match event.key(){Key::ArrowUp=>step,Key::ArrowDown=>-step,_=>return};
                event.prevent_default();
                edit.report(edit.actions().input_text(step_text((n+delta).clamp(lo,hi))));
            }, {widget} }
            if field["x-slider"]==true {
                Slider { class:"w-full mt-2", label:"{slider_label} slider", min:lo,max:hi,step,
                    disabled, value:Some(number.unwrap_or(lo).clamp(lo,hi)),
                    on_change:move |v| {slider.report(slider.actions().input_text(step_text(v)));}
                }
            }
        }
    }
}

fn step_text(n: f64) -> String {
    format!("{n:.12}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}

pub fn draft(form: &FormHandle, template: &Design) -> Result<Design, HandleError> {
    let snapshot = form.reader().snapshot()?;
    let mut parameters = snapshot.form_data;
    for edit in snapshot.blocked_edits {
        if let Some(slot) = parameters.pointer_mut(edit.binding.as_str()) {
            *slot = Value::String(edit.text);
        }
    }
    // Schemaform retains arbitrary decimal spelling. Use the same binary64
    // representation as the worker for equality, leaving input buffers alone.
    normalize_numbers(&mut parameters);
    Ok(Design {
        parameters,
        ..template.clone()
    })
}

pub use parameters::normalize_numbers;

struct Live;
impl FixedObjectRenderer for Live {
    fn fixed_object(&self, cx: FixedObjectContext) -> Element {
        let p = cx.presentation;
        let inactive = p
            .presence
            .iter()
            .any(|a| a.kind == AffordanceKind::Materialize);
        rsx! {
            fieldset {
                id:p.element_id.clone(), tabindex:"-1", class:"grid gap-2 min-w-0",
                aria_invalid:p.invalid, aria_describedby:p.described_by(),
                legend {class:"font-semibold", "{p.label}"}
                {p.present_help()}
                {p.present_findings()}
                if let Some(value) = &p.incompatible_value { output {"{value}"} }
                if !p.presence.is_empty() {
                    div { class:"flex flex-wrap gap-2",
                        for action in &p.presence {
                            Button {key:"{action.id}", id:action.id.clone(), r#type:"button",
                                size:daisy::components::button::ButtonSize::Sm,
                                onclick:{let a=action.clone();move |_|a.invoke()}, "{action.label}"}
                        }
                    }
                }
                div {hidden:inactive, class:"grid gap-2 min-w-0", {cx.children}}
            }
        }
    }
}
impl ShellRenderer for Live {
    fn shell(&self, cx: ShellContext) -> Element {
        rsx! {
            if let Some(id) = cx.heading_id { h2 { id, class:"sr-only", "{cx.presentation.label}" } }
            div { aria_live:"polite", {cx.summary} }
            div { class:"grid gap-3 min-w-0", {cx.body} }
        }
    }
}
impl Localizer for Live {
    fn localize(&self, message: &MessageDescriptor) -> String {
        message.parameters["cad_message"]
            .as_str()
            .unwrap_or(&message.fallback)
            .into()
    }
}

fn schema(spec: &Spec) -> Value {
    let mut schema = spec.schema.clone();
    fn annotate(schema: &mut Value) {
        if let Some(items) = schema.get_mut("items") {
            annotate(items);
        }
        let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) else {
            return;
        };
        for (key, field) in properties {
            annotate(field);
            let label = key.replace('_', " ");
            let mut chars = label.chars();
            let label = format!(
                "{}{}",
                chars.next().unwrap_or_default().to_uppercase(),
                chars.as_str()
            );
            let label = field["title"].as_str().unwrap_or(&label);
            field["title"] = match field["x-unit"].as_str() {
                Some(unit) => format!("{label} ({unit})"),
                None => label.to_owned(),
            }
            .into();
        }
    }
    annotate(&mut schema);
    schema
}

fn definition(spec: &Spec) -> FormDefinition {
    let schema = schema(spec);
    let order = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .map(ui::PropertyPosition::Property);
    let auto = ui::Auto::new(ui::Binding::root(JsonPointer::parse("").unwrap()))
        .properties(ui::PropertySelection::default().order(order));
    FormDefinition::compiler(schema)
        .ui_schema(ui::UiSchema::new(ui::Element::Auto(auto)))
        .compile()
        .expect("trusted schema")
}

fn configuration() -> RenderConfiguration {
    RenderConfiguration::builder()
        .controls(kit::controls().matcher(
            kit::DAISYUI_CONTROL_PRIORITY + 1,
            Arc::new(Live),
            Arc::new(Live),
        ))
        .format_input_type("color", InputType::Color)
        .structure(
            kit::structure()
                .with_shell(Live)
                .with_fixed_object(Live)
                .with_collection(DaisyuiCollection::default()),
        )
        .localizer(Arc::new(Live))
        .summary_presenter(kit::findings())
        .local_presenter(kit::findings())
        .build()
}

#[component]
pub fn ParameterForm(
    spec: Spec,
    value: Design,
    onchange: EventHandler<Design>,
    #[props(default)] external: Vec<Diagnostic>,
    #[props(default)] reset_id: usize,
) -> Element {
    // Dioxus 0.7 compares keys in iterator fragments. A key on a static
    // child alone leaves the old form handle mounted across a replacement.
    rsx! {
        for id in [reset_id] {
            BoundParameters {key:"{spec.id}-{id}",spec:spec.clone(), value:value.clone(),onchange,external:external.clone()}
        }
    }
}

#[component]
fn BoundParameters(
    spec: Spec,
    value: Design,
    onchange: EventHandler<Design>,
    external: Vec<Diagnostic>,
) -> Element {
    let definition = use_hook(|| definition(&spec));
    let form = use_form(definition, value.parameters.clone()).expect("validated seed");
    let bound = use_hook(|| {
        use FindingVisibility::Immediate;
        form.set_finding_visibility(FindingVisibilityPolicy::new(Immediate, Immediate))
            .unwrap();
        configuration().bind(&form).expect("renderer preflight")
    });
    let observed = form.clone();
    let template = spec.defaults.clone();
    let current = use_memo(move || draft(&observed, &template).expect("mounted form"));
    let mut advanced = use_signal(|| false);
    use_context_provider(|| Hints {
        schema: schema(&spec),
        current,
        advanced,
    });
    let mut last = use_signal(|| value.clone());
    use_effect(move || {
        let next = current();
        if next != *last.peek() {
            last.set(next.clone());
            onchange.call(next);
        }
    });
    let mut issues = spec.validate(&current());
    // Schemaform already reports the schema's range constraints inline and
    // in the summary. Keep the CAD validator authoritative for the worker.
    issues.retain(|d| d.code != "value.range");
    if current() == value {
        issues.extend(external);
    }
    let revision = form.reader().read().unwrap().data_revision;
    let report = form.clone();
    use_effect(use_reactive(
        (&issues, &revision),
        move |(issues, revision)| {
            let findings: Vec<_> = issues
                .into_iter()
                .map(|d| {
                    let path = JsonPointer::parse(d.path).unwrap();
                    let params = json!({"cad_message":d.message});
                    if d.warning {
                        ExternalFinding::advisory(d.code, path, params)
                    } else {
                        ExternalFinding::blocking(d.code, path, params)
                    }
                })
                .collect();
            report
                .apply_external_findings(ExternalFindingBatch::new("cad", revision, findings))
                .expect("current diagnostics");
        },
    ));
    let defaults = spec.defaults.parameters;
    let presets = spec.presets;
    let placeholder = use_signal(|| None::<usize>);
    let preset_value = use_hook(|| ReadSignal::from(placeholder));
    let preset_binding = crate::use_select_binding(None);
    let switch = form.clone();
    let restore = form.clone();
    let mut before_reset = use_signal(|| None::<Value>);
    let at_defaults = current.read().parameters == defaults;
    use_effect(use_reactive!(|at_defaults| {
        if !at_defaults {
            before_reset.set(None);
        }
    }));
    let has_advanced = spec.schema["properties"]
        .as_object()
        .unwrap()
        .values()
        .any(|f| f["x-advanced"] == true);
    rsx! {
        div { class:"parameter-form grid gap-3", "data-model":spec.id,
            div { class:"flex flex-wrap gap-2 justify-end items-center",
                if !presets.is_empty() {
                    NativeSelect::<usize> {
                        class:"flex-1", aria_label:"Preset",placeholder:"Preset",
                        options:presets.iter().enumerate().map(|(i,(s,_))|NativeSelectOption::new(i,s)).collect(),
                        value:Some(preset_value), binding:preset_binding,
                        on_change:move |next:Option<usize>| if let Some(i)=next {
                            switch.reinitialize(presets[i].1.parameters.clone()).unwrap();
                        }
                    }
                }
                if at_defaults && before_reset.read().is_some(){
                    Button { r#type:"button", onclick:move |_| {
                        if let Some(previous)=before_reset.take(){
                            restore.reinitialize(previous).unwrap();
                        }
                    }, "Undo reset" }
                }
                Button { r#type:"button", onclick:move |_| {
                    if !at_defaults {before_reset.set(Some(current.peek().parameters.clone()));}
                    form.reinitialize(defaults.clone()).unwrap();
                }, "Reset" }
            }
            if has_advanced {
                details { ontoggle:move |_| advanced.toggle(), summary {class:"cursor-pointer text-sm", "Advanced"} }
            }
            SchemaForm { form:bound, on_submit:move |_| {} }
        }
    }
}

#[test]
fn schemaform_resolves_local_references_in_an_extension_schema() {
    // The catalog normally inlines subschemas. Exercise the public compiler's
    // reference handling independently, without changing headless limits.
    let mut spec = generators::assembly::components().remove(0);
    spec.schema = json!({
        "$schema":"https://json-schema.org/draft/2020-12/schema",
        "type":"object", "required":["position"],
        "properties":{"position":{"$ref":"#/$defs/position"}},
        "$defs":{"position":{
            "type":"object","required":["x"],
            "properties":{"x":{"type":"number","minimum":0}}
        }}
    });
    let def = definition(&spec);
    for (x, accepted) in [(-1., false), (1., true)] {
        let mut form = def.create_form(json!({"position":{"x":x}})).unwrap();
        assert_eq!(
            matches!(
                form.prepare_submission().into_parts().1,
                schemaform::SubmissionOutcome::Ready(_)
            ),
            accepted
        );
    }
}

#[test]
fn catalog_compiles_with_defaults_and_presets() {
    use parameters::Parameters;
    for spec in generators::catalog()
        .into_iter()
        // Assembly and Solid part never mount a schema-generated editor.
        .filter(|s| s.id != generators::assembly::Document::ID && s.id != "solid-part")
        .chain(generators::assembly::components())
    {
        let definition = definition(&spec);
        for d in std::iter::once(&spec.defaults).chain(spec.presets.iter().map(|p| &p.1)) {
            let mut form = definition.create_form(d.parameters.clone()).unwrap();
            assert!(
                matches!(
                    form.prepare_submission().into_parts().1,
                    schemaform::SubmissionOutcome::Ready(_)
                ),
                "{}",
                spec.id
            );
        }
    }
}
