//! One-shot sizing for reviewed models with a monotonic calculated output.
use super::{
    Entry, ModelDescriptor, Preview,
    derived::{Cavity, Goal, SizingValue, display},
};
use dioxus::prelude::*;
use serde_json::{Value, json};

#[path = "inside_fit.rs"]
mod inside_fit;
use inside_fit::Fit;

pub(super) fn goal(descriptor: &ModelDescriptor) -> Option<Goal> {
    let identity = &descriptor.identity;
    match (identity.id.as_str(), identity.revision.as_str()) {
        ("tube", "1") => Some(Goal::InsideWidth),
        ("frame", "1") => Some(Goal::OpeningWidth),
        ("bin", "1") => Some(Goal::Capacity),
        ("tray", "1") => Some(Goal::FloorArea),
        _ => None,
    }
}

impl Goal {
    fn choices(self) -> &'static [Adjust] {
        match self {
            Self::InsideWidth => &[Adjust::Width, Adjust::Wall],
            Self::OpeningWidth => &[Adjust::Width, Adjust::Rim, Adjust::Ledge],
            Self::RecessWidth => &[Adjust::Width, Adjust::Rim],
            Self::Capacity => &[Adjust::Height, Adjust::Width, Adjust::Wall],
            Self::FloorArea => &[Adjust::Width, Adjust::Depth, Adjust::Wall],
        }
    }

    fn unit(self) -> &'static str {
        match self {
            Self::InsideWidth | Self::OpeningWidth | Self::RecessWidth => "mm",
            Self::Capacity => "mL",
            Self::FloorArea => "mm²",
        }
    }

    fn display(self, value: f64) -> String {
        let n = match self {
            Self::Capacity => value / 1000.,
            _ => value,
        };
        display(n, self.unit())
    }

    // Report the largest target the user can actually type. Compare in
    // calculation units so converting to thousandths can't round it up.
    fn limit(self, maximum: f64) -> f64 {
        match self {
            Self::Capacity => maximum.floor(),
            _ => {
                let n = (maximum * 1000.).round();
                if n / 1000. > maximum {
                    (n - 1.) / 1000.
                } else {
                    n / 1000.
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Adjust {
    Height,
    Width,
    Depth,
    Wall,
    Rim,
    Ledge,
}

impl Adjust {
    fn key(self, goal: Goal) -> &'static str {
        match self {
            Self::Height => "height",
            Self::Width => match goal {
                Goal::InsideWidth | Goal::OpeningWidth | Goal::RecessWidth => "outer",
                Goal::Capacity => "side",
                Goal::FloorArea => "width",
            },
            Self::Depth => "depth",
            Self::Wall => "wall",
            Self::Rim => "rim",
            Self::Ledge => "ledge",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Height => "Height",
            Self::Width => "Width",
            Self::Depth => "Depth",
            Self::Wall => "Wall",
            Self::Rim => "Rim",
            Self::Ledge => "Ledge",
        }
    }

    fn action(self) -> &'static str {
        match self {
            Self::Height => "Set height",
            Self::Width => "Set width",
            Self::Depth => "Set depth",
            Self::Wall => "Set thickness",
            Self::Rim => "Set rim",
            Self::Ledge => "Set ledge",
        }
    }

    fn description(self, goal: Goal) -> &'static str {
        if goal == Goal::RecessWidth {
            return "Keep the ledge width and leave at least a 4 mm opening.";
        }
        match self {
            Self::Height => "Change only the outside height, in 0.001 mm steps.",
            Self::Width => "Change only the outside width, in 0.001 mm steps.",
            Self::Depth => "Change only the outside depth, in 0.001 mm steps.",
            Self::Wall if goal == Goal::InsideWidth => {
                "Find the thickest walls that leave the requested opening."
            }
            Self::Wall => "Find the thickest walls and floor that leave enough space inside.",
            Self::Rim => "Find the widest rim that fits. The recess changes too.",
            Self::Ledge => "Find the widest ledge that fits. The recess stays fixed.",
        }
    }
}

// Parse thousandths of the displayed unit, keeping mL targets exact in mm³.
fn thousandths(text: &str) -> Option<u32> {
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

const MIN_OPENING: u32 = 4;
const MIN_FLOOR: u32 = 600;
const MIN_ML: u32 = 10;

fn bounds(field: &Value) -> Result<(u32, u32), &'static str> {
    let bound = |key: &str| field[key].as_f64().ok_or("Missing dimension limit.");
    let min = (bound("minimum")? * 1000.).ceil() as u32;
    let max = (bound("maximum")? * 1000.).floor() as u32;
    if max < min {
        return Err("Invalid dimension limits.");
    }
    Ok((min, max))
}

fn millimetres(microns: u32) -> Value {
    if microns.is_multiple_of(1000) {
        json!(microns / 1000)
    } else {
        json!(f64::from(microns) / 1000.)
    }
}

impl SizingValue {
    fn fits(&self, required: f64) -> bool {
        self.value >= required && self.opening.is_none_or(|n| n >= f64::from(MIN_OPENING))
    }
}

// Search in order of increasing width, floor area or capacity. Start at the
// smallest outside dimension or the thickest wall, in 0.001 mm steps.
fn proposal(
    entry: &Entry,
    preview: &Preview,
    goal: Goal,
    adjust: Adjust,
    text: &str,
) -> Result<(Value, String), String> {
    let Some(target) = thousandths(text) else {
        return Err(format!(
            "Enter {} with up to three decimal places.",
            goal.unit()
        ));
    };
    let (minimum, required) = match goal {
        Goal::InsideWidth => (2, f64::from(target) / 1000.),
        Goal::OpeningWidth => (MIN_OPENING, f64::from(target) / 1000.),
        // The narrowest allowed ledge is 1 mm on each side.
        Goal::RecessWidth => (MIN_OPENING + 2, f64::from(target) / 1000.),
        Goal::Capacity => (MIN_ML, f64::from(target)),
        Goal::FloorArea => (MIN_FLOOR, f64::from(target) / 1000.),
    };
    let key = adjust.key(goal);
    let field = &entry.model.descriptor().schema["properties"][key];
    let (min, max) = bounds(field)?;
    let mut low = 0;
    let mut high = max - min;
    let mut values = preview.values.clone();
    // Check the two frame widths independently. A finer ledge affects the
    // opening but not the recess. The proposed input is always on the grid.
    let on_grid = |key: &str| {
        values[key]
            .as_f64()
            .is_some_and(|n| (n * 1000.).round() / 1000. == n)
    };
    let micron_width = matches!(
        goal,
        Goal::InsideWidth | Goal::OpeningWidth | Goal::RecessWidth
    ) && goal
        .choices()
        .iter()
        .all(|&choice| choice == adjust || on_grid(choice.key(goal)));
    let micron_opening = goal == Goal::RecessWidth && micron_width && on_grid("ledge");
    let mut at = |step: u32| -> Result<SizingValue, &'static str> {
        let microns = match adjust {
            Adjust::Wall | Adjust::Rim | Adjust::Ledge => max - step,
            Adjust::Width | Adjust::Height | Adjust::Depth => min + step,
        };
        values[key] = millimetres(microns);
        let mut result = entry
            .sizing_value(&values, goal)
            .ok_or("Missing calculated dimension.")?;
        // For example, 20 − 2 × 8.9 is just below 2.2 in binary64.
        let snap = |value: f64| (value * 1000.).round() / 1000.;
        if micron_width {
            result.value = snap(result.value);
        }
        if micron_opening {
            result.opening = result.opening.map(snap);
        }
        Ok(result)
    };
    let maximum = at(high)?.value;
    if target < minimum * 1000 || required > maximum {
        let fixed = match (goal, adjust) {
            (_, Adjust::Height | Adjust::Depth) => "width and wall thickness",
            (Goal::InsideWidth, Adjust::Width) => "wall thickness",
            (Goal::OpeningWidth | Goal::RecessWidth, Adjust::Width) => "rim and ledge",
            (_, Adjust::Rim) => "outside width and ledge",
            (_, Adjust::Ledge) => "outside width and rim",
            (Goal::Capacity, Adjust::Width) => "height and wall thickness",
            (Goal::FloorArea, Adjust::Width) => "depth and wall thickness",
            (Goal::Capacity, Adjust::Wall) => "outside width and height",
            (Goal::FloorArea, Adjust::Wall) => "outside width and depth",
            (_, Adjust::Wall) => "outside width",
        };
        return Err(format!(
            "Enter {minimum} to {} for this {fixed}.",
            goal.display(goal.limit(maximum))
        ));
    }
    while low < high {
        let mid = low.midpoint(high);
        if at(mid)?.fits(required) {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    // Both widths increase together. If the preceding step fits the recess
    // alone, it was the opening constraint that required the extra space.
    let limited = goal == Goal::RecessWidth && low > 0 && at(low - 1)?.value >= required;
    let measured = at(low)?;
    let result = goal.display(measured.value);
    let label = field["title"].as_str().unwrap_or(key);
    let suffix = match goal {
        Goal::InsideWidth => " inside",
        Goal::OpeningWidth => " opening",
        Goal::RecessWidth => " recess",
        Goal::Capacity | Goal::FloorArea => "",
    };
    let mut hint = format!("{label}: {} mm · {result}{suffix}", values[key]);
    if let Some(opening) = measured.opening {
        hint.push_str(&format!(" · {} opening", display(opening, "mm")));
        if limited {
            hint.push_str(". The opening needs at least 4 mm.");
        }
    }
    Ok((values, hint))
}

#[derive(Clone)]
struct Request {
    text: String,
    mode: Adjust,
}

impl Request {
    fn new(goal: Goal) -> Self {
        Self {
            text: String::new(),
            mode: goal.choices()[0],
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Primary,
    Recess,
    Pair(Fit),
}

#[component]
pub(super) fn Sizing(
    goal: Goal,
    entry: Entry,
    current: Option<Preview>,
    onapply: EventHandler<Value>,
) -> Element {
    let choices: &'static [(&str, &str, Mode)] = match goal {
        Goal::OpeningWidth => &[
            ("opening", "Opening width", Mode::Primary),
            ("recess", "Recess width", Mode::Recess),
            ("both", "Recess and opening", Mode::Pair(Fit::Frame)),
        ],
        Goal::FloorArea => &[
            ("area", "Floor area", Mode::Primary),
            (
                "inside",
                "Inside dimensions",
                Mode::Pair(Fit::Container(Cavity::Tray)),
            ),
        ],
        Goal::Capacity => &[
            ("capacity", "Capacity", Mode::Primary),
            (
                "inside",
                "Inside dimensions",
                Mode::Pair(Fit::Container(Cavity::Bin)),
            ),
        ],
        _ => &[],
    };
    let mut selected = use_signal(|| 0usize);
    let mode = choices
        .get(selected())
        .map_or(Mode::Primary, |choice| choice.2);
    let primary = use_signal(move || Request::new(goal));
    let recess = use_signal(|| Request::new(Goal::RecessWidth));
    let spans = use_signal(|| [String::new(), String::new()]);
    let adjust_wall = use_signal(|| false);
    rsx! {
        div {class:"mt-4 border-t border-base-300 pt-3",
            if let Some(&(active, _, _)) = choices.get(selected()) {
                label {class:"mb-1 flex items-center gap-3",
                    "Size by"
                    select {class:"select select-sm min-w-0 flex-1", disabled:current.is_none(),
                        value:active,
                        onchange:move |e| {
                            let value = e.value();
                            if let Some(i) = choices.iter().position(|choice| choice.0 == value) {
                                selected.set(i);
                            }
                        },
                        for &(key, label, _) in choices {
                            option {value:key, {label}}
                        }
                    }
                }
            }
            if let Mode::Pair(kind) = mode {
                inside_fit::InsideFit {kind,entry,current,spans,adjust_wall,onapply}
            } else if mode == Mode::Recess {
                SingleTarget {goal:Goal::RecessWidth,entry,current,request:recess,onapply}
            } else {
                SingleTarget {goal,entry,current,request:primary,onapply}
            }
        }
    }
}

#[component]
fn SingleTarget(
    goal: Goal,
    entry: Entry,
    current: Option<Preview>,
    mut request: Signal<Request>,
    onapply: EventHandler<Value>,
) -> Element {
    let (form_label, target_label) = match goal {
        Goal::InsideWidth => ("Size by opening", "Minimum inside width (mm)"),
        Goal::OpeningWidth => ("Size by opening", "Minimum opening width (mm)"),
        Goal::RecessWidth => ("Size by recess", "Minimum recess width (mm)"),
        Goal::Capacity => ("Size by capacity", "Minimum capacity (mL)"),
        Goal::FloorArea => ("Size by floor area", "Minimum floor area (mm²)"),
    };
    let Request { text, mode } = request();
    let mut next = None;
    let mut invalid = false;
    let hint = match &current {
        None => "Sizing needs a current preview.".into(),
        Some(_) if text.trim().is_empty() => mode.description(goal).into(),
        Some(preview) => match proposal(&entry, preview, goal, mode, text.trim()) {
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
        form { aria_label:form_label,
            onsubmit:move |event| {
                event.prevent_default();
                if let Some(values) = next.clone() { onapply.call(values); }
            },
            div {class:"mb-2 flex flex-wrap items-center justify-between gap-x-2", role:"radiogroup", aria_labelledby:"size-adjust",
                span {id:"size-adjust","Adjust"}
                for &choice in goal.choices() {
                    label {class:"flex min-h-11 cursor-pointer items-center gap-1.5",
                        input {r#type:"radio",name:"size-axis",value:choice.key(goal),
                            class:"size-4 accent-primary", disabled:current.is_none(),
                            checked:mode==choice, onchange:move |_|request.write().mode=choice}
                        {choice.label()}
                    }
                }
            }
            label { r#for:"size-target", {target_label} }
            div {class:"mt-2 flex gap-2",
                input {id:"size-target", class:"input input-sm min-w-0 flex-1 tabular-nums",
                    r#type:"text", inputmode:"decimal", maxlength:16, autocomplete:"off",
                    disabled:current.is_none(), aria_describedby:"size-hint", aria_invalid:"{invalid}",
                    value:"{text}", oninput:move |e|request.write().text=e.value()}
                button {class:"btn btn-sm", r#type:"submit", disabled, {mode.action()}}
            }
            p {id:"size-hint", role:"status", class:"mt-2 text-xs text-balance tabular-nums wrap-anywhere",
                class:if invalid {"text-error"} else {"text-base-content/80"}, "{hint}"}
        }
    }
}
