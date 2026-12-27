//! Fit two inside dimensions in one edit, keeping the accepted wall thickness.
use super::{Cavity, Entry, MIN_FLOOR, MIN_ML, Preview, bounds, millimetres, thousandths};
use crate::derived::number;
use crate::history::same_values;
use dioxus::prelude::*;
use serde_json::Value;

struct Problem {
    invalid: [bool; 2],
    message: String,
}

fn proposal(
    kind: Cavity,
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
    let wall = values["wall"].as_f64().expect("checked wall thickness");
    let mut on_grid = true;
    let mut incomplete = false;
    let [(base, _), (second, _)] = kind.axes();
    for (i, (key, count)) in kind.axes().into_iter().enumerate() {
        let text = spans[i].trim();
        if text.is_empty() {
            incomplete = true;
            continue;
        }
        let invalid = |message| Problem {
            invalid: [i == 0, i == 1],
            message,
        };
        // Round the allowance for this axis up once. A half-micron wall
        // gives a whole-micron pair of walls but a finer bin floor.
        let offset = f64::from(count) * wall;
        let nearest = (offset * 1000.).round() as u32;
        let rounded = f64::from(nearest) / 1000.;
        on_grid &= rounded == offset;
        let allowance = nearest + u32::from(rounded < offset);
        let (min, max) = bounds(&fields[key]).map_err(both)?;
        let limit = max
            .checked_sub(allowance)
            .ok_or_else(|| both("Check the wall thickness."))?;
        let label = if i == 0 { "width" } else { second };
        let target = thousandths(text)
            .filter(|n| *n > 0 && *n <= limit)
            .ok_or_else(|| {
                invalid(format!(
                    "Enter an inside {label} from 0.001 to {} mm with up to three decimal places.",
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
    let [width, other, mut result] = entry
        .cavity(&values, kind)
        .ok_or_else(|| both("Missing inside dimensions."))?;
    // Only whole-micron spans guarantee whole square or cubic microns.
    if on_grid {
        let scale = match kind {
            Cavity::Tray => 1_000_000.,
            Cavity::Bin => 1_000_000_000.,
        };
        result = (result * scale).round() / scale;
    }
    let outside = &values[base];
    let height_or_depth = &values[second];
    let width = number(width);
    let other = number(other);
    let hint = match kind {
        Cavity::Tray => {
            if result < f64::from(MIN_FLOOR) {
                return Err(both(
                    "Increase the width or depth to leave at least 600 mm² of floor space.",
                ));
            }
            format!(
                "Outside: {outside} × {height_or_depth} mm.\nInside: {width} × {other} mm ({} mm²).",
                number(result)
            )
        }
        Cavity::Bin => {
            if result < f64::from(MIN_ML * 1000) {
                return Err(both("Increase the width or height to hold at least 10 mL."));
            }
            format!(
                "Outside: {outside} × {outside} × {height_or_depth} mm.\nInside: {width} × {width} × {other} mm ({} mL).",
                number(result / 1000.)
            )
        }
    };
    Ok((values, hint))
}

#[component]
pub(super) fn InsideFit(
    kind: Cavity,
    entry: Entry,
    current: Option<Preview>,
    mut spans: Signal<[String; 2]>,
    onapply: EventHandler<Value>,
) -> Element {
    let mut next = None;
    let mut invalid = [false; 2];
    let hint = match &current {
        None => "Sizing needs a current preview.".into(),
        Some(preview) => match proposal(kind, &entry, preview, &spans.read()) {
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
    let (second, action) = match kind {
        Cavity::Tray => ("Depth", "Set width and depth"),
        Cavity::Bin => ("Height", "Set width and height"),
    };
    rsx! {
        form {class:"mt-3", aria_label:"Size by inside dimensions",
            onsubmit:move |event| {
                event.prevent_default();
                if let Some(values) = next.clone() { onapply.call(values); }
            },
            fieldset {class:"min-w-0",
                legend {"Minimum inside dimensions (mm)"}
                div {class:"mt-2 grid grid-cols-2 gap-2",
                    for (i,label) in ["Width",second].into_iter().enumerate() {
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
            button {class:"btn btn-sm w-full", r#type:"submit",disabled,{action}}
        }
    }
}
