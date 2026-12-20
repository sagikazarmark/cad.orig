//! Controlled Dioxus editor for the inline schemas produced by `parameters`.
//! Include [`CSS`] once in the host and feed each changed design back to
//! [`ParameterForm`], including invalid drafts.
mod schema;

use dioxus::prelude::*;
use parameters::{Design, Diagnostic, Spec};
use schema::{child, kind, label, matches_siblings, nudge, number, seed, text, unpack};
use serde_json::Value;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub const CSS: &str = include_str!("form.css");

/// A custom renderer may return `None` to use the standard control. Associate
/// its input with `id` and `described_by`; the form supplies label and messages.
#[derive(Clone, PartialEq)]
pub struct Field {
    pub path: String,
    pub id: String,
    pub label: String,
    pub described_by: String,
    pub invalid: bool,
    pub schema: Value,
    pub value: Value,
    edit: EventHandler<(String, Edit)>,
}

impl Field {
    pub fn set(&self, value: Value) {
        self.edit.call((self.path.clone(), Edit::Set(value)));
    }

    fn name(&self) -> &str {
        self.path.trim_start_matches('/')
    }
}

enum Edit {
    Set(Value),
    Add(Value),
    Remove(usize),
    Swap(usize, usize),
}

// Keep DOM identities separate from the current indices used by JSON
// pointers. In particular, reordering equal rows must not merge their keys.
#[derive(Default)]
struct Rows {
    next: usize,
    keys: HashMap<String, Vec<usize>>,
}

impl Rows {
    fn keys(&mut self, path: &str, count: usize) -> Vec<usize> {
        let keys = self.keys.entry(path.to_owned()).or_default();
        keys.resize_with(count, || {
            self.next += 1;
            self.next
        });
        keys.clone()
    }

    fn apply(&mut self, path: &str, edit: &Edit) {
        if let Some(keys) = self.keys.get_mut(path) {
            match *edit {
                Edit::Remove(i) if i < keys.len() => {
                    keys.remove(i);
                }
                Edit::Swap(i, j) if i < keys.len() && j < keys.len() => keys.swap(i, j),
                _ => {}
            }
        }
    }
}

fn update(root: &mut Value, path: &str, edit: Edit) {
    match edit {
        Edit::Set(value) => {
            if let Some(slot) = root.pointer_mut(path) {
                *slot = value;
            } else if let Some((parent, key)) = path.rsplit_once('/')
                && let Some(map) = root.pointer_mut(parent).and_then(Value::as_object_mut)
            {
                // An imported document may omit an Option entirely.
                map.insert(key.replace("~1", "/").replace("~0", "~"), value);
            }
        }
        action => {
            if let Some(list) = root.pointer_mut(path).and_then(Value::as_array_mut) {
                match action {
                    Edit::Add(value) => list.push(value),
                    Edit::Remove(i) if i < list.len() => {
                        list.remove(i);
                    }
                    Edit::Swap(i, j) if i < list.len() && j < list.len() => list.swap(i, j),
                    _ => {}
                }
            }
        }
    }
}

