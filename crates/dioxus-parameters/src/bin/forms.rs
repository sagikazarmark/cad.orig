//! A practice timer configuration with no geometry, worker or graphics backend.
use dioxus::prelude::*;
use dioxus_parameters::{CSS, Field, ParameterForm};
use parameters::{Design, Diagnostic, Parameters, Spec};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
enum Sound {
    Click,
    Chime,
    Woodblock,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CountIn {
    #[schemars(range(min = 1, max = 8))]
    beats: u8,
    accent: bool,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Exercise {
    #[schemars(length(min = 1, max = 40))]
    name: String,
    #[schemars(range(min = 1, max = 60), extend("x-unit"="min"))]
    duration: u8,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Practice {
    #[schemars(length(min = 1, max = 60))]
    title: String,
    #[schemars(range(min = 1, max = 8))]
    rounds: u8,
    /// Beats per minute throughout the session.
    #[schemars(range(min = 40, max = 220), extend("x-unit"="bpm", "x-step"=0.5, "x-slider"=true, "x-disabled-if"={"metronome":false}))]
    tempo: f64,
    metronome: bool,
    #[schemars(extend("x-visible-if"={"metronome":true}))]
    sound: Sound,
    count_in: Option<CountIn>,
    #[schemars(length(min = 1, max = 6))]
    exercises: Vec<Exercise>,
    #[schemars(extend("x-advanced"=true))]
    color: String,
}

impl Default for Practice {
    fn default() -> Self {
        Self {
            title: "Morning scales".into(),
            rounds: 2,
            tempo: 96.,
            metronome: true,
            sound: Sound::Click,
            count_in: None,
            exercises: vec![Exercise {
                name: "Major scales".into(),
                duration: 5,
            }],
            color: "#00776e".into(),
        }
    }
}

impl Parameters for Practice {
    const ID: &'static str = "practice";
    const NAME: &'static str = "Practice planner";
    const DESCRIPTION: &'static str =
        "Plan a music practice session and inspect its configuration.";

    fn presets() -> Vec<(&'static str, Self)> {
        vec![(
            "Slow warm-up",
            Self {
                title: "Warm-up".into(),
                rounds: 1,
                tempo: 64.,
                sound: Sound::Chime,
                count_in: Some(CountIn {
                    beats: 4,
                    accent: true,
                }),
                ..Self::default()
            },
        )]
    }

    fn validate(&self) -> Vec<Diagnostic> {
        let mut issues = vec![];
        if self.tempo > 180. {
            issues.push(Diagnostic::warning(
                "/tempo",
                "tempo.fast",
                "Start slowly before playing at this tempo.",
            ));
        }
        if !self.metronome && self.count_in.is_some() {
            issues.push(Diagnostic::error(
                "/count_in",
                "count.silent",
                "Enable the metronome for a count-in.",
            ));
        }
        issues
    }
}

fn main() {
    dioxus::launch(app);
}

fn color_picker(field: Field) -> Option<Element> {
    if field.path != "/color" {
        return None;
    }
    let color = field.value.as_str().unwrap_or_default().to_owned();
    Some(rsx! {
        input {
            r#type: "color", id: "{field.id}", name: "color", value: "{color}",
            aria_describedby: "{field.described_by}", aria_invalid: field.invalid,
            oninput: move |event| field.set(event.value().into())
        }
    })
}

fn app() -> Element {
    let spec = use_hook(Spec::of::<Practice>);
    let mut design = use_signal(|| spec.defaults.clone());
    let value = design();
    let valid = !spec.validate(&value).iter().any(|d| !d.warning);
    let json = serde_json::to_string_pretty(&value).unwrap();
    rsx! {
        style { "{CSS}" }
        header {
            h1 { "{Practice::NAME}" }
            p { "{Practice::DESCRIPTION}" }
        }
        main {
            article {
                ParameterForm {
                    spec, value, onchange: move |draft| design.set(draft), custom: color_picker
                }
            }
            aside {
                div { class: "toolbar",
                    output { "data-valid": "{valid}", if valid { "Valid configuration" } else { "Check inputs" } }
                    button {
                        r#type: "button",
                        onclick: move |_| design.set(Design::new(&Practice {
                            title: "Evening practice".into(),
                            tempo: 112.5,
                            metronome: false,
                            ..Practice::default()
                        })),
                        "Load example"
                    }
                }
                pre { "{json}" }
            }
        }
    }
}
