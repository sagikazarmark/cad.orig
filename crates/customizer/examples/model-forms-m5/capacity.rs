//! One-shot sizing for the reviewed square bin, revision 1.
use super::{Entry, Preview};
use dioxus::prelude::*;
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq)]
enum Adjust {
    Height,
    Width,
}

impl Adjust {
    fn key(self) -> &'static str {
        match self {
            Self::Height => "height",
            Self::Width => "side",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Height => "height",
            Self::Width => "width",
        }
    }
}

// Up to three decimal places in mL give a whole number of cubic millimetres.
fn target(text: &str) -> Option<u32> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty()
        || fraction.len() > 3
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    format!("{whole}{fraction:0<3}").parse().ok()
}

fn ml(mm3: f64) -> String {
    let text = format!("{:.6}", mm3 / 1000.);
    format!("{} mL", text.trim_end_matches('0').trim_end_matches('.'))
}

// Throughout the bin's allowed range, inside width and height are positive.
// Increasing either increases capacity. Search one 0.001 mm grid at a time
// using the full projection, without submitting speculative compiler jobs.
fn proposal(
    entry: &Entry,
    preview: &Preview,
    adjust: Adjust,
    text: &str,
) -> Result<(Value, String), String> {
    let key = adjust.key();
    let field = &entry.model.descriptor().schema["properties"][key];
    let bound = |key: &str| field[key].as_f64().ok_or("Missing bin dimension limit.");
    let mut low = (bound("minimum")? * 1000.).ceil() as u32;
    let mut high = (bound("maximum")? * 1000.).floor() as u32;
    let mut values = preview.values.clone();
    let mut at = |microns: u32| {
        values[key] = if microns.is_multiple_of(1000) {
            json!(microns / 1000)
        } else {
            json!(f64::from(microns) / 1000.)
        };
        entry.capacity(&values).ok_or("Missing bin capacity.")
    };
    let max = at(high)?.floor();
    let Some(goal) = target(text) else {
        return Err("Enter mL with up to three decimal places.".into());
    };
    if goal < 10_000 || f64::from(goal) > max {
        let fixed = match adjust {
            Adjust::Height => "width",
            Adjust::Width => "height",
        };
        return Err(format!(
            "Enter 10 to {} for this {fixed} and wall thickness.",
            ml(max)
        ));
    }
    while low < high {
        let mid = low.midpoint(high);
        if at(mid)? >= f64::from(goal) {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    let capacity = ml(at(low)?);
    let hint = format!("Outside {}: {} mm · {capacity}", adjust.name(), values[key]);
    Ok((values, hint))
}

#[component]
pub(super) fn Sizing(
    entry: Entry,
    current: Option<Preview>,
    onapply: EventHandler<Value>,
) -> Element {
    let mut input = use_signal(String::new);
    let mut adjust = use_signal(|| Adjust::Height);
    let name = adjust().name();
    let text = input();
    let mut next = None;
    let mut invalid = false;
    let hint = match &current {
        None => "Sizing needs a current preview.".into(),
        Some(_) if text.trim().is_empty() => {
            format!("Change only the outside {name}, in 0.001 mm steps.")
        }
        Some(preview) => match proposal(&entry, preview, adjust(), text.trim()) {
            Err(message) => {
                invalid = true;
                message
            }
            Ok((values, hint)) if super::history::same_values(&preview.values, &values) => {
                format!("Already set. {hint}")
            }
            Ok((values, hint)) => {
                next = Some(values);
                hint
            }
        },
    };
    let disabled = next.is_none();
    rsx! {
        form { class:"mt-4 border-t border-base-300 pt-3", aria_label:"Size by capacity",
            onsubmit:move |event| {
                event.prevent_default();
                if let Some(values) = next.clone() { onapply.call(values); }
            },
            div {class:"mb-2 flex flex-wrap items-center gap-x-4", role:"radiogroup", aria_labelledby:"capacity-adjust",
                span {id:"capacity-adjust","Adjust"}
                for (choice,label) in [(Adjust::Height,"Height"),(Adjust::Width,"Width")] {
                    label {class:"flex min-h-11 cursor-pointer items-center gap-2",
                        input {r#type:"radio",name:"capacity-axis",value:choice.key(),
                            class:"size-4 accent-primary", disabled:current.is_none(),
                            checked:adjust()==choice, onchange:move |_|adjust.set(choice)}
                        "{label}"
                    }
                }
            }
            label { r#for:"capacity-target", "Minimum capacity (mL)" }
            div {class:"mt-2 flex gap-2",
                input {id:"capacity-target", class:"input input-sm min-w-0 flex-1 tabular-nums",
                    r#type:"text", inputmode:"decimal", maxlength:16, autocomplete:"off",
                    disabled:current.is_none(), aria_describedby:"capacity-hint", aria_invalid:"{invalid}",
                    value:"{input}", oninput:move |e|input.set(e.value())}
                button {class:"btn btn-sm", r#type:"submit", disabled, "Set {name}"}
            }
            p {id:"capacity-hint", role:"status", class:"mt-2 text-xs text-balance tabular-nums wrap-anywhere",
                class:if invalid {"text-error"} else {"text-base-content/80"}, "{hint}"}
        }
    }
}
