use super::Editor;
use dioxus::prelude::*;
use generators::LayoutRecipe;
use generators::gridfinity::{Baseplate, Bin, Layout, Placed};
use parameters::{Design, Parameters, decode};
use serde_json::Value;

pub(crate) fn copy_label(part: &cad_prepare::Part) -> Option<String> {
    part.definition
        .starts_with("bin-")
        .then(|| format!("Bin {}", part.occurrence))
}

// Keep the grabbed cell under the pointer for multi-cell bins. The drag
// selects its bin for preview only until the drop is accepted.
#[derive(Clone, Copy)]
pub(super) struct Drag {
    index: usize,
    dx: i32,
    dy: i32,
}

impl Editor {
    fn grid(self) -> Layout {
        decode(&self.desk.design.read().parameters).expect("accepted grid")
    }
    fn selected_bin(self, l: &Layout) -> Option<usize> {
        let state = self.session.peek();
        if let Some(drag) = state.drag
            && drag.index < l.bins.len()
        {
            return Some(drag.index);
        }
        l.bins
            .iter()
            .position(|p| p.id == state.selected)
            .or_else(|| (!l.bins.is_empty()).then_some(0))
    }
    fn grid_change(mut self, next: Layout) {
        if let Some(error) = next.validate().into_iter().find(|i| !i.warning) {
            self.desk.message.set(error.message);
            return;
        }
        let d = Design::new(&next);
        if d == *self.desk.design.peek() {
            return;
        }
        let selected = self
            .selected_bin(&next)
            .map(|i| next.bins[i].id.clone())
            .unwrap_or_default();
        self.commit(d, selected);
    }
    fn motion(self, f: impl FnOnce(&mut Placed)) {
        let mut l = self.grid();
        if let Some(i) = self.selected_bin(&l) {
            f(&mut l.bins[i]);
            self.grid_change(l);
        }
    }
    fn start_drag(mut self, index: usize, x: i32, y: i32) {
        let p = &self.grid().bins[index];
        self.desk.message.set(String::new());
        self.session.write().drag = Some(Drag {
            index,
            dx: x - p.x,
            dy: y - p.y,
        });
        self.draft_changed();
    }
    fn drag_to(mut self, e: DragEvent, x: i32, y: i32, drop: bool) {
        let Some(drag) = self.session.peek().drag else {
            return;
        };
        e.prevent_default();
        let mut next = self.grid();
        next.bins[drag.index].x = x - drag.dx;
        next.bins[drag.index].y = y - drag.dy;
        if drop {
            self.grid_change(next);
            // Invalid or rejected drops also end the transient preview.
            self.cancel_layout();
        } else {
            let d = Design::new(&next);
            if self.session.peek().draft.as_ref() != Some(&d) {
                self.session.write().draft = Some(d);
                self.draft_changed();
            }
        }
    }
    fn add_bin(mut self, bin: Bin, turns: u8) {
        let mut l = self.grid();
        let (serial, id) = self
            .session
            .peek()
            .next_id("b", |id| l.bins.iter().any(|p| p.id == id));
        l.bins.push(Placed {
            id: id.clone(),
            bin,
            x: 0,
            y: 0,
            turns,
        });
        for y in 0..l.plate.depth {
            for x in 0..l.plate.width {
                let p = l.bins.last_mut().unwrap();
                p.x = x.into();
                p.y = y.into();
                if l.validate().iter().all(|i| i.warning) {
                    if self.commit(Design::new(&l), id) {
                        self.session.write().serial = serial;
                    }
                    return;
                }
            }
        }
        self.session.write().add_failed = true;
    }
    fn modify(self, shared: bool, change: impl Fn(&mut Bin)) {
        let mut l = self.grid();
        if let Some(i) = self.selected_bin(&l) {
            let recipe = l.bins[i].bin.clone();
            for (j, p) in l.bins.iter_mut().enumerate() {
                if i == j || shared && p.bin == recipe {
                    change(&mut p.bin);
                }
            }
            self.grid_change(l);
        }
    }
    pub(crate) fn highlight_grid(self, m: &Value, bodies: &mut [preview::Body]) {
        let state = self.session.read();
        let l = self.grid();
        let id = self.selected_bin(&l).map(|i| l.bins[i].id.as_str());
        let poses = state
            .draft
            .as_ref()
            .filter(|_| m["configuration"] == serde_json::json!(&*self.desk.design.peek()))
            .and_then(|d| cad_documents::materialize(d).ok()?.document.resolve().ok());
        for b in bodies {
            let i = b.instance.0 as usize;
            if id.is_some() && m["instances"][i]["id"].as_str() == id {
                b.color = [0.99, 0.63, 0.14];
            }
            if let Some(p) = poses.as_ref().and_then(|ps| ps.get(i)) {
                b.translation = p.translation().map(|n| n as f32);
                b.rotation = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
                    .map(|v| p.vector(v).map(|n| n as f32));
            }
        }
    }
}

