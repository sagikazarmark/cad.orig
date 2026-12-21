use daisy::components::{
    button::Button,
    dropdown_menu::{DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger},
    native_select::{NativeSelect, NativeSelectOption},
};
use dioxus::prelude::*;

fn main() {
    dioxus::launch(app);
}

fn app() -> Element {
    let mut presses = use_signal(|| 0u32);
    let mut picks = use_signal(|| 0u32);
    rsx! {
        p { "F2 changes the view independently of the picker." }
        Picker { mode: "persistent" }
        Picker { mode: "effect" }
        Picker { mode: "external" }
        Fixed {}
        Button { onclick: move |_| presses += 1, "Front" }
        output { id: "presses", "{presses}" }
        DropdownMenu {
            DropdownMenuTrigger { "Views" }
            DropdownMenuContent {
                DropdownMenuItem::<String> {
                    value: "Front".to_string(), index: 0usize,
                    on_select: move |_| picks += 1,
                    "Front"
                }
            }
        }
        output { id: "picks", "{picks}" }
    }
}

#[component]
fn Fixed() -> Element {
    let selected = use_signal(|| Some("Side"));
    rsx! {
        form {
            NativeSelect {
                id: "fixed", name: "view", aria_label: "Locked view",
                options: vec![
                    NativeSelectOption::new("Front", "Front").form_value("front"),
                    NativeSelectOption::new("Side", "Side").form_value("side"),
                ],
                value: ReadSignal::from(selected),
                on_change: move |_| {},
            }
            output { {selected().unwrap()} }
        }
    }
}

#[component]
fn Picker(mode: &'static str) -> Element {
    let mut selected = use_signal(|| None::<&'static str>);
    let mut view = use_signal(|| "Free");
    let mut changes = use_signal(|| 0u32);
    let mut commits = use_signal(|| 0u32);
    let mut exits = use_signal(|| 0u32);
    use_effect(move || {
        if mode == "effect"
            && let Some(next) = selected()
        {
            view.set(next);
            selected.set(None);
        }
    });
    rsx! {
        div {
            onkeydown: move |event| {
                if event.key() == Key::F2 {
                    view.set("Free");
                    if mode == "external" {
                        selected.set(None);
                    }
                }
            },
            "{mode} "
            NativeSelect {
                id: mode, aria_label: mode, placeholder: "View",
                options: vec![
                    NativeSelectOption::new("Front", "Front").form_value("front"),
                    NativeSelectOption::new("Side", "Side").form_value("side"),
                ],
                value: (mode != "persistent").then(|| ReadSignal::from(selected)),
                on_change: move |next| {
                    changes += 1;
                    if mode != "persistent" {
                        selected.set(next);
                    }
                    if mode != "effect" {
                        view.set(next.unwrap());
                    }
                },
                on_commit: move |_| commits += 1,
                on_focus_exit: move |_| exits += 1,
            }
            output { "{view} {changes} {commits} {exits}" }
        }
    }
}
