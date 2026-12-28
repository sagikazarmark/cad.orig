//! Standalone browser fixture for scripts/host7.mjs. No editor or worker.
use cad_prepare::{Part, Plan, Stock};
use dioxus::prelude::*;
use dioxus_prepare::{Actions, Availability, Source, Workspace};
use std::rc::Rc;

fn main() {
    let check = |stock, plan| Source::new(1, "job".into(), 7, stock, plan);
    let mut invalid = stock(false);
    invalid.parts[1].occurrence = invalid.parts[0].occurrence.clone();
    assert!(check(invalid, None).is_err());
    let mut empty = stock(false);
    empty.parts.clear();
    assert!(check(empty, None).is_err());
    let mut plan = Plan::seed(&stock(false), "other".into(), 5);
    assert!(check(stock(false), Some(plan.clone())).is_err());
    plan.document = "job".into();
    assert!(check(stock(false), Some(plan.clone())).is_ok());
    plan.plates.clear();
    assert!(check(stock(false), Some(plan)).is_err());
    dioxus::launch(app);
}

fn stock(other: bool) -> Stock {
    let names = if other {
        ["top", "bottom"]
    } else {
        ["left", "right"]
    };
    Stock {
        source: if other { "b" } else { "a" }.repeat(64),
        coupon: false,
        parts: names
            .into_iter()
            .enumerate()
            .map(|(instance, name)| Part {
                occurrence: name.into(),
                definition: "pad".into(),
                geometry: "c".repeat(64),
                instance,
                size: [70_000, 50_000, 5_000],
                low: [0.; 3],
                high: [70., 50., 5.],
                basis: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
                restricted: false,
            })
            .collect(),
    }
}

fn app() -> Element {
    let mut mount = use_signal(|| 1_u64);
    let mut saved = use_signal(|| None::<Plan>);
    let mut reject = use_signal(|| true);
    let mut backup = use_signal(String::new);
    let mut request = use_signal(String::new);
    let mut closed = use_signal(|| false);

    // Same document and revision throughout: default, labelled, reopened, other stock.
    // Take the initial plan only at open, never in response to a save.
    let source = use_memo(move || {
        let id = mount();
        let source =
            Source::new(id, "job".into(), 7, stock(id == 4), saved.peek().clone()).unwrap();
        Rc::new(match id {
            2 | 3 => source.with_labels(|part| match part.occurrence.as_str() {
                "right" => Some(r#"右 <em>R&"2"</em> ../odd.3mf"#.into()),
                _ => Some("  ".into()),
            }),
            _ => source,
        })
    });
    let id = mount();
    let active = move || *mount.peek() == id && !*closed.peek();
    let current = move |plan: &Plan| active() && plan.matches(&stock(id == 4), "job", 7);
    let actions = Actions {
        rescue: use_callback(|()| Ok(())),
        preview: use_callback(|()| None),
        save: use_callback(move |(plan, local): (Plan, bool)| {
            if !local || !current(&plan) {
                return Err("Wrong save target".into());
            }
            if *reject.peek() {
                reject.set(false);
                return Err("Host rejected save".into());
            }
            saved.set(Some(plan));
            Ok(())
        }),
        delete: use_callback(move |plan| {
            if !current(&plan) || saved.peek().as_ref() != Some(&plan) {
                return Err("Wrong delete target".into());
            }
            saved.set(None);
            Ok(())
        }),
        backup: use_callback(move |()| {
            assert!(active());
            backup.set(serde_json::to_string(&*saved.peek()).unwrap());
        }),
        export: use_callback(move |(plan, plate)| {
            assert!(current(&plan));
            request.set(serde_json::to_string(&(plan, plate)).unwrap());
        }),
        close: use_callback(move |()| {
            assert!(active());
            closed.set(true);
        }),
    };
    let stored = serde_json::to_string(&*saved.read()).unwrap();
    rsx! {
        main { class: "prepare", "data-theme": "light",
            pre { id: "stored", hidden: true, "{stored}" }
            pre { id: "backup", hidden: true, "{backup}" }
            pre { id: "request", hidden: true, "{request}" }
            if closed() {
                p { id: "closed", "Closed" }
            } else {
                button { id: "next", class: "btn", disabled: id == 4,
                    onclick: move |_| {
                        request.set(String::new());
                        mount.set(id + 1);
                    },
                    "Next opening · {id}"
                }
                // Deliberately leave Workspace unkeyed: it owns session replacement.
                Workspace {
                    source: source(), actions, availability: Availability::Ready,
                    project_status: Some("Test project".to_string()),
                    reserved_views: 0, budget_mib: 128,
                }
            }
        }
    }
}