#[component]
pub fn ParameterForm(
    spec: Spec,
    value: Design,
    onchange: EventHandler<Design>,
    custom: Option<Callback<Field, Option<Element>>>,
) -> Element {
    let diagnostics = spec.validate(&value);
    let rows = use_hook(|| Rc::new(RefCell::new(Rows::default())));
    let identities = rows.clone();
    // Consecutive inputs can arrive before the next render. Apply them to
    // the same document until new props replace this callback's capture.
    let mut next = value.clone();
    let edit = use_callback(move |(path, action): (String, Edit)| {
        identities.borrow_mut().apply(&path, &action);
        update(&mut next.parameters, &path, action);
        onchange.call(next.clone());
    });
    let mut form = Renderer {
        scope: dioxus::dioxus_core::current_scope_id().0,
        defaults: &spec.defaults.parameters,
        remaining: diagnostics.iter().collect(),
        rows: &mut rows.borrow_mut(),
        edit,
        custom,
    };
    let fields = form.object("", &spec.schema, &value.parameters);
    let preset = spec.presets.iter().position(|(_, p)| p == &value);
    let options: Vec<_> = spec.presets.iter().map(|(name, _)| name.clone()).collect();
    rsx! {
        div { class: "parameter-form", "data-model": spec.id,
            div { class: "pf-bar",
                if !options.is_empty() {
                    select {
                        aria_label: "Preset", name: "preset",
                        onchange: move |event| {
                            if let Ok(index) = event.value().parse::<usize>()
                                && let Some((_, design)) = spec.presets.get(index)
                            {
                                onchange.call(design.clone());
                            }
                        },
                        option { value: "", disabled: true, selected: preset.is_none(),
                            if value == spec.defaults { "Choose preset" } else { "Custom" }
                        }
                        for (i, name) in options.iter().enumerate() {
                            option { value: "{i}", selected: preset == Some(i), "{name}" }
                        }
                    }
                }
                button { r#type: "button", onclick: move |_| onchange.call(spec.defaults.clone()), "Reset" }
            }
            {messages(&form.remaining)}
            {fields}
        }
    }
}

struct Renderer<'a> {
    scope: usize,
    defaults: &'a Value,
    remaining: Vec<&'a Diagnostic>,
    rows: &'a mut Rows,
    edit: EventHandler<(String, Edit)>,
    custom: Option<Callback<Field, Option<Element>>>,
}

