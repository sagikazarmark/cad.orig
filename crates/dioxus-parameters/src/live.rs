//! Project Schemaform's canonical document and any blocked edits for a live host.
use crate::definition::{FormModel, check_seed, generation};
use daisy::components::{
    button::Button, schemaform_daisyui as kit, schemaform_daisyui_collection::DaisyuiCollection,
};
use daisy::components::{
    native_select::{NativeSelect, NativeSelectOption},
    slider::Slider,
};
use dioxus::prelude::*;
use parameters::{Design, Diagnostic, Spec};
use schemaform::{
    ExternalFinding, ExternalFindingBatch, FindingVisibility, FindingVisibilityPolicy, JsonPointer,
    form::DataRevision,
};
use schemaform_dioxus::*;
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Clone)]
struct Hints {
    model: FormModel,
    current: Memo<Value>,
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
        model,
        current,
        advanced,
    } = use_context::<Hints>();
    let path = context.control().name.clone();
    let Some(node) = context.node().read().ok().flatten() else {
        return rsx! {};
    };
    let field = field_at(&model.0.schema, &path).unwrap_or(&Value::Null);
    let data = current.read();
    let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
    let siblings = data.pointer(parent).unwrap_or(&Value::Null);
    let matches = |key: &str| {
        field[key]
            .as_object()
            .is_some_and(|rule| rule.iter().all(|(k, v)| siblings.get(k) == Some(v)))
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
    let slider_label = label.split_once(" (").map_or(label, |(s, _)| s);
    let edit = context.clone();
    let slider = context.clone();
    let widget = match context.control().kind {
        ControlKind::String | ControlKind::Number | ControlKind::Integer => {
            rsx! {TextField {context}}
        }
        _ => kit::DaisyuiControlRenderer::default()
            .density(kit::Density::Compact)
            .render(context),
    };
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

// The quoted "value" is intentional: Dioxus 0.7's built-in value attribute
// is volatile. A metadata render can replay the previous text before the edit
// memo updates, moving the caret. Write only changes to Schemaform's buffer.
#[component]
fn TextField(context: ControlRenderContext) -> Element {
    let edit = use_text_edit(&context);
    let p = context.presentation();
    let control = context.control();
    let (kind, mode) = match control.kind {
        ControlKind::Number => ("number", "decimal"),
        ControlKind::Integer => ("integer", "numeric"),
        _ => ("string", "text"),
    };
    let class = if p.invalid {
        "input input-error"
    } else {
        "input"
    };
    rsx! {
        div {class:"grid gap-1 min-w-0",
            label {class:"text-sm font-medium", r#for:p.element_id.clone(),"{p.label}"}
            input {
                id:p.element_id.clone(),class,name:control.name.clone(),
                r#type:control.input_type.as_str(),inputmode:mode,
                "data-schemaform-control":kind, required:control.required,
                aria_invalid:p.invalid, aria_describedby:p.described_by(),
                readonly:edit.read_only, placeholder:control.placeholder.clone(),
                "value":edit.value.cloned(),
                oninput:move |event| edit.input.call(event.value()),
                oncompositionstart:move |_| edit.composition_start.call(()),
                oncompositionend:move |_| edit.composition_end.call(()),
                onblur:move |_| edit.blur.call(()),
            }
            {p.present_help()}
            if let Some(value) = &p.incompatible_value { output {"{value}"} }
            for action in &p.presence {
                Button {key:"{action.id}", id:action.id.clone(), r#type:"button",
                    size:daisy::components::button::ButtonSize::Sm,
                    onclick:{let a=action.clone();move |_|a.invoke()}, "{action.label}"}
            }
            {p.present_findings()}
        }
    }
}

fn step_text(n: f64) -> String {
    format!("{n:.12}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}

fn field_at<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    JsonPointer::parse(path).ok()?;
    let mut field = root;
    let mut remaining = 128usize;
    let mut keys = path.split('/').skip(1);
    loop {
        while let Some(reference) = field["$ref"].as_str() {
            remaining = remaining.checked_sub(1)?;
            field = root.pointer(reference.strip_prefix('#')?)?;
        }
        let Some(key) = keys.next() else {
            return Some(field);
        };
        if let Some(arms) = field["anyOf"].as_array() {
            field = arms.iter().find(|f| f["type"] != "null")?;
        }
        field = if field["type"] == "array" {
            key.parse::<usize>().ok()?;
            field.get("items")?
        } else {
            field["properties"].get(key.replace("~1", "/").replace("~0", "~"))?
        };
    }
}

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
        if message.key.as_deref() == Some("schemaform.validation.maximum")
            && let Some(bound) = message.parameters.get("limit")
        {
            return format!("Enter at most {bound}.");
        }
        if message.key.as_deref() == Some("schemaform.finding.summary-entry")
            && let Some(label) = message.parameters["label"].as_str()
            && let Some(text) = message.parameters["message"].as_str()
        {
            // Keep the summary link short; the field has the full remedy.
            if text.chars().count() > 90
                && let Some((first, _)) = text.split_once(". ")
            {
                return format!("{label}: {first}.");
            }
            return format!("{label}: {text}");
        }
        message.parameters["cad_message"]
            .as_str()
            .unwrap_or(&message.fallback)
            .into()
    }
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

/// Identifies this opening and edit, including unparseable text and resets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DraftId(usize);

#[derive(Clone, PartialEq, Debug)]
pub struct Findings {
    pub id: DraftId,
    pub issues: Vec<Diagnostic>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Validity {
    Valid,
    Invalid,
    Blocked,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Draft {
    pub id: DraftId,
    /// Canonical data. Never submit while invalid or blocked.
    pub values: Value,
    /// JSON Pointer and literal text of each unparseable input.
    pub blocked: Vec<(String, String)>,
    pub validity: Validity,
}

impl Draft {
    /// Project blocked text for display or the legacy Design callback.
    pub fn projected(&self) -> Value {
        let mut values = self.values.clone();
        for (path, text) in &self.blocked {
            if let Some(slot) = values.pointer_mut(path) {
                *slot = Value::String(text.clone());
            } else if let Some((parent, key)) = path.rsplit_once('/')
                && let Some(map) = values.pointer_mut(parent).and_then(Value::as_object_mut)
            {
                map.insert(
                    key.replace("~1", "/").replace("~0", "~"),
                    Value::String(text.clone()),
                );
            }
        }
        values
    }
}

fn error(issue: &Diagnostic) -> Element {
    rsx! {p {role:"alert","data-code":issue.code.clone(),"{issue.path} {issue.message}"}}
}

/// `value` seeds a mount. Parent echoes do not replace edit buffers. Change
/// `reset_id` for an external replacement, or install a fresh `FormModel`.
/// `onstate` reports initial state and updates. Only edits (including presets,
/// reset and undo) call `onchange`, before `onstate`. Tag replies with `Draft.id`.
#[component]
pub fn DescriptorForm(
    model: FormModel,
    value: Value,
    onchange: EventHandler<Draft>,
    onstate: EventHandler<Draft>,
    #[props(default)] external: Option<Findings>,
    #[props(default)] reset_id: usize,
) -> Element {
    let generation = model.0.generation;
    // Dioxus 0.7 only reconciles keys inside an iterator fragment.
    rsx! {
        for id in [reset_id] {
            BoundParameters {key:"{generation}-{id}",model:model.clone(),value:value.clone(),
                onchange,onstate,external:external.clone()}
        }
    }
}

#[component]
pub fn ParameterForm(
    spec: Spec,
    value: Design,
    onchange: EventHandler<Design>,
    #[props(default)] external: Vec<Diagnostic>,
    #[props(default)] explain: Option<ExplainFinding>,
    #[props(default = "Reset")] reset_label: &'static str,
    #[props(default)] reset_id: usize,
) -> Element {
    let prepared = use_memo(use_reactive((&spec,), |(s,)| FormModel::new((&s).into())));
    let model = match prepared() {
        Ok(model) => model,
        Err(issue) => return error(&issue),
    };
    let generation = model.0.generation;
    rsx! {
        for id in [reset_id] {
            BoundParameters {key:"{generation}-{id}",model:model.clone(),value:value.parameters.clone(),
                typed:spec.clone(),legacy:external.clone(),explain,reset_label,onstate:move |_|{},
                onchange:{let template=value.clone();move |draft:Draft| {
                    onchange.call(Design {parameters:draft.projected(),..template.clone()});
                }}
            }
        }
    }
}

fn findings(schema: &Value, issues: &[Diagnostic]) -> Result<Vec<ExternalFinding>, Diagnostic> {
    let mut result = Vec::new();
    for d in issues {
        let path = JsonPointer::parse(&d.path)
            .ok()
            .filter(|_| field_at(schema, &d.path).is_some())
            .ok_or_else(|| {
                Diagnostic::error(
                    "",
                    "form.pointer",
                    format!("Unknown field path: {}", d.path),
                )
            })?;
        let params = json!({"cad_message":d.message});
        let finding = if d.warning {
            ExternalFinding::advisory(&d.code, path, params)
        } else {
            ExternalFinding::blocking(&d.code, path, params)
        };
        if !result.contains(&finding) {
            result.push(finding);
        }
    }
    Ok(result)
}

fn replace(form: &FormHandle, value: Value, mut failure: Signal<Option<Diagnostic>>) {
    let result = check_seed(&value).and_then(|_| {
        form.reinitialize(value)
            .map_err(|e| Diagnostic::error("", "form.replace", e.to_string()))
    });
    failure.set(result.err());
}

/// Customize the message for a typed validation code without changing
/// the diagnostic path, blocking state, or headless validation contract.
pub type ExplainFinding = Callback<(String, Value), Option<String>>;

#[component]
fn BoundParameters(
    model: FormModel,
    value: Value,
    onchange: EventHandler<Draft>,
    onstate: EventHandler<Draft>,
    #[props(default)] typed: Option<Spec>,
    #[props(default)] explain: Option<ExplainFinding>,
    #[props(default = "Reset")] reset_label: &'static str,
    #[props(default)] legacy: Vec<Diagnostic>,
    #[props(default)] external: Option<Findings>,
) -> Element {
    // Mount-only results cannot change during this component's lifetime.
    if let Err(issue) = use_hook(|| check_seed(&value)) {
        return error(&issue);
    }
    let Ok(form) = use_form(model.0.definition.clone(), value.clone()) else {
        return error(&Diagnostic::error(
            "",
            "form.seed",
            "Cannot initialize the supplied form values.",
        ));
    };
    let bound = use_hook(|| {
        use FindingVisibility::Immediate;
        form.set_finding_visibility(FindingVisibilityPolicy::new(Immediate, Immediate))
            .map_err(|e| Diagnostic::error("", "form.visibility", e.to_string()))?;
        configuration()
            .bind(&form)
            .map_err(|e| Diagnostic::error("/schema", "form.bind", e.to_string()))
    });
    let bound = match bound {
        Ok(bound) => bound,
        Err(issue) => return error(&issue),
    };
    let observed = form.clone();
    let snapshot = use_memo(move || observed.reader().snapshot().map_err(|e| e.to_string()));
    // Visibility, blur and applying findings can advance state_revision.
    // Only canonical revisions and blocked input belong to an edit.
    let for_worker = typed.is_some();
    let input = use_memo(move || {
        snapshot.read().as_ref().ok().map(|s| {
            let mut values = s.form_data.clone();
            // Only a Design crosses the binary64 worker boundary. Preserve
            // the exact JSON Schemaform validated for descriptor consumers.
            if for_worker {
                parameters::normalize_numbers(&mut values);
            }
            let blocked = s
                .blocked_edits
                .iter()
                .map(|e| (e.binding.as_str().to_owned(), e.text.clone()))
                .collect::<Vec<_>>();
            (s.data_revision, values, blocked)
        })
    });
    let edit = use_memo(move || {
        input().map(|(revision, values, blocked)| {
            (
                revision,
                Draft {
                    id: DraftId(generation()),
                    values,
                    blocked,
                    validity: Validity::Valid,
                },
            )
        })
    });
    let current = use_memo(move || {
        edit.read()
            .as_ref()
            .map(|(_, d)| d.projected())
            .unwrap_or_default()
    });
    let mut advanced = use_signal(|| false);
    use_context_provider(|| Hints {
        model: model.clone(),
        current,
        advanced,
    });
    let mut issues = Vec::new();
    if let Some(spec) = typed {
        issues = spec.validate(&Design {
            parameters: current(),
            ..spec.defaults.clone()
        });
        // Schemaform already presents range constraints and parse blockers.
        issues.retain(|d| {
            d.code != "value.range"
                && !(d.code == "value.type"
                    && edit.read().as_ref().is_some_and(|(_, dft)| {
                        dft.blocked.iter().any(|(path, _)| path == &d.path)
                    }))
        });
        if let Some(explain) = explain {
            for issue in &mut issues {
                if let Some(message) = explain.call((issue.code.clone(), current())) {
                    issue.message = message;
                }
            }
        }
        if current() == value {
            issues.extend(legacy);
        }
    } else if let Some(batch) = external
        && edit.read().as_ref().is_some_and(|(_, d)| d.id == batch.id)
    {
        issues = batch.issues;
    }
    let revision = edit.read().as_ref().map(|(r, _)| *r);
    let mut reporting_error = use_signal(|| None::<Diagnostic>);
    let failure = use_signal(|| None::<Diagnostic>);
    let report = form.clone();
    let installed = model.clone();
    use_effect(use_reactive(
        (&issues, &revision),
        move |(issues, revision): (Vec<Diagnostic>, Option<DataRevision>)| {
            let Some(revision) = revision else { return };
            let result = findings(&installed.0.schema, &issues).and_then(|findings| {
                report
                    .apply_external_findings(ExternalFindingBatch::new("cad", revision, findings))
                    .map_err(|e| Diagnostic::error("", "form.findings", e.to_string()))
            });
            if result.is_err() {
                let _ = report.apply_external_findings(ExternalFindingBatch::new(
                    "cad",
                    revision,
                    vec![],
                ));
            }
            reporting_error.set(result.err());
        },
    ));
    let mut last = use_signal(|| None::<Draft>);
    use_effect(move || {
        let Some((_, mut next)) = edit() else { return };
        next.validity = if !next.blocked.is_empty() {
            Validity::Blocked
        } else if failure.read().is_some()
            || reporting_error.read().is_some()
            || snapshot
                .read()
                .as_ref()
                .is_ok_and(|s| s.has_blocking_findings)
        {
            Validity::Invalid
        } else {
            Validity::Valid
        };
        if last.peek().as_ref() != Some(&next) {
            let changed = last.peek().as_ref().is_some_and(|old| old.id != next.id);
            last.set(Some(next.clone()));
            if changed {
                onchange.call(next.clone());
            }
            onstate.call(next);
        }
    });
    let descriptor = model.descriptor();
    let presets = &descriptor.presets;
    let options = presets
        .iter()
        .enumerate()
        .map(|(i, p)| NativeSelectOption::new(i, &p.name))
        .collect::<Vec<_>>();
    let choices = model.clone();
    let reset = model.clone();
    let matching = model.clone();
    let selected = use_memo(move || {
        matching
            .descriptor()
            .presets
            .iter()
            .position(|p| p.values == *current.read())
    });
    let preset_value = use_hook(|| ReadSignal::from(selected));
    let preset_binding = crate::use_select_binding(None);
    let switch = form.clone();
    let restore = form.clone();
    let mut before_reset = use_signal(|| None::<Value>);
    let mut before_preset = use_signal(|| None::<(Value, Value)>);
    let revert = form.clone();
    let at_defaults = *current.read() == descriptor.defaults;
    use_effect(use_reactive!(|at_defaults| {
        if !at_defaults {
            before_reset.set(None);
        }
    }));
    if let Err(message) = &*snapshot.read() {
        return error(&Diagnostic::error("", "form.read", message));
    }
    rsx! {
        div { class:"parameter-form grid gap-3", "data-model":descriptor.identity.id.clone(),
            if let Some(issue) = failure().or(reporting_error()) { {error(&issue)} }
            div { class:"flex flex-wrap gap-2 justify-end items-center",
                if !presets.is_empty() {
                    NativeSelect::<usize> {
                        class:"flex-1 basis-32", aria_label:"Preset",placeholder:if at_defaults{"Preset"}else{"Custom"},
                        options,
                        value:Some(preset_value), binding:preset_binding,
                        on_change:move |next:Option<usize>| if let Some(i)=next
                            && let Some(preset) = choices.descriptor().presets.get(i)
                            && preset.values!=*current.peek(){
                                before_reset.set(None);
                                before_preset.set(Some((current.peek().clone(),preset.values.clone())));
                                replace(&switch,preset.values.clone(),failure);
                        }
                    }
                }
                if before_preset.read().as_ref().is_some_and(|(_,v)|v==&*current.read()){
                    Button{r#type:"button",onclick:move |_|{
                        if let Some((prev,_))=before_preset.take(){replace(&revert,prev,failure);}
                    },"Undo preset"}
                }
                if at_defaults && before_reset.read().is_some(){
                    Button { r#type:"button", onclick:move |_| {
                        if let Some(previous)=before_reset.take(){
                            replace(&restore,previous,failure);
                        }
                    }, "Undo reset" }
                }
                Button { r#type:"button", onclick:move |_| {
                    before_preset.set(None);
                    if !at_defaults {before_reset.set(Some(current.peek().clone()));}
                    replace(&form, reset.descriptor().defaults.clone(),failure);
                }, "{reset_label}" }
            }
            if model.0.advanced {
                details { ontoggle:move |_| advanced.toggle(), summary {class:"cursor-pointer text-sm", "Advanced"} }
            }
            SchemaForm { form:bound, on_submit:move |_| {} }
        }
    }
}

#[test]
fn validate_paths_and_deduplicate_findings() {
    let schema = json!({"type":"object","properties":{"a/b~c":{"type":"number"}}});
    let issue = Diagnostic::warning("/a~1b~0c", "warning", "Check value.");
    assert_eq!(findings(&schema, &[issue.clone(), issue]).unwrap().len(), 1);
    for path in ["a", "/other", "/a~2b"] {
        let bad = Diagnostic::error(path, "invalid", "Bad path.");
        assert_eq!(findings(&schema, &[bad]).unwrap_err().code, "form.pointer");
    }
    let draft = Draft {
        id: DraftId(1),
        values: json!({}),
        blocked: vec![("/a~1b~0c".into(), "1e".into())],
        validity: Validity::Blocked,
    };
    assert_eq!(draft.projected(), json!({"a/b~c":"1e"}));
    assert_eq!(draft.values, json!({}));
}

#[test]
fn schemaform_resolves_local_references_in_an_extension_schema() {
    // The catalog normally inlines subschemas. Exercise the public compiler's
    // reference handling independently, without changing headless limits.
    let mut spec = cad_documents::assembly::components().remove(0);
    spec.schema = json!({
        "$schema":"https://json-schema.org/draft/2020-12/schema",
        "type":"object", "required":["position"],
        "properties":{"position":{"$ref":"#/$defs/position"}},
        "$defs":{"position":{
            "type":"object","required":["x"],
            "properties":{"x":{"type":"number","minimum":0}}
        }}
    });
    let model = FormModel::new((&spec).into()).unwrap();
    let def = &model.0.definition;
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
    for spec in cad_documents::catalog()
        .into_iter()
        // Assembly and Solid part never mount a schema-generated editor.
        .filter(|s| s.id != cad_documents::assembly::Document::ID && s.id != "solid-part")
        .chain(cad_documents::assembly::components())
    {
        let model = FormModel::new((&spec).into()).unwrap_or_else(|e| panic!("{}: {e:?}", spec.id));
        let definition = &model.0.definition;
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
