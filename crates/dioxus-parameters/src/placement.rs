//! Fixed, typed occurrence editor. Dioform owns the draft and submit gate.
use daisy::components::{
    button::{Button, ButtonColor, ButtonSize},
    input::{InputField, InputSize},
};
use dioform::{
    ErrorVisibilityPolicy, FieldPath, Form, FormConfig, FormHandle, ValidationMode,
    use_form_handle, use_number_with,
};
use dioxus::prelude::*;

/// Translation in millimetres and rotation about Z in degrees.
#[derive(Clone, PartialEq, Debug, Default, Form)]
pub struct Placement {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub rotation: f64,
}

fn editor(value: Placement) -> FormHandle<Placement> {
    let fields = Placement::fields();
    let mut config = FormConfig::new(value)
        .id_namespace("placement")
        .validation_mode(ValidationMode::on_change())
        .error_visibility_policy(ErrorVisibilityPolicy::Always)
        .field_validator(fields.name(), "placement.name")
        .check(|name, _| {
            if name.chars().any(char::is_control) {
                vec!["Remove control characters.".to_owned()]
            } else if !(1..=64).contains(&name.trim().chars().count()) {
                vec!["Enter a name of 1–64 characters.".to_owned()]
            } else {
                vec![]
            }
        });
    for (field, limit) in [
        (fields.x(), 1000.0),
        (fields.y(), 1000.0),
        (fields.z(), 1000.0),
        (fields.rotation(), 360.0),
    ] {
        config = config
            .field_validator(field, "placement.range")
            .check(move |v, _| {
                if v.is_finite() && v.abs() <= limit {
                    vec![]
                } else {
                    vec![format!("Enter a value from −{limit} to {limit}.")]
                }
            });
    }
    let form = FormHandle::from_config(config);
    form.validate_initialization();
    form
}

fn parse_number(raw: &str) -> Result<f64, &'static str> {
    // Rust accepts "1." as 1, but the next keystroke may be a fractional digit.
    let text = raw.trim();
    if text.ends_with('.') {
        return Err("Finish the decimal.");
    }
    text.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or("Enter a finite number.")
}

type Axis = FieldPath<Placement, f64>;

#[component]
fn Quantity(form: FormHandle<Placement>, path: Axis, label: String) -> Element {
    let binding = use_number_with(&form, path, parse_number, f64::to_string).format_on_focus_exit();
    rsx! {
        InputField {
            context: binding,
            label,
            size: InputSize::Sm,
            class: "w-full min-w-0 tabular-nums",
            r#type: "text",
            inputmode: "decimal",
            required: true,
        }
    }
}

