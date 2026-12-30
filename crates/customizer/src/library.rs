use crate::Customizer;
use cad_workspace::{
    focus,
    projects::Desk,
    services::{Editor, Intent},
};
use dioxus::prelude::*;
use parameters::Spec;
use std::rc::Rc;

fn aliases(id: &str) -> &'static str {
    match id {
        "washer" => "spacer shim ring bolt screw bore",
        "enclosure" => "case box cover lid housing pcb",
        "assembly" => "combine components placement",
        "nuc-gauge" => "calibration test coupon",
        "gridfinity-bin" => "organizer storage container tray",
        "gridfinity-baseplate" => "organizer storage base plate grid",
        "gridfinity-layout" => "organizer storage drawer tray",
        _ => "server mount computer shelf",
    }
}

// Orthographic catalog illustrations. Coordinates are in the part's local
// frame, with a common projection so the removable lids and rails line up.
fn block(x: i32, y: i32, z: i32, w: i32, d: i32, h: i32, open: bool) -> Element {
    let pt = |a, b, c| format!("{},{}", (x + a - y - b) * 2, x + a + y + b - z - c);
    let quad = |a, b, c, e| format!("{a} {b} {c} {e}");
    let top = quad(pt(0, 0, h), pt(w, 0, h), pt(w, d, h), pt(0, d, h));
    let left = quad(pt(0, d, h), pt(w, d, h), pt(w, d, 0), pt(0, d, 0));
    let right = quad(pt(w, d, h), pt(w, 0, h), pt(w, 0, 0), pt(w, d, 0));
    let rim = quad(
        pt(2, 2, h),
        pt(w - 2, 2, h),
        pt(w - 2, d - 2, h),
        pt(2, d - 2, h),
    );
    rsx! {
        polygon{points:left,fill:"var(--side)"}
        polygon{points:right,fill:"var(--edge)"}
        polygon{points:top,fill:"var(--face)"}
        if open{
            polygon{points:rim,fill:"var(--edge)"}
            polygon{points:quad(pt(2,2,h),pt(w-2,2,h),pt(w-2,d-2,h),pt(d.min(w)-2,d.min(w)-2,h)),fill:"var(--side)"}
        }
    }
}

