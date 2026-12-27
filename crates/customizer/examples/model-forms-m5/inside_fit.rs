//! Fit two inside dimensions in one edit.
use super::{
    Cavity, Entry, Goal, MIN_FLOOR, MIN_ML, MIN_OPENING, Preview, bounds, millimetres, thousandths,
};
use crate::derived::number;
use crate::history::same_values;
use dioxus::prelude::*;
use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Fit {
    Container(Cavity),
    Frame,
}

struct Problem {
    invalid: [bool; 2],
    message: String,
}

fn both(message: &str) -> Problem {
    Problem {
        invalid: [true; 2],
        message: message.into(),
    }
}

fn target(
    spans: &[String; 2],
    i: usize,
    label: &str,
    min: u32,
    max: u32,
) -> Result<Option<u32>, Problem> {
    let text = spans[i].trim();
    if text.is_empty() {
        return Ok(None);
    }
    thousandths(text)
        .filter(|n| (min..=max).contains(n))
        .map(Some)
        .ok_or_else(|| Problem {
            invalid: [i == 0, i == 1],
            message: format!(
                "Enter {label} from {} to {} mm with up to three decimal places.",
                millimetres(min),
                millimetres(max)
            ),
        })
}

fn whole_microns(mm: f64) -> u32 {
    let nearest = (mm * 1000.).round() as u32;
    nearest - u32::from(f64::from(nearest) / 1000. > mm)
}

fn measure(
    entry: &Entry,
    kind: Cavity,
    values: &Value,
    on_grid: bool,
) -> Result<[f64; 3], Problem> {
    let [width, other, mut result] = entry
        .cavity(values, kind)
        .ok_or_else(|| both("Missing inside dimensions."))?;
    // Only whole-micron spans guarantee whole square or cubic microns.
    if on_grid {
        let scale = match kind {
            Cavity::Tray => 1_000_000.,
            Cavity::Bin => 1_000_000_000.,
        };
        result = (result * scale).round() / scale;
    }
    Ok([width, other, result])
}

fn span_label(kind: Cavity, i: usize) -> &'static str {
    match (i, kind) {
        (0, _) => "an inside width",
        (_, Cavity::Tray) => "an inside depth",
        (_, Cavity::Bin) => "an inside height",
    }
}

fn inside(kind: Cavity, [width, other, result]: [f64; 3]) -> String {
    let width = number(width);
    let other = number(other);
    match kind {
        Cavity::Tray => format!("{width} × {other} mm ({} mm²)", number(result)),
        Cavity::Bin => format!(
            "{width} × {width} × {other} mm ({} mL)",
            number(result / 1000.)
        ),
    }
}

fn wall(
    kind: Cavity,
    entry: &Entry,
    preview: &Preview,
    spans: &[String; 2],
) -> Result<(Value, String), Problem> {
    let mut values = preview.values.clone();
    let field = &entry.model.descriptor().schema["properties"]["wall"];
    let (min, mut max) = bounds(field).map_err(both)?;
    let mut on_grid = true;
    let mut incomplete = false;
    // Both spans put an upper bound on thickness. Count only complete
    // microns of fixed outside dimensions, preserving their full values.
    for (i, (key, count)) in kind.axes().into_iter().enumerate() {
        let outside = values[key].as_f64().expect("checked outside dimension");
        let available = whole_microns(outside);
        on_grid &= f64::from(available) / 1000. == outside;
        let count = count as u32;
        let limit = available
            .checked_sub(count * min)
            .ok_or_else(|| both("Check the outside dimensions."))?;
        if let Some(span) = target(spans, i, span_label(kind, i), 1, limit)? {
            max = max.min((available - span) / count);
        } else {
            incomplete = true;
        }
    }
    if incomplete {
        return Err(Problem {
            invalid: [false; 2],
            message: "Enter both minimums. The outside dimensions stay fixed.".into(),
        });
    }
    // As the wall and floor thicken, both usable spans and their product
    // decrease. The model minimum can limit thickness before either span.
    let (minimum, reason) = match kind {
        Cavity::Tray => (MIN_FLOOR, "The floor needs at least 600 mm²."),
        Cavity::Bin => (MIN_ML * 1000, "The bin needs at least 10 mL."),
    };
    let mut at = |microns| {
        values["wall"] = millimetres(microns);
        measure(entry, kind, &values, on_grid)
    };
    let (mut low, mut high) = (min, max);
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        if at(mid)?[2] >= f64::from(minimum) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let measured = at(low)?;
    if measured[2] < f64::from(minimum) {
        return Err(both(reason));
    }
    let mut hint = format!(
        "Wall and floor: {} mm.\nInside: {}.",
        values["wall"],
        inside(kind, measured)
    );
    if low < max {
        hint.push(' ');
        hint.push_str(reason);
    }
    Ok((values, hint))
}

