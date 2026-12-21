//! A draft uses the Design wire representation so unfinished numbers can
//! remain text. Only a successful typed layout may enter the shared history.
use super::Editor;
use dioxus::prelude::*;
use generators::subrack::{Subrack, materialize};
use parameters::Design;
use serde_json::Value;

fn number(s: String) -> Value {
    s.parse::<i32>()
        .map_or_else(|_| Value::String(s), Value::from)
}
fn display(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}
impl Editor {
    fn rack_design(self) -> Design {
        self.session
            .read()
            .layout_draft
            .clone()
            .unwrap_or_else(|| (self.design)())
    }
    fn draft(mut self, edit: impl FnOnce(&mut Value)) {
        let mut d = self.rack_design();
        edit(&mut d.parameters);
        self.import_id += 1;
        let dirty = d != *self.design.peek();
        self.session.write().layout_draft = dirty.then_some(d);
        self.engine.set_draft(dirty);
    }
    pub fn cancel_rack(mut self) {
        if self.session.peek().layout_draft.is_some() {
            self.session.write().layout_draft = None;
            self.engine.set_draft(false);
        }
    }
    fn apply(mut self) {
        let next = self.rack_design();
        if next == *self.design.peek() || materialize(&next).is_err() {
            return;
        }
        let current = (self.design)();
        let mut selected = self.session.peek().selected.clone();
        if !current.parameters["bays"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["id"] == selected)
        {
            selected = display(&current.parameters["bays"][0]["id"]);
        }
        let before = self.session.peek().capture(current, selected.clone());
        self.session.write().snapshot(before, None);
        self.session.write().selected = if next.parameters["bays"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["id"] == selected)
        {
            selected
        } else {
            display(&next.parameters["bays"][0]["id"])
        };
        self.cancel_rack();
        self.show(next, true);
    }
    fn change_rack(self, edit: impl FnOnce(&mut Subrack)) {
        let mut r = parameters::decode::<Subrack>(&self.design.peek().parameters).unwrap();
        edit(&mut r);
        self.draft(|p| *p = Design::new(&r).parameters);
        self.apply();
    }
    fn add_bay(mut self) {
        let mut r = parameters::decode::<Subrack>(&self.design.peek().parameters).unwrap();
        let mut b = Subrack::default().bays.remove(0);
        let Some(start) = (0..=79).find(|s| {
            r.bays
                .iter()
                .all(|v| s + 5 <= v.slot || *s >= v.slot + v.slots)
        }) else {
            self.message
                .set("Free five consecutive slots to add a 25 mm bay.".into());
            return;
        };
        let id = loop {
            let mut s = self.session.write();
            s.serial += 1;
            let id = format!("bay{}", s.serial);
            if !r.bays.iter().any(|b| b.id == id) {
                break id;
            }
        };
        b.id = id.clone();
        b.label = id.clone();
        b.slot = start;
        r.bays.push(b);
        self.draft(|p| *p = Design::new(&r).parameters);
        self.apply();
        self.session.write().selected = id;
    }
    pub fn highlight_rack(self, manifest: &Value, bodies: &mut [preview::Body]) {
        let state = self.session.read();
        let d = self.rack_design();
        let Some(bays) = d.parameters["bays"].as_array() else {
            return;
        };
        let id = bays
            .iter()
            .find(|b| b["id"] == state.selected)
            .unwrap_or(&bays[0])["id"]
            .as_str()
            .unwrap();
        let preview = state.layout_draft.as_ref().and_then(|draft| {
            let layout = materialize(draft).ok()?;
            let previous: Design =
                serde_json::from_value(manifest["configuration"].clone()).ok()?;
            let old = materialize(&previous).ok()?;
            if old.document.definitions != layout.document.definitions
                || old.document.instances.len() != layout.document.instances.len()
                || old
                    .document
                    .instances
                    .iter()
                    .zip(&layout.document.instances)
                    .any(|(a, b)| a.id != b.id || a.definition != b.definition)
            {
                return None;
            }
            let poses = layout.document.resolve().ok()?;
            Some((layout.document.instances, poses))
        });
        for body in bodies {
            let Some(name) = manifest["instances"][body.instance.0 as usize]["id"].as_str() else {
                continue;
            };
            if name.split_once('-').is_some_and(|(key, _)| key == id) {
                body.color = [0.1, 0.82, 0.78];
            }
            if let Some((items, poses)) = &preview
                && let Some(i) = items.iter().position(|o| o.id == name)
            {
                body.translation = poses[i].translation().map(|v| v as f32);
            }
        }
    }
}

