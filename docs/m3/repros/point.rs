// Browser extension of the archived Point. Cancel and export are host policies.
use dioform::{Form, FormHandle, use_form, use_number};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Form)]
struct Point {
    x: f64,
}

fn main() {
    dioxus::launch(app);
}

#[component]
fn Pending(form: FormHandle<Point>) -> Element {
    let pending = form.is_dirty() || !form.parse_errors().is_empty();
    rsx! { output { id: "pending", "{pending}" } }
}

fn app() -> Element {
    let form = use_form(Point { x: 0.0 });
    let x = use_number(&form, Point::fields().x());
    #[cfg(feature = "upgraded")]
    let x = x.format_on_focus_exit();
    let text = x.value();
    let typed = form.snapshot().x;
    let errors = form.parse_errors().len();
    let ready = form.can_submit();
    let dirty = form.is_dirty();
    let reset = form.clone();
    let cancel = form.clone();
    let submit = form.clone();
    let replace = x.clone();
    let equal = x.clone();
    let mut attempt = use_signal(String::new);
    rsx! {
        h2 { "Dioform · numeric draft" }
        label { "Point x "
            input { r#type: "text", inputmode: "decimal",
                value: x.value(), oninput: x.oninput(), onblur: x.onblur(),
                onkeydown: move |event| {
                    if event.key() == Key::Escape { cancel.reset(); }
                }
            }
        }
        p {
            "Binding | typed | parse errors | ready: "
            output { id: "state", "{text}|{typed}|{errors}|{ready}" }
            " · pending: "
            Pending { form: form.clone() }
            " · dirty: "
            output { id: "dirty", "{dirty}" }
        }
        button { onclick: move |_| reset.reset(), "Reset" }
        button { onclick: move |_| replace.set_value(7.5), "Replace" }
        button { onclick: move |_| equal.set_value(typed), "Equal" }
        button { onclick: move |_| form.reinitialize(Point { x: 2.5 }), "Reinitialize" }
        button {
            onclick: move |_| {
                let valid = submit.validate_for_submit();
                let blocker = submit.begin_submission().blocker();
                attempt.set(format!("valid={valid}, blocker={blocker:?}, attempts={}", submit.submit_attempt_count()));
            },
            "Attempt"
        }
        button { id: "export", disabled: dirty || !ready, "Export" }
        p { "Last attempt: " output { id: "result", "{attempt}" } }
    }
}
