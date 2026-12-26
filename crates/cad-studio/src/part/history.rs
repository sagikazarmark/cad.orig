//! Navigate the accepted graph. Rollback changes only the printable root.
use super::*;
use std::collections::BTreeSet;

fn downstream(plan: &Explanation, id: &str) -> Vec<String> {
    let mut keys = BTreeSet::from([id.to_owned()]);
    plan.include_consumers(&mut keys);
    plan.order
        .iter()
        .filter(|k| k.as_str() != id && keys.contains(*k))
        .cloned()
        .collect()
}

pub(super) fn sketch_impact(doc: &Document, id: &str) -> String {
    let Ok(plan) = doc.compile() else {
        return String::new();
    };
    downstream(&plan, id)
        .into_iter()
        .map(|k| format!("{} ({k})", names(doc, [k.clone()])))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn navigation(
    mut ui: Ui,
    doc: &Document,
    plan: &Explanation,
    id: &str,
    mut filter: Signal<String>,
    mut collapsed: Signal<bool>,
) -> Element {
    let inputs = &plan.dependencies[id];
    let affected = downstream(plan, id);
    let selected = doc.history.iter().find(|f| f.id == id);
    let target = selected.and_then(|f| match &f.op {
        Operation::Pocket { target, .. }
        | Operation::Additive { target, .. }
        | Operation::Fillet { target, .. }
        | Operation::Chamfer { target, .. }
            if doc.root.id == id =>
        {
            Some(target.clone())
        }
        _ => None,
    });
    let linked = |key: &String| {
        let label = names(doc, [key.clone()]);
        let key = key.clone();
        let inactive = doc
            .history
            .iter()
            .find(|f| f.id == key)
            .is_some_and(|f| inactive(doc, plan, f));
        let output = key == doc.root.id;
        let jump = key.clone();
        rsx! {
            button{class:"btn btn-sm h-auto min-w-0 max-w-full py-1 whitespace-normal wrap-anywhere",
                "data-related-id":"{key}",title:"{key}",
                onclick:move |_|{
                    filter.set(String::new());
                    collapsed.set(false);
                    ui.state.write().select(jump.clone());
                    ui.panel.set("Inspector");
                    focus_properties();
                },
                "{label} ({key})"
                if output{" · Output"}else if inactive{" · Inactive"}
            }
        }
    };
    let protected = selected.is_some_and(|f| {
        matches!(
            f.op,
            Operation::Sketch(_)
                | Operation::Extrude { .. }
                | Operation::Revolve { .. }
                | Operation::Pocket { .. }
                | Operation::Additive { .. }
                | Operation::Selection { .. }
                | Operation::Fillet { .. }
                | Operation::Chamfer { .. }
        )
    });
    let consumed = selected.is_some_and(|f| f.op.role() == Role::Selection) && !affected.is_empty();
    let (finishes, other): (Vec<_>, Vec<_>) = affected.iter().rev().partition(|id| {
        doc.history
            .iter()
            .any(|f| f.id == id.as_str() && f.op.finish_binding().is_some())
    });
    rsx! {
        if !inputs.is_empty() || !affected.is_empty() || protected {
            details{key:"history-{id}",id:"feature-impact",class:"text-sm",
                summary{class:"cursor-pointer py-1 font-semibold","Inputs ({inputs.len()}) · Affects ({affected.len()})"}
                if !inputs.is_empty(){
                    p{class:"mt-1","Inputs"}
                    div{class:"flex flex-wrap gap-1","data-links":"inputs",for key in inputs{{linked(key)}}}
                }
                if !affected.is_empty(){
                    p{class:"mt-1","Direct and indirect uses"}
                    div{class:"flex flex-wrap gap-1","data-links":"affected",for key in &affected{{linked(key)}}}
                }
                if protected{
                    p{class:"mt-2","Only Subtract can be suppressed. To print an earlier solid, select it and choose Set output. Later features stay in history and must remain valid."}
                }
            }
        }
        if consumed{
            small{id:"selection-repair","Save a copy before changing this reference. Set its original plate as output. "
                if !other.is_empty(){
                    "Check these later operations and rewire any inputs that use the finishes: "
                    {other.into_iter().map(|k|format!("{} ({k})",names(doc,[k.clone()]))).collect::<Vec<_>>().join(", ")}
                    ". "
                }
                "Delete dependent finishes in this order: "
                {finishes.into_iter().map(|k|format!("{} ({k})",names(doc,[k.clone()]))).collect::<Vec<_>>().join(", ")}
                ". Then reselect and rebuild the finishes."}
        }
        if let Some(source)=target{
            {let label=format!("{} ({})",names(doc,[source.id.clone()]),source.id);rsx!{
                button{id:"rollback-output",class:"btn btn-sm h-auto py-1 whitespace-normal wrap-anywhere",
                    onclick:move |_|ui.edit(Edit::Root{source:source.clone()}),
                    "Roll back output to {label}"}
                small{"Changes preview and exports. Undo restores this output."}
            }}
        }
    }
}

pub(super) fn inactive(doc: &Document, plan: &Explanation, feature: &Feature) -> bool {
    !plan.active.contains(&feature.id)
        && !matches!(&feature.op,Operation::Selection{target,..} if *target==doc.root)
}
