use dioform::{Form, FormHandle};

#[derive(Clone, PartialEq, Form)]
struct Point {
    x: f64,
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use dioform::SubmitBlocker;

    let form = FormHandle::new(Point { x: 0.0 });
    let x = form.number(Point::fields().x());
    x.on_input("-");
    assert_eq!(form.snapshot().x, 0.0);
    assert!(!form.is_dirty());
    assert_eq!(form.parse_errors().len(), 1);
    assert!(form.validate_for_submit());
    assert!(!form.can_submit());
    assert_eq!(
        form.begin_submission().blocker(),
        Some(SubmitBlocker::ParseErrors)
    );
    assert_eq!(form.submit_attempt_count(), 2);
    x.on_commit();
    x.on_focus_exit();
    assert_eq!(x.value(), "-");
    x.on_input("0.00");
    assert!(!form.is_dirty() && form.parse_errors().is_empty() && form.can_submit());
    println!("pristine '-' blocked, two attempts, '0.00' repaired");

    for raw in ["1.", "1.0", "1.05", "-1.", "-1.0", "-1.05", "1e", ""] {
        x.on_input(raw);
        let value = form.snapshot().x;
        println!(
            "{raw:?} -> {:?}, {value}, {} errors",
            x.value(),
            form.parse_errors().len()
        );
        match raw.parse::<f64>() {
            Ok(n) => {
                assert_eq!(value, n);
                assert_eq!(x.value(), n.to_string());
                assert!(form.can_submit());
            }
            Err(_) => {
                assert_eq!(value, -1.05);
                assert_eq!(x.value(), raw);
                assert!(!form.can_submit());
            }
        }
    }
    for raw in ["1.0", "-"] {
        x.on_input(raw);
        x.set_value(7.5);
        assert_eq!(x.value(), "7.5");
        assert!(form.can_submit());
        x.on_input(raw);
        form.reset();
        assert_eq!(x.value(), "0");
        assert!(!form.is_dirty() && form.can_submit());
        x.on_input(raw);
        form.reinitialize(Point { x: 2.5 });
        assert_eq!(x.value(), "2.5");
        assert!(!form.is_dirty() && form.can_submit());
        form.reinitialize(Point { x: 0.0 });
    }
    println!("replacement, reset and reinitialization passed");
}

#[cfg(target_arch = "wasm32")]
fn main() {
    dioxus::launch(web::app);
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;
    use dioform::{use_form, use_number};
    use dioxus::prelude::*;

    // This component reads only the two selectors used by the navigation guard.
    #[component]
    fn Pending(form: FormHandle<Point>) -> Element {
        let pending = form.is_dirty() || !form.parse_errors().is_empty();
        rsx! { output { id: "pending", "{pending}" } }
    }

    pub fn app() -> Element {
        let form = use_form(Point { x: 0.0 });
        let x = use_number(&form, Point::fields().x());
        let text = x.value();
        let typed = form.snapshot().x;
        let errors = form.parse_errors().len();
        let ready = form.can_submit();
        let reset = form.clone();
        let replace = x.clone();
        rsx! {
            input { r#type: "text", inputmode: "decimal",
                value: x.value(), oninput: x.oninput(), onblur: x.onblur() }
            output { id: "state", "{text}|{typed}|{errors}|{ready}" }
            Pending { form: form.clone() }
            button { onclick: move |_| reset.reset(), "Reset" }
            button { onclick: move |_| replace.set_value(7.5), "Replace" }
            button { onclick: move |_| form.reinitialize(Point { x: 2.5 }), "Reinitialize" }
        }
    }
}