fn illustration(id: &str) -> Element {
    let tone = match id {
        "gridfinity-bin" | "nuc-rackmount" => "jade",
        "assembly" | "gridfinity-layout" | "nuc-gauge" => "ochre",
        _ => "blue",
    };
    rsx! {
        svg{class:"part-print {tone}",view_box:"-124 -76 248 152","aria-hidden":"true",stroke:"var(--line)",stroke_width:"1",stroke_linejoin:"round",
            if id=="washer"{
                path{d:"M-70 -9v17a70 35 0 0 0 140 0V-9",fill:"var(--side)"}
                ellipse{cy:"-9",rx:"70",ry:"35",fill:"var(--face)"}
                ellipse{cy:"-9",rx:"31",ry:"15.5",fill:"var(--edge)"}
                path{d:"M-27 -1Q0 -17 27 -1Q0 14 -27 -1",fill:"var(--paper)"}
                path{d:"M-70 10V53m140-43V53M-70 48H70m-144 4 8-8m132 8 8-8",stroke_width:".8",fill:"none"}
            }else if id.starts_with("gridfinity"){
                if id=="gridfinity-bin"{
                    {block(-20,-20,-22,40,40,6,false)}
                    {block(-21,-21,-16,42,42,36,true)}
                    {block(-22,-22,20,44,44,4,true)}
                }else {
                    {block(-30,-20,-10,60,40,6,false)}
                    for x in [-30,-10,10] {
                        for y in [-20,0] {
                            {block(x,y,-4,20,20,3,true)}
                            if id=="gridfinity-layout" && (x!=10 || y!=0){
                                {block(x+1,y+1,-1,18,18,if x==10{14}else{22},true)}
                            }
                        }
                    }
                }
            }else if id=="enclosure" || id=="assembly" {
                {block(-26,-16,-23,52,32,if id=="assembly"{6}else{25},true)}
                for x in [-21,16]{
                    for y in [-12,7]{
                        {block(x,y,-16,5,5,if id=="assembly"{28}else{15},false)}
                    }
                }
                {block(-26,-16,19,52,32,4,false)}
                for i in 0..5{{block(-16+i*7,-7,23,2,14,1,false)}}
            }else{
                {block(-36,-12,-12,72,24,4,false)}
                for x in [-36,33]{{block(x,-12,-8,3,24,24,false)}}
                if id!="nuc-gauge" {
                    if id=="modular-subrack"{
                        for x in [-18,0,18]{{block(x,-12,-8,2,24,24,false)}}
                    }
                    {block(-36,-12,16,72,24,3,false)}
                    for i in 0..10{{block(-29+i*6,-8,19,2,16,1,false)}}
                }
            }
        }
    }
}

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
    let mut filter = use_signal(|| "All");
    let category = |id: &str| match id {
        "washer" | "enclosure" => "Parts",
        "assembly" => "Assembly",
        id if id.starts_with("gridfinity") => "Gridfinity",
        _ => "Rack",
    };
    let order = [
        "washer",
        "enclosure",
        "gridfinity-bin",
        "gridfinity-baseplate",
        "gridfinity-layout",
        "assembly",
        "nuc-rackmount",
        "nuc-gauge",
        "modular-subrack",
    ];
    let mut results = catalog
        .into_iter()
        .filter(|s| {
            let text = format!(
                "{} {} {} {} {}",
                s.name,
                s.id,
                category(s.id),
                aliases(s.id),
                s.description
            )
            .to_lowercase();
            (filter() == "All" || filter() == category(s.id))
                && query.split_whitespace().all(|word| {
                    text.contains(word)
                        || word
                            .strip_suffix('s')
                            .is_some_and(|stem| stem.len() > 2 && text.contains(stem))
                })
        })
        .collect::<Vec<_>>();
    results.sort_by_key(|s| {
        order
            .iter()
            .position(|&id| s.id == id)
            .unwrap_or(usize::MAX)
    });
    let count = results.len();
    let first = results.first().map(|s| s.id);
    rsx! {
        div { id:"component-library", class:"min-w-0 wrap-anywhere",
            div{class:"library-heading",
            h1{if project{"Add a component"}else{"Component library"}}
            if !(app.first_visit)(){
            button { id:"back-to-design", class:"btn btn-sm", onclick:move |_| {
                app.close_menu();
                focus::focus("create".into());
            }, "Return to "{desk.title()} }
            }
            }
            if app.missing.read().as_deref() == Some(search.read().as_str()) {
                p { id:"missing-model", class:"text-xs", role:"alert",
                    if search.read().is_empty() { "The link has no model ID. " }
                    else { "Model “{search}” was not found. " }
                    "Search by name, ID or family."
                }
            }
            div{class:"library-controls",
            label { r#for:"component-search", class:"sr-only", "Search components" }
            div { class:"library-search flex gap-2 min-w-0",
                input { id:"component-search", r#type:"search", class:"input input-sm min-w-0 flex-1",
                    placeholder:"Cases, spacers…",value:"{search}", oninput:move |e| search.set(e.value()),
                    onkeydown:move |e|{
                        if e.key()==Key::Enter && !e.is_composing() && count==1 && let Some(id)=first {
                            e.prevent_default();
                            if let Some(b)=focus::element(&format!("create-{id}")){b.click();}
                        }
                    },
                }
                if let Some(id)=first {
                    button{class:"btn btn-sm",onclick:move |_|focus::reveal(format!("create-{id}")),"Results ↓"}
                }
                if !search.read().is_empty(){
                button { id:"clear-search", class:"btn btn-sm", aria_label:"Clear search",
                    disabled:search.read().is_empty(), onclick:move |_| {
                        search.set(String::new());
                        focus::focus("component-search".into());
                    }, "Clear"
                }
                }
            }
            div{class:"category-filter",role:"group",aria_label:"Filter components",
                for family in ["All","Parts","Gridfinity","Rack","Assembly"]{
                    button{class:"btn btn-sm btn-ghost",aria_pressed:filter()==family,onclick:move |_|filter.set(family),"{family}"}
                }
            }
            }
            p { id:"component-count", role:"status", aria_live:"polite", class:"text-xs",
                if count == 0 { "No components match." button{class:"btn btn-sm ml-2",onclick:move |_|{filter.set("All");search.set(String::new())},"Show all components"} }
                else if count == 1 { "1 component" }
                else { "{count} components" }
            }
            div{class:"component-grid",
                for spec in results{
                    ComponentOption { key:"{spec.id}", app, desk, project, spec }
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
            {illustration(id)}
            h2 { class:"font-semibold text-sm", "{name}" }
            p { id:"description-{id}", "{spec.description}" }
            if resume {
                button { id:"resume-{id}", class:"btn btn-sm", aria_label:"Resume in this tab · {name}",
                    onclick:move |_| choose(Intent::Resume(parked.defaults.clone())),
                    "Resume in this tab"
                }
            }
            div { class:"component-start grid gap-2 min-w-0",
                if !spec.presets.is_empty() {
                    label { class:"grid gap-1 min-w-0", span{class:"sr-only","Starting preset"}
                        select { id:"start-{id}", class:"select select-sm w-full min-w-0",
                            aria_label:"Starting preset for {name}", value:"{start}",
                            onchange:move |e| start.set(e.value()),
                            option { value:"default", "Default size" }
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
