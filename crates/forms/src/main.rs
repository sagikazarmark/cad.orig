//! A practice timer configuration with no geometry, worker or graphics backend.
use daisy::components::button::Button;
use dioxus::prelude::*;
use dioxus_parameters::{ParameterForm, placement::PlacementDemo};
use parameters::{Design, Diagnostic, Parameters, Spec};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
mod dynamic;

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
    #[schemars(extend("default"={"beats":1,"accent":false}))]
    count_in: Option<CountIn>,
    #[schemars(length(min = 1, max = 6))]
    exercises: Vec<Exercise>,
    #[schemars(extend("x-advanced"=true,"format"="color"))]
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
    dioxus::launch(demo);
}

fn demo() -> Element {
    if route("dynamic") {
        return rsx! { dynamic::Runtime {} };
    }
    rsx! { PracticeDemo {} }
}

#[component]
fn PracticeDemo() -> Element {
    let washer = use_hook(|| route("washer"));
    let spec = use_hook(|| {
        if washer {
            cad_documents::catalog()
                .into_iter()
                .find(|s| s.id == "washer")
                .unwrap()
        } else {
            Spec::of::<Practice>()
        }
    });
    let mut revision = use_signal(|| 0usize);
    let mut design = use_signal(|| spec.defaults.clone());
    let mut dark = use_signal(|| false);
    let theme = if dark() { "dark" } else { "light" };
    let valid = spec.validate(&design()).iter().all(|d| d.warning);
    rsx! {
        main { "data-theme":theme, class:"bg-base-200 text-base-content min-h-screen p-4",
            div { class:"mx-auto max-w-5xl",
                header {class:"flex flex-wrap gap-3 justify-between items-center py-4",
                    h1 {class:"w-full sm:w-auto text-2xl font-bold", "Part Studio · Forms" }
                    a {class:"link", href:if washer {"./"}else{"?washer"}, if washer {"Planner"} else {"Washer"} }
                    Button { onclick:move |_|dark.toggle(), "Switch theme" }
                }
                div { class:"grid gap-6 md:grid-cols-2 items-start",
                    article { class:"card bg-base-100 p-5 gap-3 min-w-0",
                        h2 {class:"font-bold", "{spec.name}"}
                        ParameterForm {reset_id:revision(),spec,value:design(),onchange:move |next|design.set(next)}
                        if !washer {
                            Button {
                                onclick: move |_| {
                                    revision+=1;
                                    design.set(Design::new(&Practice {
                                        title: "Evening practice".into(),
                                        tempo: 112.5,
                                        metronome: false,
                                        ..Practice::default()
                                    }));
                                },
                                "Load example"
                            }
                        }
                        output { "data-valid":"{valid}", if valid {"Valid configuration"} else {"Check inputs"} }
                        pre {class:"text-xs whitespace-pre-wrap break-all", {serde_json::to_string_pretty(&design()).unwrap()} }
                    }
                    aside { class:"card bg-base-100 p-5 min-w-0", PlacementDemo {} }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn route(key: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|s| web_sys::UrlSearchParams::new_with_str(&s).ok())
        .is_some_and(|query| query.has(key))
}

#[cfg(not(target_arch = "wasm32"))]
fn route(_: &str) -> bool {
    false
}