#[component]
pub fn Configurator(mut editor: Editor, ready: bool, onfork: EventHandler<Design>) -> Element {
    let d = editor.rack_design();
    let p = &d.parameters;
    let bays = p["bays"].as_array().unwrap();
    let state = editor.session.read();
    let dirty = state.layout_draft.is_some();
    let index = bays
        .iter()
        .position(|b| b["id"] == state.selected)
        .unwrap_or(0);
    let count = bays.len();
    let bay = &bays[index];
    let coupon = p["coupon"] == true;
    let layout = materialize(&d);
    let valid = layout.is_ok();
    let fit = &p["fit"];
    let frame = display(&p["frame"]);
    let undo = state.undo.len();
    let redo = state.redo.len();
    let mut cells = [None; 84];
    for (i, b) in bays.iter().enumerate() {
        if let (Some(s), Some(w)) = (b["slot"].as_u64(), b["slots"].as_u64())
            && s < 84
            && w <= 84 - s
        {
            cells[s as usize..(s + w) as usize].fill(Some(i));
        }
    }
    rsx! {
        div {class:"grid min-w-0 gap-3 text-xs",id:"rack","data-undo":"{undo}","data-redo":"{redo}",
            div {class:"join w-full",
                for (value,title) in [(false,"Field study"),(true,"Fit coupon")] {
                    button {class:"btn join-item btn-sm flex-1",class:if value==coupon{"btn-primary"},
                        disabled:dirty,aria_pressed:"{value==coupon}",
                        onclick:move |_|editor.change_rack(|r|r.coupon=value),"{title}"}
                }
            }
            if coupon {
                p { "P1-derived · 60 mm rail, open head, key and slide. Four separate bodies. Field settings retained. No P2 latch." }
            } else {
                label {class:"grid gap-1 font-medium","Frame envelope"
                    select {id:"frame",class:"select select-sm w-full",value:"{frame}",
                        onchange:move |e|editor.draft(|p|p["frame"]=e.value().into()),
                        option {value:"Reinforced3U","Reinforced 3U · 132.5 mm"}
                        option {value:"Printed4U","Printed 4U · 177 mm"}
                    }
                }
                div {class:"grid gap-1",
                    div {class:"flex justify-between font-semibold","84 slots · 420 mm"
                        if let Ok(l)=&layout {span {"{l.report.remaining_slots} free"}}
                    }
                    div {class:"flex h-4 overflow-hidden rounded-sm bg-base-200",aria_hidden:"true",
                        for (j,owner) in cells.into_iter().enumerate() {
                            span {class:"flex-1 border-r border-base-100",class:if j==42{"border-l border-l-base-content"},
                                class:if owner==Some(index){"bg-primary"}else if owner.is_some(){"bg-secondary"}}
                        }
                    }
                    div {class:"flex justify-between opacity-70",span{"0"}span{"210 seam"}span{"420"}}
                }
                div {class:"grid gap-1",
                    for (i,b) in bays.iter().enumerate() {
                        {
                            let id=display(&b["id"]);
                            let label=display(&b["label"]);
                            let extent=layout.as_ref().map(|l|{
                                let a=&l.report.allocations[i];
                                let [lo,hi]=a.interval_mm;
                                format!("{lo}–{hi} · {}",a.guide_x_mm.map_or("filler".into(),|x|format!("X {x}")))
                            }).unwrap_or_else(|_|format!("Bay {}",i+1));
                            rsx!{button {key:"{id}","data-bay":"{id}",aria_pressed:"{index==i}",
                                class:"btn btn-sm h-auto justify-between gap-1 py-1.5",class:if index==i{"btn-primary"},
                                onclick:move |_|editor.session.write().selected=id.clone(),
                                span {class:"min-w-0 truncate","{label}"}span {class:"text-xs font-normal tabular-nums","{extent}"}
                            }}
                        }
                    }
                }
                div {class:"grid grid-cols-2 gap-1",
                    for (delta,text) in [(-1,"−5 mm"),(1,"+5 mm")]{
                        button {class:"btn btn-sm",disabled:dirty,onclick:move |_|editor.change_rack(|r|r.bays[index].slot+=delta),"{text}"}
                    }
                    button {class:"btn btn-sm col-span-2",disabled:dirty||count<2,onclick:move |_|editor.change_rack(|r|r.swap_pack(index,(index+1)%count)),"Swap with next + repack"}
                    button {class:"btn btn-sm",disabled:dirty,onclick:move |_|editor.add_bay(),"Add bay"}
                    button {class:"btn btn-sm",disabled:dirty||count<=1,onclick:move |_|editor.change_rack(|r|{r.bays.remove(index);}),"Remove"}
                }
                div {class:"grid grid-cols-2 gap-2",
                    for (field,title) in [("label","Bay label"),("slot","Start slot · 0–83"),("slots","Width · slots")]{
                        {
                            let text=display(&bay[field]);
                            rsx!{label {class:"grid min-w-0 gap-1",class:if field=="label"{"col-span-2"},"{title}"
                                input {class:"input input-sm w-full",id:"bay-{field}",value:"{text}",
                                    inputmode:if field=="label"{"text"}else{"numeric"},
                                    oninput:move |e|editor.draft(|p|p["bays"][index][field]=if field=="label"{e.value().into()}else{number(e.value())})}
                            }}
                        }
                    }
                    label {class:"grid gap-1","Device · reference"
                        select {class:"select select-sm w-full",id:"device",value:display(&bay["device"]),
                            onchange:move |e|editor.draft(|p|p["bays"][index]["device"]=e.value().into()),
                            for (v,t) in [("Slim12","12 mm"),("Standard20","20 mm"),("Wide26","26 mm"),("Empty","Empty")] {
                                option {value:"{v}","{t}"}
                            }
                        }
                    }
                    label {class:"grid gap-1","Carrier"
                        select {class:"select select-sm w-full",id:"retention",value:display(&bay["retention"]),
                            onchange:move |e|editor.draft(|p|p["bays"][index]["retention"]=e.value().into()),
                            option {value:"S","S · deck"} option {value:"Filler","Filler"}
                            option {disabled:true,"Q/P unavailable"}
                        }
                    }
                }
            }
            fieldset {class:"grid grid-cols-3 gap-1 border-t border-base-300 pt-2",
                legend {class:"font-semibold","Nominal fit · mm"}
                for (field,title,options) in [("channel_dmm","Channel",&[27,28,29][..]),("nut_dmm","Nut",&[57,59,61][..]),("bore_dmm","Bore",&[32,34,36,38][..])]{
                    label {class:"grid min-w-0 gap-1","{title}"
                        select {id:"{field}",class:"select select-sm w-full px-2",value:display(&fit[field]),
                            onchange:move |e|editor.draft(|p|p["fit"][field]=number(e.value())),
                            for v in options {
                                option {value:"{v}",{format!("{:.1}",f64::from(*v)/10.)}}
                            }
                        }
                    }
                }
                label {class:"grid gap-1 col-span-3","Fit record · unverified"
                    input {class:"input input-sm w-full",id:"provenance",value:display(&fit["provenance"]),
                        oninput:move |e|editor.draft(|p|p["fit"]["provenance"]=e.value().into())}
                }
            }
            div {class:"sticky bottom-0 z-10 grid gap-2 bg-base-100 py-1",
            if let Err(issues)=&layout {
                div {role:"alert",class:"text-error wrap-anywhere", "Last valid scene retained."
                    for error in issues {p {"{error.path}: {error.message}"}}
                }
            }
            div {class:"flex flex-wrap gap-1",
                button {class:"btn btn-sm btn-primary",id:"rack-apply",disabled:!dirty||!valid,onclick:move |_|editor.apply(),"Apply"}
                button {class:"btn btn-sm",disabled:!dirty,onclick:move |_|editor.cancel_rack(),"Cancel"}
                button {class:"btn btn-sm",disabled:dirty||undo==0,onclick:move |_|editor.history(false),"Undo"}
                button {class:"btn btn-sm",disabled:dirty||redo==0,onclick:move |_|editor.history(true),"Redo"}
            }
            }
            if let Ok(l)=&layout {
                p {class:"tabular-nums","{l.report.profile} · {l.report.side_clearance_mm} per side · 0.3 above"}
                if !coupon {p {"120 mm opening. Amber bands: bearing and upper studies. Rear capture, insertion, restraint, cable and door clearance unresolved."}}
                button {class:"btn btn-sm h-auto py-2",id:"fork",disabled:!ready,
                    onclick:move |_|if let Ok(l)=materialize(&(editor.design)()){onfork.call(Design::new(&l.document));},
                    "Open as editable assembly"}
                p {"Independent copy. No parameter linkage. Save JSON to keep the source outside this tab."}
            }
        }
    }
}
