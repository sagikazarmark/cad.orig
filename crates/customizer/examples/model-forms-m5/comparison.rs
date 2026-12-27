//! One checked preview per pin, sharing its scene with history when restored.
use super::{Entry, Geometry, Preview, configuration, history};
use dioxus::prelude::*;
use serde_json::Value;

struct Pin {
    source: Source,
    preview: Preview,
}

enum Source {
    Current,
    File(String),
    Variation(String),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Pins {
    reference: Signal<Option<Pin>>,
    overlay: Signal<bool>,
    notice: Signal<Option<(u64, String)>>,
    ticket: Signal<u64>,
}

pub(super) fn use_pins(ticket: Signal<u64>) -> Pins {
    Pins {
        reference: use_signal(|| None),
        overlay: use_signal(|| false),
        notice: use_signal(|| None),
        ticket,
    }
}

impl Pins {
    pub fn ghost(self, current: bool) -> Option<Geometry> {
        if !current || !(self.overlay)() {
            return None;
        }
        self.reference
            .read()
            .as_ref()
            .map(|p| p.preview.mesh.clone())
    }

    // A manual pin supersedes a pending comparison, but must not cancel an
    // unrelated Open JSON request or hide its feedback.
    fn set(mut self, value: Option<Pin>) {
        if self
            .notice
            .peek()
            .as_ref()
            .is_some_and(|(id, _)| *id == *self.ticket.peek())
        {
            self.ticket += 1;
        }
        self.notice.set(None);
        if value.is_none() {
            self.overlay.set(false);
        }
        self.reference.set(value);
    }

    pub fn toggle_variation(self, name: String, preview: Preview) {
        if self.is_pinned(&name, &preview) {
            self.set(None);
        } else {
            self.set(Some(Pin {
                source: Source::Variation(name),
                preview,
            }));
        }
    }

    pub fn is_pinned(self, name: &str, preview: &Preview) -> bool {
        self.reference.read().as_ref().is_some_and(|pin| {
            matches!(&pin.source, Source::Variation(n) if n == name)
                && history::same_values(&pin.preview.values, &preview.values)
        })
    }
}

impl Preview {
    fn measures(&self, current: &Self) -> [(&'static str, f64, f64); 4] {
        let size = self.size();
        let [x, y, z] = current.size();
        [
            ("X (mm)", size[0].into(), x.into()),
            ("Y (mm)", size[1].into(), y.into()),
            ("Z (mm)", size[2].into(), z.into()),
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

fn differences(entry: &Entry, base: &Preview, current: &Preview) -> Element {
    let descriptor = entry.model.descriptor();
    let mut changes = descriptor
        .field_order
        .iter()
        .filter_map(|key| {
            let field = &descriptor.schema["properties"][key];
            let before = display(&base.values[key], field);
            let after = display(&current.values[key], field);
            (before != after).then(|| (field["title"].as_str().unwrap_or(key), before, after))
        })
        .collect::<Vec<_>>();
    for (d, (before, after)) in entry.derived.iter().zip(
        entry
            .dimensions(base)
            .into_iter()
            .zip(entry.dimensions(current)),
    ) {
        if before != after {
            changes.push((d.label.as_str(), before, after));
        }
    }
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
pub(super) fn Comparison(
    entry: Entry,
    current: Option<Preview>,
    onrestore: EventHandler<Preview>,
    mut frames: Signal<u32>,
    pins: Pins,
    mut open_feedback: Signal<String>,
) -> Element {
    let Pins {
        mut reference,
        mut overlay,
        mut notice,
        mut ticket,
    } = pins;
    // Both file pickers use the editor's ticket. A later selection, edit or
    // history step supersedes the read and its message, but keeps the old pin.
    let message = notice().filter(|(request, _)| *request == ticket());
    let pinned = reference.read();
    let comparison = match (&*pinned, &current) {
        (Some(base), Some(now)) => differences(&entry, &base.preview, now),
        (Some(_), None) => rsx! {
            p { class:"mt-3 text-xs", "Comparison paused until the preview is current." }
        },
        (None, _) => rsx! {},
    };
    let can_restore = pinned
        .as_ref()
        .zip(current.as_ref())
        .is_some_and(|(pin, now)| !history::same_values(&pin.preview.values, &now.values));
    let files = entry.definition.is_some();
    let disabled = current.is_none();
    let compare = move |e: FormEvent| {
        let Some(file) = e.files().into_iter().next() else {
            return;
        };
        if disabled || !files {
            return;
        }
        ticket += 1;
        let request = *ticket.peek();
        frames += 1;
        let revision = *frames.peek();
        open_feedback.set(String::new());
        notice.set(Some((request, "Checking comparison…".into())));
        let entry = entry.clone();
        let filename = file.name();
        spawn(async move {
            // Restrict resolution to this definition before invoking µcad.
            let result = configuration::open(file, &[entry], ticket, request, revision).await;
            if request != *ticket.peek() {
                return;
            }
            match result {
                Ok((_, preview)) => {
                    reference.set(Some(Pin {
                        source: Source::File(filename),
                        preview,
                    }));
                    notice.set(None);
                }
                Err(error) => notice.set(Some((request, format!("Could not compare. {error}")))),
            }
        });
    };
    rsx! {
        section { class:"mt-4", aria_label:"Compare previews",
            div { class:"flex flex-wrap gap-2 [&_.btn]:px-2",
                if pinned.is_some() {
                    button { class:"btn btn-sm", disabled:!can_restore,
                        title:"Apply the pinned parameters as one undoable edit",
                        onclick:move |_| if can_restore && let Some(pin)=reference.peek().as_ref() {
                            onrestore.call(pin.preview.clone());
                        },
                        "Restore pin"
                    }
                }
                button { class:"btn btn-sm", disabled,
                    onclick:move |_| if let Some(preview)=current.clone() {
                        pins.set(Some(Pin { source:Source::Current, preview }));
                    },
                    if pinned.is_some() {"Update pin"} else {"Pin for comparison"}
                }
                if files {
                    configuration::Picker { id:"compare-config", label:"Compare JSON",
                        description:"Compare JSON with the current preview", ticket:ticket(), disabled, onchange:compare }
                }
                if pinned.is_some() {
                    button { class:"btn btn-sm btn-ghost", onclick:move |_|pins.set(None), "Clear pin" }
                }
            }
            div { role:"status", class:"text-xs wrap-anywhere",
                if let Some((_, text))=message {
                    p { id:"compare-message", class:"mt-3", "{text}" }
                }
                if let Some(Source::File(name))=pinned.as_ref().map(|p|&p.source) {
                    p { class:"mt-3", "Pinned: " bdi { id:"pinned-file", "{name}" } }
                }
                if let Some(Source::Variation(name))=pinned.as_ref().map(|p|&p.source) {
                    p { class:"mt-3", "Pinned variation: " bdi { id:"pinned-variation", "{name}" } }
                }
            }
            if pinned.is_some() {
                label { class:"mt-2 flex min-h-9 items-center gap-2 text-sm pointer-coarse:min-h-11",
                    title:"Show the pin’s feature edges through the current solid in every view",
                    input { r#type:"checkbox", class:"size-4", checked:overlay(), disabled,
                        onchange:move |e|overlay.set(e.checked()) }
                    "Overlay pinned edges"
                }
            }
            {comparison}
        }
    }
}