impl Renderer<'_> {
    fn object(&mut self, path: &str, schema: &Value, value: &Value) -> Element {
        let mut basic = vec![];
        let mut advanced = vec![];
        let mut advanced_issues = 0;
        for (key, sub) in schema["properties"].as_object().into_iter().flatten() {
            let pointer = child(path, key);
            let issues = self
                .remaining
                .iter()
                .filter(|d| {
                    d.path == pointer
                        || d.path
                            .strip_prefix(&pointer)
                            .is_some_and(|s| s.starts_with('/'))
                })
                .count();
            // Never strand invalid edits behind a conditional.
            if issues == 0
                && sub
                    .get("x-visible-if")
                    .is_some_and(|c| !matches_siblings(c, value))
            {
                continue;
            }
            let field = self.field(pointer.clone(), label(key), sub, &value[key]);
            let field = if let Some(condition) = sub.get("x-disabled-if") {
                let disabled = issues == 0 && matches_siblings(condition, value);
                rsx! { fieldset { key: "{pointer}", class: "pf-conditional", disabled, {field} } }
            } else {
                field
            };
            if sub["x-advanced"] == true {
                advanced_issues += issues;
                advanced.push(field);
            } else {
                basic.push(field);
            }
        }
        rsx! {
            {basic.into_iter()}
            if !advanced.is_empty() {
                details {
                    summary {
                        "Advanced"
                        if advanced_issues == 1 { " (1 issue)" }
                        else if advanced_issues > 1 { " ({advanced_issues} issues)" }
                    }
                    {advanced.into_iter()}
                }
            }
        }
    }

    fn field(&mut self, path: String, fallback: String, schema: &Value, value: &Value) -> Element {
        let (inner, optional) = unpack(schema);
        let label = schema["title"].as_str().unwrap_or(&fallback);
        let help = schema["description"].as_str().unwrap_or_default();
        let id = format!(
            "pf{}{}",
            self.scope,
            path.replace('%', "%25").replace(' ', "%20")
        );
        let toggle_id = format!("{id}-enabled");
        let described_by = format!("{id}-help");
        let issues: Vec<_> = self.remaining.extract_if(.., |d| d.path == path).collect();
        let group = matches!(kind(inner), "array" | "object");
        let enabled = !optional || !value.is_null();
        let field = Field {
            path: path.clone(),
            id: id.clone(),
            described_by: described_by.clone(),
            label: label.into(),
            invalid: issues.iter().any(|d| !d.warning),
            schema: schema.clone(),
            value: value.clone(),
            edit: self.edit,
        };
        let toggle = if optional {
            let initial = self
                .defaults
                .pointer(&path)
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or_else(|| seed(schema));
            let setter = field.clone();
            rsx! {
                input {
                    id: "{toggle_id}", r#type: "checkbox", checked: enabled, aria_label: "Enable {label}",
                    aria_describedby: "{described_by}",
                    onchange: move |event| setter.set(if event.checked() { initial.clone() } else { Value::Null })
                }
            }
        } else {
            rsx! {}
        };
        let control = if !enabled {
            rsx! {}
        } else if let Some(custom) = self.custom.and_then(|render| render.call(field.clone())) {
            custom
        } else {
            match kind(inner) {
                "object" => self.object(&path, inner, value),
                "array" => self.list(&path, label, inner, value),
                "number" | "integer" => rsx! { Numeric { field } },
                "boolean" => rsx! {
                    input {
                        id: "{id}", name: "{field.name()}", r#type: "checkbox",
                        checked: value.as_bool().unwrap_or_default(),
                        aria_describedby: "{described_by}", aria_invalid: field.invalid,
                        onchange: move |event| field.set(event.checked().into())
                    }
                },
                _ if inner["enum"].is_array() => rsx! {
                    select {
                        id: "{id}", name: "{field.name()}", aria_describedby: "{described_by}",
                        aria_invalid: field.invalid, onchange: move |event| field.set(event.value().into()),
                        for option in inner["enum"].as_array().unwrap().iter().filter_map(Value::as_str) {
                            option { value: "{option}", selected: value == option, "{option}" }
                        }
                    }
                },
                "string" => rsx! {
                    input {
                        id: "{id}", name: "{field.name()}", r#type: "text", value: "{text(value)}",
                        aria_describedby: "{described_by}", aria_invalid: field.invalid,
                        oninput: move |event| field.set(event.value().into())
                    }
                },
                _ => rsx! { span { class: "pf-error", "Unsupported field type" } },
            }
        };
        rsx! {
            div { key: "{path}", class: "pf-field", "data-path": "{path}",
                if group {
                    div { class: "pf-head",
                        if optional { label { r#for: "{toggle_id}", "{label}" } }
                        else { span { "{label}" } }
                        {toggle}
                    }
                    if enabled {
                        div { role: "group", aria_label: "{label}", class: "pf-group", {control} }
                    }
                } else {
                    div { class: "pf-row",
                        label { r#for: if enabled { id.as_str() } else { toggle_id.as_str() }, "{label}" }
                        {toggle}
                        {control}
                    }
                }
                div { id: "{described_by}", class: "pf-help",
                    if !help.is_empty() { span { "{help}" } }
                    {messages(&issues)}
                }
            }
        }
    }

    fn list(&mut self, path: &str, label: &str, schema: &Value, value: &Value) -> Element {
        let items = value.as_array().map(Vec::as_slice).unwrap_or_default();
        let min = schema["minItems"].as_u64().unwrap_or(0);
        let max = schema["maxItems"].as_u64().unwrap_or(u64::MAX);
        let edit = self.edit;
        let base = path.to_owned();
        let send = move |action| edit.call((base.clone(), action));
        let mut rows = vec![];
        let keys = self.rows.keys(path, items.len());
        for (i, item) in items.iter().enumerate() {
            let key = keys[i];
            let n = i + 1;
            let up = send.clone();
            let down = send.clone();
            let remove = send.clone();
            let field = self.field(
                format!("{path}/{i}"),
                format!("Item {n}"),
                &schema["items"],
                item,
            );
            rows.push(rsx! {
                div { key: "{key}", class: "pf-item",
                    {field}
                    div { class: "pf-actions",
                        if items.len() > 1 {
                            button { r#type: "button", disabled: i == 0, aria_label: "Move {label} {n} up",
                                onclick: move |_| up(Edit::Swap(i, i.saturating_sub(1))), "↑" }
                            button { r#type: "button", disabled: n == items.len(), aria_label: "Move {label} {n} down",
                                onclick: move |_| down(Edit::Swap(i, n)), "↓" }
                        }
                        if min != max {
                            button { r#type: "button", disabled: items.len() as u64 <= min, aria_label: "Remove {label} {n}",
                                onclick: move |_| remove(Edit::Remove(i)), "Remove" }
                        }
                    }
                }
            });
        }
        let new_item = seed(&schema["items"]);
        rsx! {
            {rows.into_iter()}
            if min != max {
                button { class: "pf-add", r#type: "button", disabled: items.len() as u64 >= max,
                    aria_label: "Add to {label}", onclick: move |_| send(Edit::Add(new_item.clone())), "+ Add item" }
            }
        }
    }
}

fn messages(issues: &[&Diagnostic]) -> Element {
    rsx! {
        for issue in issues {
            div {
                class: if issue.warning { "pf-warning" } else { "pf-error" },
                role: if issue.warning { "status" } else { "alert" },
                "data-code": "{issue.code}",
                if issue.warning { "Warning: " }
                "{issue.message}"
            }
        }
    }
}

#[component]
fn Numeric(field: Field) -> Element {
    // Keep trailing zeroes, exponent spelling and the caret while focused.
    // A changed prop from the host always wins over a stale local draft.
    let mut draft = use_signal(|| None::<(String, Value)>);
    let raw = draft
        .read()
        .as_ref()
        .filter(|(_, parsed)| parsed == &field.value)
        .map(|(raw, _)| raw.clone())
        .unwrap_or_else(|| text(&field.value));
    let (schema, _) = unpack(&field.schema);
    let integer = kind(schema) == "integer";
    let unit = field.schema["x-unit"].as_str().unwrap_or_default();
    let step = field.schema["x-step"].as_f64().unwrap_or(1.);
    let min = schema["minimum"].as_f64();
    let max = schema["maximum"].as_f64();
    let range = match (min, max) {
        (Some(a), Some(b)) => format!("{a} – {b}"),
        (Some(a), None) => format!("Min {a}"),
        (None, Some(b)) => format!("Max {b}"),
        _ => String::new(),
    };
    let slider = field.clone();
    let input = field.clone();
    let arrows = field.clone();
    rsx! {
        div { class: "pf-number",
            div { class: "pf-value",
                input {
                    r#type: "text", inputmode: if integer { "numeric" } else { "decimal" },
                    id: "{field.id}", name: "{field.name()}", value: "{raw}",
                    title: "{range} {unit}", aria_invalid: field.invalid,
                    aria_describedby: "{field.described_by} {field.id}-bounds",
                    oninput: move |event| {
                        let raw = event.value();
                        let parsed = number(raw.clone(), integer);
                        draft.set(Some((raw, parsed.clone())));
                        input.set(parsed);
                    },
                    onkeydown: move |event| {
                        let delta = match event.key() {
                            Key::ArrowUp => step,
                            Key::ArrowDown => -step,
                            _ => return,
                        };
                        event.prevent_default();
                        let (schema, _) = unpack(&arrows.schema);
                        if let Some(value) = nudge(&arrows.value, schema, delta, integer) {
                            draft.set(None);
                            arrows.set(value);
                        }
                    },
                    onblur: move |_| draft.set(None),
                }
                if !unit.is_empty() { span { "{unit}" } }
            }
            if field.schema["x-slider"] == true && min.is_some() && max.is_some() {
                input {
                    r#type: "range", aria_label: "{field.label} slider", min, max, step,
                    value: field.value.as_f64().or(min),
                    oninput: move |event| slider.set(number(event.value(), integer))
                }
            }
            span { id: "{field.id}-bounds", class: "pf-bounds",
                "{range}"
                if !unit.is_empty() { span { class: "pf-sr", " {unit}" } }
            }
        }
    }
}
