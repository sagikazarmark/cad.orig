//! One local reference per editor. Keep the measurements, not a second scene.
use super::{FormModel, ModelDescriptor, Preview};
use dioxus::prelude::*;
use serde_json::Value;

#[derive(Clone, PartialEq)]
pub(super) struct Reference {
    size: [f32; 3],
    volume: f64,
    values: Value,
}

impl From<&Preview> for Reference {
    fn from(preview: &Preview) -> Self {
        Self {
            size: preview.size(),
            volume: preview.volume,
            values: preview.values.clone(),
        }
    }
}

impl Reference {
    fn measures(&self, current: &Self) -> [(&'static str, f64, f64); 4] {
        let [x, y, z] = current.size;
        [
            ("X (mm)", self.size[0].into(), x.into()),
            ("Y (mm)", self.size[1].into(), y.into()),
            ("Z (mm)", self.size[2].into(), z.into()),
            ("Volume (mm³)", self.volume, current.volume),
        ]
    }
}

fn change(delta: f64) -> String {
    // Hide signed zero from small differences in tessellation.
    if delta.abs() < 0.005 {
        "0.00".into()
    } else {
        format!("{delta:+.2}")
    }
}

fn display(value: &Value, schema: &Value) -> String {
    match value {
        Value::Bool(true) => "On".into(),
        Value::Bool(false) => "Off".into(),
        Value::String(option) => option.clone(),
        // Compare numeric spellings at the precision passed to µcad.
        _ => {
            let n = value.as_f64().expect("checked numeric parameter");
            let n = if n == 0. { 0. } else { n };
            match schema["x-unit"].as_str() {
                Some("mm") => format!("{n} mm"),
                Some("°") => format!("{n}°"),
                _ => n.to_string(),
            }
        }
    }
}

fn differences(descriptor: &ModelDescriptor, base: &Reference, current: &Reference) -> Element {
    let changes = descriptor
        .field_order
        .iter()
        .filter_map(|key| {
            let field = &descriptor.schema["properties"][key];
            let before = display(&base.values[key], field);
            let after = display(&current.values[key], field);
            (before != after).then(|| (field["title"].as_str().unwrap_or(key), before, after))
        })
        .collect::<Vec<_>>();
    rsx! {
        table { class:"mt-4 w-full text-right text-xs tabular-nums", aria_label:"Changes from pinned measurements",
            thead { tr { class:"border-b border-base-300",
                th { class:"text-left pb-2", scope:"col", "Measure" }
                th { class:"pb-2", scope:"col", "Pinned" }
                th { class:"pb-2", scope:"col", "Change" }
            } }
            tbody {
                for (label,old,new) in base.measures(current) {
                    tr {
                        th { class:"text-left font-normal pt-2", scope:"row", "{label}" }
                        td { class:"pt-2 pl-2", "{old:.2}" }
                        td { class:"pt-2 pl-3 font-semibold", {change(new-old)} }
                    }
                }
            }
        }
        if changes.is_empty() {
            p { class:"mt-4 text-xs","No parameter changes." }
        } else {
            h3 { class:"mt-4 text-sm font-semibold","Changed parameters" }
            dl { class:"mt-2 grid gap-2 text-xs tabular-nums wrap-anywhere",
                for (label,before,after) in changes {
                    div { class:"flex flex-wrap justify-between gap-x-2 gap-y-1 min-w-0",
                        dt { "{label}" }
                        dd { class:"font-medium", "{before} → {after}" }
                    }
                }
            }
        }
    }
}

#[component]
pub(super) fn Comparison(model: FormModel, current: Option<Reference>) -> Element {
    let mut reference = use_signal(|| None::<Reference>);
    let pinned = reference.read();
    let comparison = match (&*pinned, &current) {
        (Some(base), Some(now)) => differences(model.descriptor(), base, now),
        (Some(_), None) => rsx! {
            p { class:"mt-3 text-xs", "Comparison paused until the preview is current." }
        },
        (None, _) => rsx! {},
    };
    rsx! {
        section { class:"mt-4", aria_label:"Compare previews",
            div { class:"flex flex-wrap gap-2",
                button { class:"btn btn-sm", disabled:current.is_none(),
                    onclick:move |_| if current.is_some() { reference.set(current.clone()); },
                    if pinned.is_some() {"Update pin"} else {"Pin for comparison"}
                }
                if pinned.is_some() {
                    button { class:"btn btn-sm btn-ghost", onclick:move |_|reference.set(None), "Clear pin" }
                }
            }
            {comparison}
        }
    }
}