#[component]
pub(crate) fn Grid(mut editor: Editor, ready: bool, onfork: EventHandler<Design>) -> Element {
    let l = editor.grid();
    let state = editor.session.read();
    let mut shared = use_signal(|| false);
    let mut cell = use_signal(|| None::<(i32, i32)>);
    let undo = state.undo.len();
    let redo = state.redo.len();
    let selected = editor.selected_bin(&l);
    let chosen = selected.map(|i| &l.bins[i]);
    let draft = state
        .draft
        .as_ref()
        .and_then(|d| decode::<Layout>(&d.parameters).ok());
    // Hover and keyboard focus only annotate the 2D grid. Dragging also
    // previews a valid pose in 3D and disables export until release.
    let hint = cell().and_then(|(x, y)| {
        let mut next = l.clone();
        let p = next.bins.get_mut(selected?)?;
        if p.covers(x, y) {
            return None;
        }
        p.x = x;
        p.y = y;
        Some(next)
    });
    let draft = draft.as_ref().or(hint.as_ref());
    let ghost = draft.and_then(|d| selected.and_then(|i| d.bins.get(i)));
    let problem = draft
        .as_ref()
        .and_then(|d| d.validate().into_iter().find(|v| !v.warning));
    let (w, h) = (l.plate.width, l.plate.depth);
    let cells = (0..i32::from(h))
        .rev()
        .flat_map(|y| (0..i32::from(w)).map(move |x| (x, y)));
    let expansion = l.expand().unwrap();
    let qty = expansion.text;
    let size = expansion.report["dimensions_mm"]
        .as_array()
        .unwrap()
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join(" × ");
    let filled: u16 = l
        .bins
        .iter()
        .map(|p| u16::from(p.bin.width) * u16::from(p.bin.depth))
        .sum();
    let count = u16::from(w) * u16::from(h);
    let mut choose = move |index: usize| {
        editor.cancel_layout();
        editor.desk.message.set(String::new());
        editor.session.write().selected = editor.grid().bins[index].id.clone();
        editor.desk.selection.set(None);
    };
    rsx! {
        div{id:"grid-editor",class:"grid min-w-0 gap-3 text-xs","data-undo":"{undo}","data-redo":"{redo}",
            strong{"{w} × {h} · {filled}/{count} occupied · {size} mm"}
            p{"Origin (0,0) lower left · +Y up. Drag or use arrows; R turns about the bin centre then snaps its lower-left corner back to the cell."}
            div{class:"cell-map grid gap-1",style:"grid-template-columns: repeat({w},minmax(0,1fr))",
                onmouseleave:move |_|{
                    cell.set(None);
                    if editor.session.peek().draft.is_some(){
                        editor.session.write().draft=None;
                        editor.draft_changed();
                    }
                },
                onkeydown:move |e|{
                    if e.is_composing() || e.modifiers().intersects(Modifiers::CONTROL|Modifiers::META|Modifiers::ALT){return;}
                    cell.set(None);
                    if e.key()==Key::Escape{editor.cancel_layout();editor.desk.message.set(String::new());return;}
                    let (dx,dy)=match e.key(){
                        Key::ArrowUp=>(0,1),Key::ArrowDown=>(0,-1),Key::ArrowLeft=>(-1,0),Key::ArrowRight=>(1,0),
                        Key::Character(k) if k.eq_ignore_ascii_case("r")=>(0,0),_=>return
                    };
                    e.prevent_default();
                    editor.motion(|p|{p.x+=dx;p.y+=dy;if dx==0&&dy==0{p.turns=(p.turns+1)%4;}});
                },
                for (x,y) in cells {
                    {
                        let owner=l.bins.iter().position(|p|p.covers(x,y));
                        let name=owner.map(|i|l.bins[i].id.as_str()).unwrap_or("·");
                        let preview=ghost.is_some_and(|p|p.covers(x,y));
                        let style=if preview && problem.is_some(){"btn-error"}else if preview{"btn-success"}else if owner.is_some()&&owner==selected{"btn-warning"}else if owner.is_some(){"btn-neutral"}else{"btn-outline"};
                        rsx!{
                            button{key:"{x}-{y}",id:"cell-{x}-{y}",class:"btn h-12 min-w-0 flex-col gap-0 overflow-hidden p-0 {style}",
                                aria_label:"Cell {x},{y}: {name}",draggable:"{owner.is_some()}",
                                aria_pressed:owner.is_some()&&owner==selected,
                                onmouseenter:move |_|cell.set(Some((x,y))),
                                onfocus:move |_|cell.set(Some((x,y))),
                                onblur:move |_|cell.set(None),
                                onclick:move |_|{cell.set(None);if let Some(i)=owner{choose(i);}else{editor.motion(|p|{p.x=x;p.y=y;});}},
                                ondragstart:move |_|if let Some(i)=owner{editor.start_drag(i,x,y);},
                                ondragover:move |e|editor.drag_to(e,x,y,false),
                                ondrop:move |e|editor.drag_to(e,x,y,true),
                                ondragend:move |_|{cell.set(None);editor.cancel_layout();},
                                "{name}" span{class:"text-xs font-normal","{x},{y}"}
                            }
                        }
                    }
                }
            }
            div{class:"min-h-8",aria_live:"polite",
                if let Some(e)=problem{span{class:"text-error","{e.message}"}}
                else if let Some(p)=ghost{"Move {p.id} to ({p.x},{p.y})"}
                else if filled==count{"Plate full. Remove a bin or increase the plate width or depth to make room."}
                else if l.bins.is_empty(){"Add a bin to start your layout."}
                else{"Choose a bin, then an empty cell."}
            }
            if let Some(p)=chosen {
                section{class:"bin-controls",
                strong{"Selected: Bin {p.id} · {p.bin.width} × {p.bin.depth} · {p.bin.height} U · {p.bin.columns} × {p.bin.rows} pockets"}
                div{class:"flex flex-wrap gap-1",
                    for (label,dx,dy,angle) in [("Move left",-1,0,180),("Move right",1,0,0),("Move up",0,1,-90),("Move down",0,-1,90)]{
                        button{class:"btn btn-sm btn-square",aria_label:label,title:label,onclick:move |_|editor.motion(|p|{
                            p.x+=dx;p.y+=dy;
                        }),
                            svg{class:"size-4",view_box:"0 0 24 24",fill:"none",stroke:"currentColor",stroke_width:2,stroke_linecap:"round",stroke_linejoin:"round","aria-hidden":"true",
                                path{d:"M4 12h16m-7-7 7 7-7 7",transform:"rotate({angle} 12 12)"}
                            }
                        }
                    }
                    button{class:"btn btn-sm",onclick:move |_|editor.motion(|p|p.turns=(p.turns+1)%4),"Rotate"}
                }
                label{class:"flex items-center gap-2",input{r#type:"checkbox",class:"checkbox checkbox-sm",checked:shared(),onchange:move |e|shared.set(e.checked())}
                    "Edit all identical bins (off: selected only)"}
                div{class:"flex flex-wrap gap-1",
                    for (label,n) in [("Height −",-1),("Height +",1),("Column −",-2),("Column +",2)]{
                        button{class:"btn btn-sm",onclick:move |_|editor.modify(shared(),|b|match n{
                            -1=>b.height-=1,1=>b.height+=1,-2=>b.columns-=1,_=>b.columns+=1,
                        }),"{label}"}
                    }
                    button{class:"btn btn-sm",onclick:move |_|{let l=editor.grid();if let Some(i)=editor.selected_bin(&l){editor.add_bin(l.bins[i].bin.clone(),l.bins[i].turns);}},"Duplicate"}
                    button{class:"btn btn-sm",onclick:move |_|{
                        let mut l=editor.grid();if let Some(i)=editor.selected_bin(&l){l.bins.remove(i);editor.grid_change(l);}
                    },"Remove"}
                }
                }
            }
            h3{"Add a bin"}
            if state.add_failed{
                div{class:"text-error",role:"alert","No space or recipe slot. Remove a bin or enlarge the plate."
                    button{class:"btn btn-sm",onclick:move |_|editor.session.write().add_failed=false,"Dismiss"}
                }
            }
            div{class:"flex flex-wrap gap-1",
                for (width,depth) in [(1,1),(2,1),(1,2)]{
                    button{class:"btn btn-sm",onclick:move |_|editor.add_bin(Bin{width,depth,..Bin::default()},0),"Add {width}×{depth}"}
                }
            }
            h3{"Baseplate · {w} × {h} cells"}
            {crate::printer_fit(editor.desk,l.plate.dimensions())}
            div{class:"grid grid-cols-2 gap-1",role:"group",aria_label:"Plate dimensions",
                for (label,n) in [("Width −",-1),("Width +",1)]{
                    button{class:"btn btn-sm",onclick:move |_|{let mut l=editor.grid();l.plate.width=l.plate.width.saturating_add_signed(n);editor.grid_change(l);},"{label}"}
                }
                for (label,n) in [("Depth −",-1),("Depth +",1)]{
                    button{class:"btn btn-sm",onclick:move |_|{let mut l=editor.grid();l.plate.depth=l.plate.depth.saturating_add_signed(n);editor.grid_change(l);},"{label}"}
                }
            }
            for (name,d) in editor.desk.library.snapshots(&[Bin::ID,Baseplate::ID]){
                button{class:"btn btn-sm h-auto py-1",onclick:move |_|{
                    if d.model==Bin::ID{editor.add_bin(decode(&d.parameters).unwrap(),0);}
                    else{let mut l=editor.grid();l.plate=decode::<Baseplate>(&d.parameters).unwrap();editor.grid_change(l);}
                },"Copy {name} · {d.model} snapshot"}
            }
            div{class:"join",
                button{class:"btn btn-sm join-item",disabled:state.pending()||undo==0,onclick:move |_|editor.history(false),"Undo"}
                button{class:"btn btn-sm join-item",disabled:state.pending()||redo==0,onclick:move |_|editor.history(true),"Redo"}
            }
            h3{"Inventory and assembly"}
            button{id:"grid-fork",class:"btn btn-sm",disabled:!ready,onclick:move |_|{
                if let Ok(e)=cad_documents::materialize(&(editor.desk.design)()){onfork.call(Design::new(&e.document));}
            },"Open as editable assembly"}
            pre{class:"whitespace-pre-wrap","{qty}"}
        }
    }
}
