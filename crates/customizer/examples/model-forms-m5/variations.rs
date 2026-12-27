//! Short-lived snapshots owned by one editor, independent of the undo cursor.
use super::{Preview, comparison::Pins, history::same_values};
use cad_workspace::{Icon, icon, projects::confirm};
use dioxus::prelude::*;

const LIMIT: usize = 6;

pub(super) struct Variation {
    name: String,
    preview: Preview,
}

#[component]
pub(super) fn Variations(
    mut items: Signal<Vec<Variation>>,
    current: Option<Preview>,
    pins: Pins,
    onapply: EventHandler<Preview>,
) -> Element {
    let mut input = use_signal(String::new);
    let name = input().trim().to_owned();
    let list = items.read();
    let count = list.len();
    let active = current.as_ref().and_then(|now| {
        list.iter()
            .position(|v| same_values(&v.preview.values, &now.values))
    });
    let folded = name.to_lowercase();
    let duplicate = list.iter().any(|v| v.name.to_lowercase() == folded);
    let valid = current.is_some();
    let disabled = !valid || count >= LIMIT || active.is_some() || duplicate || name.is_empty();
    let hint = if !valid {
        "Variations need a valid preview."
    } else if count >= LIMIT {
        "Remove a variation to save another."
    } else if active.is_some() && !name.is_empty() {
        "Edit the design to save another."
    } else if duplicate {
        "That name is in use. Choose another."
    } else {
        ""
    };
    rsx! {
        section { class:"mt-5 border-t border-base-300 pt-4", aria_label:"Variations",
            div { class:"flex items-baseline justify-between",
                h2 { class:"panel-title", {icon(Icon::Layers)} "Variations" }
                span { class:"text-xs tabular-nums", role:"status", "{count} of {LIMIT}" }
            }
            p { class:"mt-1 text-xs text-base-content/80", "Kept only in this editing session." }
            form { class:"mt-3 flex gap-2",
                onsubmit:move |event| {
                    event.prevent_default();
                    if !disabled && let Some(preview)=current.clone() {
                        items.write().push(Variation { name:name.clone(), preview });
                        input.set(String::new());
                    }
                },
                input { class:"input input-sm min-w-0 flex-1", r#type:"text", maxlength:40,
                    aria_label:"Variation name", placeholder:"Variation name", autocomplete:"off",
                    aria_describedby:"variation-hint", value:"{input}",
                    oninput:move |e|input.set(e.value()) }
                button { class:"btn btn-sm", r#type:"submit", disabled, "Save" }
            }
            p { id:"variation-hint", role:"status", class:"text-xs mt-2 empty:hidden", "{hint}" }
            for (i,item) in list.iter().enumerate() {
                Row { key:"{item.name}", name:item.name.clone(), preview:item.preview.clone(),
                    active:active==Some(i), valid, pins, onapply,
                    onremove:move |_| {items.write().remove(i);} }
            }
        }
    }
}

#[component]
fn Row(
    name: String,
    preview: Preview,
    active: bool,
    valid: bool,
    pins: Pins,
    onapply: EventHandler<Preview>,
    onremove: EventHandler<()>,
) -> Element {
    let pinned = pins.is_pinned(&name, &preview);
    let apply = preview.clone();
    let message = format!("Remove “{name}”? The preview, pin and history will stay in place.");
    rsx! {
        div { role:"group", aria_label:"{name}", class:"flex items-center gap-2 border-b border-base-300 py-2 last:border-0",
            div { class:"min-w-0 flex-1",
                bdi { class:"font-semibold wrap-anywhere", "{name}" }
                if active { span { class:"block text-xs text-primary","Current" } }
            }
            button { class:"btn btn-sm px-2", disabled:!valid || active,
                onclick:move |_|onapply.call(apply.clone()), "Apply" }
            button { class:"btn btn-sm w-14 px-2", disabled:!valid,
                title:if pinned {"Clear comparison"} else {"Compare with this variation"},
                onclick:move |_|pins.toggle_variation(name.clone(),preview.clone()),
                if pinned {"Unpin"} else {"Pin"}
            }
            button { class:"btn btn-sm btn-ghost btn-square min-w-11", aria_label:"Remove",
                title:"Remove variation", onclick:move |_|if confirm(&message) { onremove.call(()); },
                svg { class:"tool-icon", "aria-hidden":"true", view_box:"0 0 24 24", fill:"none",
                    stroke:"currentColor", stroke_width:"1.8", stroke_linecap:"round", stroke_linejoin:"round",
                    path { d:"M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7" }
                }
            }
        }
    }
}