/// Key this component by occurrence and accepted revision. Clear the host's
/// dirty flag when replacing the editor. No callback fires during mounting.
#[component]
pub fn PlacementForm(
    value: Placement,
    onapply: EventHandler<Placement>,
    ondirty: EventHandler<bool>,
) -> Element {
    let form = use_form_handle(move || editor(value));
    let fields = Placement::fields();
    let mut dirty = use_signal(|| false);
    let mut report = move |changed| {
        if *dirty.peek() != changed {
            dirty.set(changed);
            ondirty.call(changed);
        }
    };
    let input = form.clone();
    let apply = form.clone();
    let cancel = form.clone();
    let mut discard = move || {
        cancel.reset();
        cancel.validate_initialization();
        report(false);
    };
    let mut escape = discard.clone();
    rsx! {
        form {
            aria_label: "Placement",
            class: "grid min-w-0 gap-3 text-sm",
            novalidate: true,
            oninput: move |_| {
                // InputField has already written via its dioxus-field binding.
                report(input.is_dirty() || !input.parse_errors().is_empty());
            },
            onkeydown: move |event| {
                if event.key() == Key::Escape && !event.is_composing() {
                    event.prevent_default();
                    event.stop_propagation();
                    escape();
                }
            },
            onsubmit: move |event| {
                event.prevent_default();
                event.stop_propagation();
                if let Some(snapshot) = apply.begin_submission().into_started() {
                    let mut next = snapshot.into_value();
                    next.name = next.name.trim().to_owned();
                    apply.finish_submission_success();
                    apply.reinitialize(next.clone());
                    onapply.call(next);
                    report(false);
                }
            },
            InputField {
                context: form.text(fields.name()),
                label: "Name",
                size: InputSize::Sm,
                class: "w-full min-w-0",
                required: true,
                autocomplete: "off",
            }
            div { class: "grid min-w-0 grid-cols-2 gap-3",
                for (path, label) in [
                    (fields.x(), "X (mm)"),
                    (fields.y(), "Y (mm)"),
                    (fields.z(), "Z (mm)"),
                    (fields.rotation(), "Z rotation (°)"),
                ] {
                    Quantity { form: form.clone(), path, label }
                }
            }
            div { class: "flex flex-wrap justify-end gap-2",
                Button { r#type: "button", size: ButtonSize::Sm, onclick: move |_| discard(), "Cancel" }
                Button {
                    r#type: "submit",
                    size: ButtonSize::Sm,
                    color: ButtonColor::Primary,
                    disabled: !form.can_submit() || !dirty(),
                    "Apply"
                }
            }
        }
    }
}

/// Standalone demonstration, independent of the CAD worker.
#[component]
pub fn PlacementDemo() -> Element {
    let mut applied = use_signal(|| Placement {
        name: "Spacer".into(),
        ..Default::default()
    });
    let mut dirty = use_signal(|| false);
    let value = applied();
    rsx! {
        section { class: "grid min-w-0 gap-4", aria_label: "Placement demo",
            h2 { class: "text-lg font-semibold", "Component placement" }
            PlacementForm {
                value: value.clone(),
                onapply: move |next| applied.set(next),
                ondirty: move |changed| dirty.set(changed),
            }
            div { class: "grid min-w-0 gap-1 rounded-box bg-base-200 p-3 text-sm",
                div { class: "flex flex-wrap justify-between gap-1 font-medium",
                    "Applied placement"
                    if dirty() { span { class: "text-xs", "Unapplied edits" } }
                }
                output {
                    class: "wrap-anywhere tabular-nums",
                    aria_label: "Applied placement",
                    "data-dirty": "{dirty}",
                    "{value.name} · ({value.x}, {value.y}, {value.z}) mm · {value.rotation}° about Z"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioform::SubmitBlocker;

    fn sample() -> Placement {
        Placement {
            name: "Spacer".into(),
            ..Default::default()
        }
    }

    #[test]
    fn parsed_drafts_block_submission_without_changing_the_typed_value() {
        let form = editor(sample());
        let x = form.number_with(Placement::fields().x(), parse_number, f64::to_string);
        for raw in ["", "-", "1.", "1e", "inf", "NaN", "1e999"] {
            x.on_input(raw);
            assert_eq!(x.value(), raw);
            assert!(!form.is_dirty());
            assert!(!form.can_submit());
            assert_eq!(
                form.begin_submission().blocker(),
                Some(SubmitBlocker::ParseErrors)
            );
        }
        x.on_input("1.05");
        let submitted = form.begin_submission().into_started().unwrap();
        assert_eq!(submitted.value().x, 1.05);
        form.finish_submission_success();
        form.reinitialize(submitted.into_value());
        x.on_input("-");
        form.reset();
        assert_eq!(x.value(), "1.05");
        assert!(form.can_submit());
    }

    #[test]
    fn placement_validates_each_field_including_initial_values() {
        let fields = Placement::fields();
        let form = editor(Placement::default());
        assert!(!form.can_submit());
        let name = form.text(fields.name());
        for raw in ["   ", "\tSpacer", "A\u{007f}B", &"é".repeat(65)] {
            name.on_input(raw);
            assert!(!form.can_submit());
        }
        name.on_input(format!("  {}  ", "é".repeat(64)));
        assert!(form.can_submit());

        for (path, limit) in [
            (fields.x(), 1000.0),
            (fields.y(), 1000.0),
            (fields.z(), 1000.0),
            (fields.rotation(), 360.0),
        ] {
            for value in [limit + 0.001, -limit - 0.001, f64::INFINITY, f64::NAN] {
                form.set_user_field(path.clone(), value);
                assert!(!form.can_submit());
                assert!(form.begin_submission().is_blocked());
            }
            for value in [limit, -limit] {
                form.set_user_field(path.clone(), value);
                assert!(form.can_submit());
            }
        }
    }

    #[test]
    fn focused_decimal_does_not_survive_replacement() {
        let form = editor(sample());
        let x = form
            .number_with(Placement::fields().x(), parse_number, f64::to_string)
            .format_on_focus_exit();
        for raw in ["-1.", "-1.0", "-1.05", "-1.050"] {
            x.on_input(raw);
            assert_eq!(x.value(), raw);
        }
        x.on_commit();
        assert_eq!(x.value(), "-1.050");
        x.on_focus_exit();
        assert_eq!(x.value(), "-1.05");
        x.on_input("-1.0500");
        x.set_value(-1.05);
        assert_eq!(x.value(), "-1.05");
        x.on_input("-");
        x.on_focus_exit();
        assert_eq!(x.value(), "-");
        form.reset();
        assert_eq!(x.value(), "0");
    }

    #[test]
    fn dioform_number_spelling_and_submit_preflight() {
        let form = editor(sample());
        let number = form.number(Placement::fields().x());
        number.on_input("1.");
        assert_eq!(number.value(), "1");
        number.on_input("1.0");
        assert_eq!(number.value(), "1");
        number.on_input("-");
        assert!(form.validate_for_submit());
        assert!(!form.can_submit());
        assert!(form.begin_submission().is_blocked());
    }
}
