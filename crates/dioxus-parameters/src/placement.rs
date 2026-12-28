//! Typed occurrence editors. Dioform owns the drafts and submit gates.
use daisy::components::{
    button::{Button, ButtonColor, ButtonSize},
    input::{InputField, InputSize},
    label::{Label, LabelAppearance},
    native_select::{NativeSelect, NativeSelectOption, NativeSelectSize},
};
use dioform::{
    ErrorVisibilityPolicy, FieldPath, Form, FormConfig, FormHandle, ValidationMode,
    use_form_handle, use_number_with,
};
use dioxus::prelude::*;
use dioxus_field::{Binding, FieldContext};

/// Translation in millimetres and extrinsic XYZ rotations in degrees.
#[derive(Clone, PartialEq, Debug, Default, Form)]
pub struct Placement {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub rotation_x: f64,
    pub rotation_y: f64,
    /// Rotation about Z, retaining the original field name.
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
        (fields.rotation_x(), 360.0),
        (fields.rotation_y(), 360.0),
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
    let meta = binding.meta();
    let text = use_hook(|| Binding::<String>::from(binding));
    rsx! {
        InputField {
            context: FieldContext::new(text).with_meta(meta),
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
/// Return false from `onapply` to retain the draft and its prior reset value.
#[component]
pub fn PlacementForm(
    value: Placement,
    onapply: Callback<Placement, bool>,
    ondirty: EventHandler<bool>,
    #[props(default)] frame_only: bool,
) -> Element {
    let form = use_form_handle(move || editor(value));
    let fields = Placement::fields();
    // The form is keyed by occurrence and epoch. Its handles survive a
    // rerender, while validation metadata must still update on every edit.
    let name = form.text(fields.name());
    let meta = name.meta();
    let text = use_hook(|| Binding::<String>::from(name));
    let mut dirty = use_signal(|| false);
    let mut report = move |changed| {
        // A second keystroke supersedes consent to discard an earlier
        // draft, even when both inputs are dirty.
        if changed || *dirty.peek() {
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
                    if onapply.call(next.clone()) {
                        apply.finish_submission_success();
                        apply.reinitialize(next);
                        report(false);
                    } else {
                        apply.finish_submission();
                    }
                }
            },
            if !frame_only {InputField {
                context: FieldContext::new(text).with_meta(meta),
                label: "Name",
                size: InputSize::Sm,
                class: "w-full min-w-0",
                required: true,
                autocomplete: "off",
            }}
            div { class: "grid min-w-0 grid-cols-2 gap-3",
                for (path, label) in [
                    (fields.x(), "X (mm)"),
                    (fields.y(), "Y (mm)"),
                    (fields.z(), "Z (mm)"),
                    (fields.rotation_x(), "X rotation (°)"),
                    (fields.rotation_y(), "Y rotation (°)"),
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

/// A proposed alignment. The host resolves the anchors and owns confirmation.
#[derive(Clone, PartialEq, Debug, Default, Form)]
pub struct AttachmentChoice {
    pub parent: String,
    pub parent_anchor: String,
    pub child_anchor: String,
}

type Target = (String, String, Vec<String>);

// NativeSelect reserves the empty string and requires unique form values.
fn clean_options(children: &mut Vec<String>, targets: &mut Vec<Target>) {
    fn clean(anchors: &mut Vec<String>) {
        let mut seen = std::collections::HashSet::new();
        anchors.retain(|name| !name.is_empty() && seen.insert(name.clone()));
    }
    clean(children);
    let mut ids = std::collections::HashSet::new();
    targets.retain_mut(|(id, _, anchors)| {
        clean(anchors);
        !id.is_empty() && !anchors.is_empty() && ids.insert(id.clone())
    });
}

fn anchors_for<'a>(targets: &'a [Target], parent: &str) -> &'a [String] {
    targets
        .iter()
        .find(|(id, _, _)| id == parent)
        .map_or(&[], |(_, _, anchors)| anchors.as_slice())
}

// NativeSelect has already written the parent. Reset even when both parents
// have an anchor with the same name.
fn reset_parent_anchor(form: &FormHandle<AttachmentChoice>, targets: &[Target]) {
    let fields = AttachmentChoice::fields();
    let parent = form.field_value(fields.parent());
    let first = anchors_for(targets, &parent)
        .first()
        .cloned()
        .unwrap_or_default();
    form.set_field(fields.parent_anchor(), first);
}

impl AttachmentChoice {
    fn reconcile(&mut self, children: &[String], targets: &[Target]) {
        if !children.contains(&self.child_anchor) {
            self.child_anchor = children.first().cloned().unwrap_or_default();
        }
        if anchors_for(targets, &self.parent).is_empty() {
            self.parent = targets.first().map(|t| t.0.clone()).unwrap_or_default();
            self.parent_anchor.clear();
        }
        let anchors = anchors_for(targets, &self.parent);
        if !anchors.contains(&self.parent_anchor) {
            self.parent_anchor = anchors.first().cloned().unwrap_or_default();
        }
    }

    fn available(&self, children: &[String], targets: &[Target]) -> bool {
        children.contains(&self.child_anchor)
            && anchors_for(targets, &self.parent).contains(&self.parent_anchor)
    }
}

/// The version and producer digest remain in the bound value.
pub fn anchor_label(key: &str) -> &str {
    match key
        .strip_prefix("part:v2:")
        .and_then(|s| s.split(':').next())
        .unwrap_or(key)
    {
        "bottom_center" => "Bottom center",
        "top_center" => "Top center",
        "left_hole" => "Left hole",
        "right_hole" => "Right hole",
        "center" => "Center",
        other => other,
    }
}

fn anchor_options(anchors: &[String]) -> Vec<NativeSelectOption<String>> {
    anchors
        .iter()
        .map(|name| NativeSelectOption::new(name.clone(), anchor_label(name)).form_value(name))
        .collect()
}

/// Pick anchors for a preview. Each target is a parent ID, display name and
/// list of anchor names. Parents without anchors cannot be attachment targets.
#[component]
pub fn AttachmentForm(
    mut children_anchors: Vec<String>,
    mut targets: Vec<(String, String, Vec<String>)>,
    onpreview: EventHandler<AttachmentChoice>,
    oncancel: EventHandler<()>,
) -> Element {
    clean_options(&mut children_anchors, &mut targets);
    let mut initial = AttachmentChoice::default();
    initial.reconcile(&children_anchors, &targets);
    let form = use_form_handle(move || FormHandle::new(initial));
    let refresh = form.clone();
    use_effect(use_reactive(
        (&children_anchors, &targets),
        move |(children, targets)| {
            let current = refresh.snapshot();
            let mut next = current.clone();
            next.reconcile(&children, &targets);
            if next != current {
                refresh.reinitialize(next);
            }
        },
    ));

    let fields = AttachmentChoice::fields();
    let choice = form.snapshot();
    let ready = choice.available(&children_anchors, &targets);
    let binding = |path| Binding::<Option<String>>::from(form.select(path));
    let child = use_hook(|| binding(fields.child_anchor()));
    let parent = use_hook(|| binding(fields.parent()));
    let anchor = use_hook(|| binding(fields.parent_anchor()));
    let children = anchor_options(&children_anchors);
    let parents: Vec<_> = targets
        .iter()
        .map(|(id, name, _)| NativeSelectOption::new(id.clone(), name).form_value(id))
        .collect();
    let anchors = anchor_options(anchors_for(&targets, &choice.parent));
    let switch = form.clone();
    let choices = targets.clone();
    let preview = form.clone();
    rsx! {
        form {
            aria_label: "Attachment",
            class: "grid min-w-0 gap-3 text-sm",
            onkeydown: move |event| {
                if event.key() == Key::Escape && !event.is_composing() {
                    event.prevent_default();
                    event.stop_propagation();
                    oncancel.call(());
                }
            },
            onsubmit: move |event| {
                event.prevent_default();
                event.stop_propagation();
                if preview.snapshot().available(&children_anchors, &targets)
                    && let Some(snapshot) = preview.begin_submission().into_started()
                {
                    preview.finish_submission_success();
                    onpreview.call(snapshot.into_value());
                }
            },
            div { class: "grid min-w-0 gap-1",
                Label { html_for: "child-anchor", appearance: LabelAppearance::None, "Child anchor" }
                NativeSelect::<String> {
                    id: "child-anchor", name: "child_anchor", size: NativeSelectSize::Sm,
                    class: "w-full min-w-0", required: true, disabled: children.is_empty(),
                    options: children, binding: child,
                }
            }
            div { class: "grid min-w-0 gap-1",
                Label { html_for: "parent-instance", appearance: LabelAppearance::None, "Parent instance" }
                NativeSelect::<String> {
                    id: "parent-instance", name: "parent", size: NativeSelectSize::Sm,
                    class: "w-full min-w-0", required: true, disabled: parents.is_empty(),
                    options: parents, binding: parent,
                    on_change: move |_| reset_parent_anchor(&switch, &choices),
                }
            }
            div { class: "grid min-w-0 gap-1", key: "{choice.parent}",
                Label { html_for: "parent-anchor", appearance: LabelAppearance::None, "Parent anchor" }
                NativeSelect::<String> {
                    id: "parent-anchor", name: "parent_anchor", size: NativeSelectSize::Sm,
                    class: "w-full min-w-0", required: true, disabled: anchors.is_empty(),
                    options: anchors, binding: anchor,
                }
            }
            if !ready {
                p { role: "status", "Select a child and parent with available anchors." }
            }
            div { class: "flex flex-wrap justify-end gap-2",
                Button { r#type: "button", size: ButtonSize::Sm, onclick: move |_| oncancel.call(()), "Cancel" }
                Button {
                    r#type: "submit",
                    size: ButtonSize::Sm,
                    color: ButtonColor::Primary,
                    disabled: !ready || !form.can_submit(),
                    "Preview alignment"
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
                onapply: move |next| { applied.set(next); true },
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
                    "{value.name} · ({value.x}, {value.y}, {value.z}) mm · "
                    if value.rotation_x != 0.0 || value.rotation_y != 0.0 {
                        "{value.rotation_x}° about X · {value.rotation_y}° about Y · "
                    }
                    "{value.rotation}° about Z"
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
    fn rotation_fields_submit_independently_with_legacy_z_name() {
        let fields = Placement::fields();
        let form = editor(sample());
        for (path, name, raw) in [
            (fields.rotation_x(), "rotation_x", "-15.25"),
            (fields.rotation_y(), "rotation_y", "90"),
            (fields.rotation(), "rotation", "47"),
        ] {
            let field = form.number_with(path, parse_number, f64::to_string);
            assert_eq!(field.name(), name);
            field.on_input(raw);
        }
        let pose = form.begin_submission().into_started().unwrap().into_value();
        assert_eq!(
            [pose.rotation_x, pose.rotation_y, pose.rotation],
            [-15.25, 90.0, 47.0]
        );
    }

    #[test]
    fn attachment_labels_target_the_selects_in_keyboard_order() {
        use dioxus::dioxus_core::{AttributeValue, Mutation};

        let mut dom = VirtualDom::new(|| {
            rsx! {
                AttachmentForm {
                    children_anchors: vec!["base".into()],
                    targets: vec![("p".into(), "Plate".into(), vec!["center".into()])],
                    onpreview: |_| -> () { panic!("mount must not preview") },
                    oncancel: |_| -> () { panic!("mount must not cancel") },
                }
            }
        });
        let mutations = dom.rebuild_to_vec();
        for attr in ["id", "for"] {
            // Dioxus fills dynamic template slots from last to first.
            let values: Vec<_> = mutations
                .edits
                .iter()
                .rev()
                .filter_map(|edit| match edit {
                    Mutation::SetAttribute {
                        name,
                        value: AttributeValue::Text(value),
                        ..
                    } if *name == attr => Some(value.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(values, ["child-anchor", "parent-instance", "parent-anchor"]);
        }
    }

    #[test]
    fn switching_parent_resets_its_anchor_before_preview() {
        let children = vec!["top".into(), "base".into()];
        let targets = vec![
            (
                "a".into(),
                "Plate".into(),
                vec!["left".into(), "center".into()],
            ),
            (
                "b".into(),
                "Plate".into(),
                vec!["right".into(), "center".into()],
            ),
        ];
        let mut initial = AttachmentChoice::default();
        initial.reconcile(&children, &targets);
        assert_eq!(initial.parent, "a");
        assert_eq!(initial.parent_anchor, "left");
        assert_eq!(initial.child_anchor, "top");
        let form = FormHandle::new(initial);
        let fields = AttachmentChoice::fields();
        form.select(fields.child_anchor()).select("base".into());
        form.select(fields.parent_anchor()).select("center".into());
        for (id, anchor) in [("b", "right"), ("a", "left")] {
            form.select(fields.parent()).select(id.into());
            reset_parent_anchor(&form, &targets);
            let choice = form.begin_submission().into_started().unwrap().into_value();
            assert!(choice.available(&children, &targets));
            assert_eq!(choice.parent, id);
            assert_eq!(choice.parent_anchor, anchor);
            assert_eq!(choice.child_anchor, "base");
            form.finish_submission_success();
        }
    }

    #[test]
    fn attachment_reconciles_changed_or_unavailable_options() {
        let mut children = vec!["".into(), "top".into(), "top".into()];
        let mut targets = vec![
            ("empty".into(), "Empty".into(), vec![]),
            (
                "a".into(),
                "Plate".into(),
                vec!["left".into(), "left".into()],
            ),
        ];
        clean_options(&mut children, &mut targets);
        assert_eq!(children, ["top"]);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].2, ["left"]);
        let mut choice = AttachmentChoice::default();
        choice.reconcile(&children, &targets);
        assert!(choice.available(&children, &targets));
        targets[0].2 = vec!["right".into()];
        assert!(!choice.available(&children, &targets));
        choice.reconcile(&children, &targets);
        assert_eq!(choice.parent_anchor, "right");
        assert!(!choice.available(&[], &targets));
        assert!(!choice.available(&children, &[]));
        choice.reconcile(&[], &[]);
        assert_eq!(choice, AttachmentChoice::default());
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
            (fields.rotation_x(), 360.0),
            (fields.rotation_y(), 360.0),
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
