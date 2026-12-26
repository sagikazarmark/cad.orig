use crate::Customizer;
use cad_workspace::{
    focus,
    projects::Desk,
    services::{Editor, Intent},
};
use dioxus::prelude::*;
use parameters::Spec;
use std::{collections::BTreeMap, rc::Rc};

#[component]
pub(super) fn Library(app: Customizer, desk: Desk, project: bool) -> Element {
    let catalog = use_hook(move || {
        cad_documents::catalog()
            .into_iter()
            .filter(|s| {
                matches!(
                    desk.application().editor(s.id),
                    Editor::Configure | Editor::Assembly
                )
            })
            .map(Rc::new)
            .collect::<Vec<_>>()
    });
    let mut search = use_signal(|| app.missing.peek().clone().unwrap_or_default());
    let query = search.read().trim().to_lowercase();
    let mut groups = BTreeMap::new();
    for spec in catalog {
        let Some(family) = cad_documents::family(spec.id) else {
            continue;
        };
        if query.is_empty()
            || [spec.name, spec.id, family]
                .iter()
                .any(|s| s.to_lowercase().contains(&query))
        {
            groups.entry(family).or_insert_with(Vec::new).push(spec);
        }
    }
    let count = groups.values().map(Vec::len).sum::<usize>();
    rsx! {
        div { id:"component-library", class:"grid gap-2 mb-4 min-w-0 wrap-anywhere",
            button { id:"back-to-design", class:"btn btn-sm", onclick:move |_| {
                app.close_menu();
                focus::reveal("parameters".into());
            }, "Back to design" }
            if app.missing.read().as_deref() == Some(search.read().as_str()) {
                p { id:"missing-model", class:"text-xs", role:"alert",
                    if search.read().is_empty() { "The link has no model ID. " }
                    else { "Model “{search}” was not found. " }
                    "Search by name, ID or family."
                }
            }
            label { r#for:"component-search", class:"text-sm font-semibold", "Search components" }
            div { class:"library-search flex gap-2 min-w-0",
                input { id:"component-search", r#type:"search", class:"input input-sm min-w-0 flex-1",
                    value:"{search}", oninput:move |e| search.set(e.value()),
                }
                button { id:"clear-search", class:"btn btn-sm", aria_label:"Clear search",
                    disabled:search.read().is_empty(), onclick:move |_| {
                        search.set(String::new());
                        focus::focus("component-search".into());
                    }, "Clear"
                }
            }
            p { id:"component-count", role:"status", aria_live:"polite", class:"text-xs",
                if count == 0 { "No results. Try another name or clear the search." }
                else if count == 1 { "1 component" }
                else { "{count} components" }
            }
            for (family, specs) in groups {
                // Reset native disclosure state when the search changes.
                details { key:"{family}:{query}", class:"component-family min-w-0",
                    open:!query.is_empty() || family == "Gridfinity",
                    summary { class:"cursor-pointer font-semibold py-1", "{family}" }
                    for spec in specs {
                        ComponentOption { key:"{spec.id}", app, desk, project, spec }
                    }
                }
            }
        }
    }
}

#[component]
fn ComponentOption(app: Customizer, desk: Desk, project: bool, spec: Rc<Spec>) -> Element {
    let (id, name) = (spec.id, spec.name);
    let current = desk.design.read().model == id;
    let resume = !project && !current && desk.edited_slot(id);
    let mut start = use_signal(|| "default".to_owned());
    let action = if project {
        "Add to project"
    } else {
        "Start new"
    };
    let choose = move |intent| {
        app.close_menu();
        desk.open(intent);
        focus::reveal("parameters".into());
    };
    let parked = spec.clone();
    rsx! {
        div { class:"component-option grid gap-2 min-w-0 py-2 text-xs",
            h2 { class:"font-semibold text-sm", "{name}"
                if current && !project { " · Current design" }
            }
            p { id:"description-{id}", "{spec.description}" }
            if resume {
                button { id:"resume-{id}", class:"btn btn-sm", aria_label:"Resume in this tab · {name}",
                    onclick:move |_| choose(Intent::Resume(parked.defaults.clone())),
                    "Resume in this tab"
                }
            }
            div { class:"component-start grid gap-2 min-w-0",
                if !spec.presets.is_empty() {
                    label { class:"grid gap-1 min-w-0", "Starting preset"
                        select { id:"start-{id}", class:"select select-sm w-full min-w-0",
                            aria_label:"Starting preset for {name}", value:"{start}",
                            onchange:move |e| start.set(e.value()),
                            option { value:"default", "Defaults" }
                            for (i, (label, _)) in spec.presets.iter().enumerate() {
                                option { value:"{i}", "{label}" }
                            }
                        }
                    }
                }
                button { id:"create-{id}", class:"btn btn-sm", aria_label:"{action} · {name}",
                    aria_describedby:"description-{id}", onclick:move |_| {
                        let value = start.peek();
                        let design = if value.as_str() == "default" {
                            &spec.defaults
                        } else if let Some((_, preset)) = value.parse::<usize>().ok().and_then(|i| spec.presets.get(i)) {
                            preset
                        } else {
                            return;
                        };
                        choose(Intent::Create(design.clone()));
                    }, "{action}"
                }
            }
        }
    }
}
