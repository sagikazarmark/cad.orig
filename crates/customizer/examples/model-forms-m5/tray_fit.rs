//! Fit both tray spans in one edit, keeping the accepted wall thickness.
use super::{Entry, MIN_FLOOR, Preview, bounds, millimetres, thousandths};
use crate::derived::number;
use crate::history::same_values;
use dioxus::prelude::*;
use serde_json::Value;

struct Problem {
    invalid: [bool; 2],
    message: String,
}

fn proposal(
    entry: &Entry,
    preview: &Preview,
    spans: &[String; 2],
) -> Result<(Value, String), Problem> {
    let both = |message: &str| Problem {
        invalid: [true; 2],
        message: message.into(),
    };
    let mut values = preview.values.clone();
    let fields = &entry.model.descriptor().schema["properties"];
    // Both targets are whole microns. Round the combined wall allowance
    // up once, comparing back in mm so a finer wall is never rounded down.
    let walls = 2. * values["wall"].as_f64().expect("checked tray wall");
    let nearest = (walls * 1000.).round() as u32;
    let allowance = nearest + u32::from(f64::from(nearest) / 1000. < walls);
    let mut incomplete = false;
    for (i, key) in ["width", "depth"].into_iter().enumerate() {
        let text = spans[i].trim();
        if text.is_empty() {
            incomplete = true;
            continue;
        }
        let invalid = |message| Problem {
            invalid: [i == 0, i == 1],
            message,
        };
        let (min, max) = bounds(&fields[key]).map_err(both)?;
        let limit = max
            .checked_sub(allowance)
            .ok_or_else(|| both("Check the wall thickness."))?;
        let target = thousandths(text)
            .filter(|n| *n > 0 && *n <= limit)
            .ok_or_else(|| {
                invalid(format!(
                    "Enter an inside {key} from 0.001 to {} mm with up to three decimal places.",
                    millimetres(limit)
                ))
            })?;
        values[key] = millimetres(min.max(target + allowance));
    }
    if incomplete {
        return Err(Problem {
            invalid: [false; 2],
            message: "Enter both minimums. The walls and floor stay the same thickness.".into(),
        });
    }
    let [width, depth, mut area] = entry
        .tray_floor(&values)
        .ok_or_else(|| both("Missing tray dimensions."))?;
    // Two whole-micron lengths give a whole number of square microns.
    if f64::from(allowance) / 1000. == walls {
        area = (area * 1_000_000.).round() / 1_000_000.;
    }
    if area < f64::from(MIN_FLOOR) {
        return Err(both(
            "Increase the width or depth to leave at least 600 mm² of floor space.",
        ));
    }
    let hint = format!(
        "Outside: {} × {} mm.\nInside: {} × {} mm ({} mm²).",
        values["width"],
        values["depth"],
        number(width),
        number(depth),
        number(area)
    );
    Ok((values, hint))
}

#[component]
pub(super) fn TrayFit(
    entry: Entry,
    current: Option<Preview>,
    mut spans: Signal<[String; 2]>,
    onapply: EventHandler<Value>,
) -> Element {
    let mut next = None;
    let mut invalid = [false; 2];
    let hint = match &current {
        None => "Sizing needs a current preview.".into(),
        Some(preview) => match proposal(&entry, preview, &spans.read()) {
            Err(problem) => {
                invalid = problem.invalid;
                problem.message
            }
            Ok((values, hint)) if same_values(&preview.values, &values) => {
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
        form {class:"mt-3", aria_label:"Size by inside dimensions",
            onsubmit:move |event| {
                event.prevent_default();
                if let Some(values) = next.clone() { onapply.call(values); }
            },
            fieldset {class:"min-w-0",
                legend {"Minimum inside dimensions (mm)"}
                div {class:"mt-2 grid grid-cols-2 gap-2",
                    for (i,label) in ["Width","Depth"].into_iter().enumerate() {
                        label {class:"grid min-w-0 gap-1",
                            {label}
                            input {class:"input input-sm w-full min-w-0 tabular-nums",
                                r#type:"text",inputmode:"decimal",maxlength:16,autocomplete:"off",
                                disabled:current.is_none(),aria_describedby:"size-hint",aria_invalid:"{invalid[i]}",
                                value:spans.read()[i].clone(),oninput:move |e|spans.write()[i]=e.value()}
                        }
                    }
                }
            }
            p {id:"size-hint",role:"status",class:"my-2 text-xs tabular-nums whitespace-pre-line wrap-anywhere",
                class:if invalid.contains(&true) {"text-error"} else {"text-base-content/80"}, "{hint}"}
            button {class:"btn btn-sm w-full", r#type:"submit",disabled,"Set width and depth"}
        }
    }
}