fn container(
    kind: Cavity,
    entry: &Entry,
    preview: &Preview,
    spans: &[String; 2],
) -> Result<(Value, String), Problem> {
    let mut values = preview.values.clone();
    let fields = &entry.model.descriptor().schema["properties"];
    let wall = values["wall"].as_f64().expect("checked wall thickness");
    let mut on_grid = true;
    let mut incomplete = false;
    let [(base, _), (second, _)] = kind.axes();
    for (i, (key, count)) in kind.axes().into_iter().enumerate() {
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
        if let Some(span) = target(spans, i, span_label(kind, i), 1, limit)? {
            values[key] = millimetres(min.max(span + allowance));
        } else {
            incomplete = true;
        }
    }
    if incomplete {
        return Err(Problem {
            invalid: [false; 2],
            message: "Enter both minimums. The walls and floor stay the same thickness.".into(),
        });
    }
    let measured = measure(entry, kind, &values, on_grid)?;
    let outside = &values[base];
    let height_or_depth = &values[second];
    let dimensions = match kind {
        Cavity::Tray => {
            if measured[2] < f64::from(MIN_FLOOR) {
                return Err(both(
                    "Increase the width or depth to leave at least 600 mm² of floor space.",
                ));
            }
            format!("{outside} × {height_or_depth}")
        }
        Cavity::Bin => {
            if measured[2] < f64::from(MIN_ML * 1000) {
                return Err(both("Increase the width or height to hold at least 10 mL."));
            }
            format!("{outside} × {outside} × {height_or_depth}")
        }
    };
    Ok((
        values,
        format!(
            "Outside: {dimensions} mm.\nInside: {}.",
            inside(kind, measured)
        ),
    ))
}

fn frame(
    entry: &Entry,
    preview: &Preview,
    spans: &[String; 2],
) -> Result<(Value, String), Problem> {
    let fields = &entry.model.descriptor().schema["properties"];
    let (min_rim, max_rim) = bounds(&fields["rim"]).map_err(both)?;
    let (min_ledge, max_ledge) = bounds(&fields["ledge"]).map_err(both)?;
    let mut values = preview.values.clone();
    // Targets and both offsets are in whole microns. Count only complete
    // microns of the fixed outside width, retaining its exact value for
    // projection and submission.
    let outer = values["outer"].as_f64().expect("checked frame width");
    let available = whole_microns(outer);
    let smallest = MIN_OPENING * 1000;
    let largest = available
        .checked_sub(2 * min_rim)
        .filter(|&n| n >= smallest + 2 * min_ledge)
        .ok_or_else(|| both("Increase the outside width to fit the rim and ledge."))?;
    let recess = target(
        spans,
        0,
        "a recess width",
        smallest + 2 * min_ledge,
        largest,
    )?;
    let opening = target(
        spans,
        1,
        "an opening width",
        smallest,
        largest - 2 * min_ledge,
    )?;
    let (Some(recess), Some(opening)) = (recess, opening) else {
        return Err(Problem {
            invalid: [false; 2],
            message: "Enter both minimums. The outside width stays fixed.".into(),
        });
    };
    // Reserve room for the opening and two ledges before maximizing
    // the rim. Use the actual remaining space for the widest ledge.
    let required = recess.max(opening + 2 * min_ledge);
    let rim = max_rim.min((available - required) / 2);
    let ledge = max_ledge.min((available - 2 * rim - opening) / 2);
    values["rim"] = millimetres(rim);
    values["ledge"] = millimetres(ledge);
    let measured = entry
        .sizing_value(&values, Goal::RecessWidth)
        .ok_or_else(|| both("Missing frame dimensions."))?;
    let hint = format!(
        "Rim: {} mm · Ledge: {} mm\nRecess: {} mm · Opening: {} mm",
        values["rim"],
        values["ledge"],
        number(measured.value),
        number(measured.opening.expect("checked frame opening"))
    );
    Ok((values, hint))
}

#[component]
pub(super) fn InsideFit(
    kind: Fit,
    entry: Entry,
    current: Option<Preview>,
    mut spans: Signal<[String; 2]>,
    mut adjust_wall: Signal<bool>,
    onapply: EventHandler<Value>,
) -> Element {
    let mut next = None;
    let mut invalid = [false; 2];
    let proposal = |preview: &Preview| match kind {
        Fit::Container(cavity) if adjust_wall() => wall(cavity, &entry, preview, &spans.read()),
        Fit::Container(cavity) => container(cavity, &entry, preview, &spans.read()),
        Fit::Frame => frame(&entry, preview, &spans.read()),
    };
    let hint = match &current {
        None => "Sizing needs a current preview.".into(),
        Some(preview) => match proposal(preview) {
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
    let (labels, resize) = match kind {
        Fit::Container(Cavity::Tray) => (["Width", "Depth"], "Set width and depth"),
        Fit::Container(Cavity::Bin) => (["Width", "Height"], "Set width and height"),
        Fit::Frame => (["Recess", "Opening"], "Set rim and ledge"),
    };
    let action = if adjust_wall() {
        "Set thickness"
    } else {
        resize
    };
    rsx! {
        form {class:if kind == Fit::Frame {"mt-3"} else {""}, aria_label:"Size by inside dimensions",
            onsubmit:move |event| {
                event.prevent_default();
                if let Some(values) = next.clone() { onapply.call(values); }
            },
            if kind != Fit::Frame {
                div {class:"mb-2 flex flex-wrap items-center justify-between gap-x-2", role:"radiogroup", aria_labelledby:"size-adjust",
                    span {id:"size-adjust","Adjust"}
                    for (is_wall,label) in [(false,"Outside size"),(true,"Wall")] {
                        label {class:"flex min-h-11 cursor-pointer items-center gap-1.5",
                            input {r#type:"radio",name:"size-axis",value:label,
                                class:"size-4 accent-primary",disabled:current.is_none(),
                                checked:adjust_wall()==is_wall,onchange:move |_|adjust_wall.set(is_wall)}
                            {label}
                        }
                    }
                }
            }
            fieldset {class:"min-w-0",
                legend {if kind == Fit::Frame {"Minimum widths (mm)"} else {"Minimum inside dimensions (mm)"}}
                div {class:"mt-2 grid grid-cols-2 gap-2",
                    for (i,label) in labels.into_iter().enumerate() {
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
