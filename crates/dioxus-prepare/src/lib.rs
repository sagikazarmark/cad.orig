//! A single manufacturing session. The host owns the job and persistence.
use cad_prepare::{LIMIT, Plan, Profile, Stock, mm};
use dioxus::{prelude::*, web::WebEventExt};
use dioxus_viewport::{Geometry, Projection, Viewport};
use std::{collections::BTreeMap, rc::Rc};
use wasm_bindgen::JsCast;

/// Immutable inputs for one opening. Allocate a fresh mount on every open,
/// even if another project has the same document ID and revision.
#[derive(Clone, PartialEq)]
pub struct Source {
    mount: u64,
    document: String,
    revision: u32,
    stock: Stock,
    initial: Option<Plan>,
    labels: BTreeMap<String, String>,
}

impl Source {
    pub fn new(
        mount: u64,
        document: String,
        revision: u32,
        stock: Stock,
        initial: Option<Plan>,
    ) -> Result<Self, String> {
        if document.is_empty()
            || revision == 0
            || !(1..=LIMIT).contains(&stock.parts.len())
            || !stock
                .parts
                .iter()
                .all(|p| p.size.iter().all(|n| (1..=200_000_000).contains(n)))
            || Plan::seed(&stock, document.clone(), revision)
                .check()
                .is_err()
        {
            return Err("Invalid manufacturing response".into());
        }
        if let Some(plan) = &initial {
            plan.check()?;
            if plan.document != document {
                return Err("Plan belongs to another document".into());
            }
        }
        Ok(Self {
            mount,
            document,
            revision,
            stock,
            initial,
            labels: BTreeMap::new(),
        })
    }

    /// Occurrences are unique within accepted stock. Extra copies keep the
    /// same occurrence and have their own visible copy number.
    pub fn with_labels(mut self, label: impl Fn(&cad_prepare::Part) -> Option<String>) -> Self {
        for part in &self.stock.parts {
            if let Some(text) = label(part).filter(|s| !s.trim().is_empty()) {
                self.labels.insert(part.occurrence.clone(), text);
            }
        }
        self
    }

    fn label(&self, item: &cad_prepare::Copy) -> String {
        self.stock
            .part(item)
            .and_then(|part| self.labels.get(&part.occurrence))
            .cloned()
            .unwrap_or_else(|| part_name(&item.occurrence))
    }
}

fn part_name(occurrence: &str) -> String {
    let name = occurrence
        .strip_suffix(":1")
        .unwrap_or(occurrence)
        .replace('_', " ");
    let mut chars = name.chars();
    chars
        .next()
        .map(|c| format!("{}{}", c.to_uppercase(), chars.as_str()))
        .unwrap_or_default()
}

#[derive(Clone, PartialEq)]
pub enum Availability {
    Ready,
    Busy(String),
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Persistence {
    #[default]
    Memory,
    Saved,
    Failed,
}

/// Bind callbacks to this specific opening and recheck the active source
/// before acting. A successful save means the project accepted the plan;
/// the host reports local storage progress separately.
#[derive(Clone, Copy, PartialEq)]
pub struct Actions {
    pub preview: Callback<(), Option<Rc<preview::Scene>>>,
    pub save: Callback<(Plan, bool), Result<(), String>>,
    pub delete: Callback<Plan, Result<(), String>>,
    pub backup: Callback<()>,
    pub rescue: Callback<(), Result<(), String>>,
    pub export: Callback<(Plan, Option<u32>)>,
    pub close: Callback<()>,
}

struct Drag {
    pointer: i32,
    start: [i32; 2],
    xy: [i64; 2],
    scale: [f64; 2],
    before: Plan,
}
struct Session {
    stock: Stock,
    document: String,
    revision: u32,
    plan: Plan,
    saved: Plan,
    has_saved: bool,
    undo: Vec<Plan>,
    redo: Vec<Plan>,
    plate: u32,
    index: usize,
    drag: Option<Drag>,
    notice: String,
    fields: u32,
    draft: bool,
    quantity: Option<String>,
    last_download: Option<(Plan, Option<u32>)>,
    acknowledged: bool,
    preview: bool,
}
impl Session {
    fn new(source: &Source) -> Self {
        let stock = source.stock.clone();
        let document = source.document.clone();
        let revision = source.revision;
        let existing = source.initial.clone();
        let has_saved = existing.is_some();
        let plan = existing.unwrap_or_else(|| Plan::seed(&stock, document.clone(), revision));
        Self {
            stock,
            document,
            revision,
            saved: plan.clone(),
            has_saved,
            plate: plan.plates[0],
            plan,
            undo: vec![],
            redo: vec![],
            index: 0,
            drag: None,
            notice: String::new(),
            fields: 0,
            draft: false,
            quantity: None,
            last_download: None,
            acknowledged: false,
            preview: false,
        }
    }
    fn current(&self) -> bool {
        self.plan
            .matches(&self.stock, &self.document, self.revision)
    }
    // Preview the same transaction the review button will apply. A
    // replacement has a fresh copy ID even if its occurrence is unchanged.
    fn review(&self) -> Result<String, String> {
        let mut next = self.plan.clone();
        next.review_source(&self.stock, self.revision, true)?;
        let kept = next
            .copies
            .iter()
            .filter(|c| c.id < self.plan.next_copy)
            .count();
        let removed = self.plan.copies.len() - kept;
        let added = next.copies.len() - kept;
        let reset =
            next.copies
                .iter()
                .filter(|c| {
                    self.plan.copies.iter().any(|old| {
                        old.id == c.id && old.plate.is_some() && old.geometry != c.geometry
                    })
                })
                .count();
        let copies = if kept == 1 { "copy" } else { "copies" };
        let placements = if reset == 1 {
            "placement"
        } else {
            "placements"
        };
        let excluded = next.copies.iter().filter(|c| !c.included).count();
        Ok(format!(
            "Keep {kept} {copies} · reset {reset} {placements} · {excluded} excluded · remove {removed} · add {added} unplaced"
        ))
    }
    fn refresh(&mut self) {
        self.acknowledged = false;
        self.preview = false;
        if !self.plan.plates.contains(&self.plate) {
            self.plate = self.plan.plates[0]
        }
        self.index = self.index.min(self.plan.copies.len() - 1);
        self.notice.clear();
        self.fields += 1;
        self.quantity = None;
        self.draft = false;
    }
    fn record(&mut self, old: Plan) {
        if old != self.plan {
            if self.undo.len() == 64 {
                self.undo.remove(0);
            }
            self.undo.push(old);
            self.redo.clear();
        }
        self.follow_copy()
    }
    fn follow_copy(&mut self) {
        self.refresh();
        if let Some(plate) = self.plan.copies[self.index].plate {
            self.plate = plate;
        }
    }
    fn show_plate(&mut self, plate: u32) {
        self.plate = plate;
        if let Some(i) = self.plan.copies.iter().position(|c| c.plate == Some(plate)) {
            self.index = i;
        }
        self.refresh();
    }
    fn edit(&mut self, f: impl FnOnce(&mut Self) -> Result<(), String>) {
        if self.drag.is_some() {
            return;
        }
        let before = self.plan.clone();
        let selection = (self.index, self.plate);
        if let Err(e) = f(self).and_then(|_| self.plan.check()) {
            self.plan = before;
            (self.index, self.plate) = selection;
            self.notice = e;
        } else {
            self.record(before)
        }
    }
    fn history(&mut self, redo: bool) {
        self.cancel();
        let next = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some(p) = next {
            let old = std::mem::replace(&mut self.plan, p);
            if redo {
                self.undo.push(old)
            } else {
                self.redo.push(old)
            }
            self.follow_copy()
        }
    }
    fn cancel(&mut self) {
        if let Some(d) = self.drag.take() {
            self.plan = d.before
        }
        self.refresh()
    }
    fn cancel_pointer(&mut self, e: PointerEvent) {
        if self
            .drag
            .as_ref()
            .is_some_and(|d| d.pointer == e.data().as_web_event().pointer_id())
        {
            self.cancel();
        }
    }
    fn select(&mut self, i: usize) {
        self.index = i;
        if let Some(p) = self.plan.copies[i].plate {
            self.plate = p
        }
        self.refresh()
    }
    fn turn(&mut self) {
        self.edit(|s| {
            let c = &mut s.plan.copies[s.index];
            if c.locked || !c.included {
                return Err("Unlock and include this copy first".into());
            }
            c.turn = (c.turn + 1) % 4;
            if c.allowed & (1 << c.turn) == 0 {
                return Err("Enable quarter turns first".into());
            }
            Ok(())
        })
    }
    fn begin(&mut self, i: usize, e: PointerEvent) {
        // Browsers can still deliver pointerdown to a disabled button.
        if self.drag.is_some() || self.draft || self.preview || !self.current() {
            return;
        }
        self.select(i);
        let c = &self.plan.copies[i];
        let ev = e.data().as_web_event();
        if ev.button() != 0 || c.locked {
            return;
        }
        let doc = web_sys::window().unwrap().document().unwrap();
        let bed = doc.get_element_by_id("bed").unwrap();
        let rect = bed.get_bounding_client_rect();
        if bed.set_pointer_capture(ev.pointer_id()).is_err() {
            return;
        }
        let [w, h, _] = self.plan.profile.bed;
        self.drag = Some(Drag {
            pointer: ev.pointer_id(),
            start: [ev.client_x(), ev.client_y()],
            xy: c.xy,
            scale: [w as f64 / rect.width(), h as f64 / rect.height()],
            before: self.plan.clone(),
        });
    }
    fn motion(&mut self, e: PointerEvent, release: bool) {
        let ev = e.data().as_web_event();
        let Some(d) = self.drag.as_ref().filter(|d| d.pointer == ev.pointer_id()) else {
            return;
        };
        let delta = [ev.client_x() - d.start[0], d.start[1] - ev.client_y()];
        self.plan.copies[self.index].xy = std::array::from_fn(|j| {
            (d.xy[j] + (delta[j] as f64 * d.scale[j]).round() as i64).clamp(-2_000_000, 2_000_000)
        });
        if release {
            let old = self.drag.take().unwrap().before;
            self.record(old)
        }
    }
    fn save(&mut self, actions: Actions, local: bool) {
        if self.quantity.is_some() {
            self.notice = "Set quantity or press Escape before saving.".into();
            return;
        }
        if self.draft || self.drag.is_some() || !self.current() {
            return;
        }
        match actions.save.call((self.plan.clone(), local)) {
            Ok(()) => {
                self.has_saved = true;
                self.saved = self.plan.clone();
                self.notice.clear()
            }
            Err(e) => self.notice = e,
        }
    }
    fn delete_saved(&mut self, actions: Actions) {
        if !self.has_saved
            || self.plan != self.saved
            || self.draft
            || self.drag.is_some()
            || !web_sys::window()
                .unwrap()
                .confirm_with_message(
                    "Delete this document’s saved plan? Undo and Save plan to restore it.",
                )
                .unwrap_or(false)
        {
            return;
        }
        if let Err(e) = actions.delete.call(self.saved.clone()) {
            self.notice = e;
            return;
        }
        self.has_saved = false;
        self.saved = Plan::seed(&self.stock, self.document.clone(), self.revision);
        let old = std::mem::replace(&mut self.plan, self.saved.clone());
        self.record(old);
        self.notice = "Plan deleted · design retained".into();
    }
    fn geometry(&self, actions: Actions) -> Option<Geometry> {
        let base = actions.preview.call(())?;
        let mut bodies = vec![];
        for (i, c) in self
            .plan
            .copies
            .iter()
            .enumerate()
            .filter(|(_, c)| c.plate == Some(self.plate))
        {
            // During review show the same matching copies as the flat bed.
            let Some(part) = self.stock.part(c) else {
                continue;
            };
            let mut b = base.bodies().get(part.instance)?.clone();
            let m = part.matrix(c).map(|v| v as f32);
            b.rotation = std::array::from_fn(|j| m[3 * j..3 * j + 3].try_into().unwrap());
            b.translation = m[9..].try_into().unwrap();
            b.instance = preview::InstanceId(c.id);
            if self.index == i {
                b.color = [0.06, 0.72, 0.65]
            }
            bodies.push(b)
        }
        if bodies.is_empty() {
            return None;
        }
        preview::Scene::new(bodies).ok().map(Geometry::from)
    }
}

fn position([x, y, w, h]: [i64; 4], bed: [i64; 3]) -> String {
    let a = 100. / bed[0] as f64;
    let b = 100. / bed[1] as f64;
    format!(
        "left:{}%;bottom:{}%;width:{}%;height:{}%",
        x as f64 * a,
        y as f64 * b,
        w as f64 * a,
        h as f64 * b
    )
}

fn editing_field() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .is_some_and(|e| {
            e.matches("input[type=number],input[type=text],textarea")
                .unwrap_or(false)
        })
}

fn focus_printer() {
    focus_control("printer");
}

fn focus_control(id: &str) {
    if let Some(printer) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = printer.focus();
    }
}

fn use_plan_warning(state: Signal<Session>) {
    let listener = use_hook(move || {
        let window = web_sys::window().unwrap();
        let warn = wasm_bindgen::closure::Closure::<dyn Fn(web_sys::BeforeUnloadEvent)>::new(
            move |e: web_sys::BeforeUnloadEvent| {
                let s = state.peek();
                if s.plan != s.saved || s.draft {
                    e.prevent_default();
                    e.set_return_value("true");
                }
            },
        );
        window
            .add_event_listener_with_callback("beforeunload", warn.as_ref().unchecked_ref())
            .unwrap();
        Rc::new((window, warn))
    });
    use_drop(move || {
        listener
            .0
            .remove_event_listener_with_callback(
                "beforeunload",
                listener.1.as_ref().unchecked_ref(),
            )
            .unwrap()
    });
}

#[component]
pub fn Workspace(
    source: Rc<Source>,
    actions: Actions,
    availability: Availability,
    project_status: Option<String>,
    #[props(default)] persistence: Persistence,
    project_name: Option<Signal<String>>,
    #[props(default)] identity: String,
    conflict: Option<String>,
    check_pairs: Option<EventHandler<()>>,
    #[props(default)] fit_clear: bool,
    #[props(default)] feedback: String,
    #[props(default)] download_only: bool,
    reserved_views: u32,
    budget_mib: u32,
) -> Element {
    rsx! {
        for mount in [source.mount] {
            PlanEditor { key: "{mount}", source:source.clone(), actions, availability: availability.clone(),
                project_status: project_status.clone(), persistence, project_name, reserved_views, budget_mib,download_only,identity:identity.clone(),feedback:feedback.clone(),conflict:conflict.clone(),check_pairs,fit_clear }
        }
    }
}

#[component]
fn PlanEditor(
    source: Rc<Source>,
    actions: Actions,
    availability: Availability,
    project_status: Option<String>,
    persistence: Persistence,
    project_name: Option<Signal<String>>,
    identity: String,
    conflict: Option<String>,
    check_pairs: Option<EventHandler<()>>,
    fit_clear: bool,
    feedback: String,
    download_only: bool,
    reserved_views: u32,
    budget_mib: u32,
) -> Element {
    let mut state = use_signal(|| Session::new(&source));
    use_plan_warning(state);
    let mut perspective = use_signal(|| false);
    let mut pane = use_signal(|| "Placement");
    let mut part_only = use_signal(|| false);
    let mut zoom = use_signal(|| false);
    let mut overview = use_signal(|| false);
    let mut follow = use_signal(|| 0u32);
    use_effect(move || {
        follow();
        let enlarged = zoom();
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let Some(view) = doc.get_element_by_id("bed-window") else {
            return;
        };
        let selected = doc
            .query_selector("#bed button[aria-pressed=true]")
            .ok()
            .flatten();
        if let Some(target) = selected
            .filter(|_| enlarged)
            .or_else(|| doc.get_element_by_id("bed"))
        {
            let a = target.get_bounding_client_rect();
            let b = view.get_bounding_client_rect();
            view.set_scroll_left(
                view.scroll_left() + (a.x() - b.x() + (a.width() - b.width()) / 2.) as i32,
            );
            view.set_scroll_top(
                view.scroll_top() + (a.y() - b.y() + (a.height() - b.height()) / 2.) as i32,
            );
        }
    });
    use_effect(move || {
        let _ = pane();
        if let Some(workspace) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("workspace"))
        {
            workspace.set_scroll_top(0);
            if let Some(parent) = workspace.parent_element() {
                parent.set_scroll_top(0)
            }
        }
    });
    let mut tools = use_signal(|| false);
    let mut attempted = use_signal(|| false);
    let copy_label = |item: &cad_prepare::Copy| source.label(item);
    let s = state.read();
    let p = &s.plan;
    let profile = &p.profile;
    let bed = profile.bed;
    let [width, depth, height] = bed.map(mm);
    let [uw, uh] = [profile.usable()[2], profile.usable()[3]].map(mm);
    let i = s.index;
    let c = &p.copies[i];
    let plate = s.plate;
    let missing = p
        .copies
        .iter()
        .filter(|c| c.included && c.plate.is_none())
        .count();
    let qty = p.copies.iter().filter(|c| c.included).count();
    let requested = p
        .copies
        .iter()
        .filter(|item| item.occurrence == c.occurrence && item.included)
        .count();
    let placed = p.copies.iter().filter(|c| c.plate == Some(plate)).count();
    let current = s.current();
    let check = p.import_check(&s.stock, None);
    let errors = &check.source_errors;
    // Keep export validation intact. Only suppress redundant placement
    // messages for a fresh plan whose individual parts fit the profile.
    let waiting = !attempted()
        && current
        && missing > 0
        // One issue per unplaced copy and one if all beds are empty. Retain
        // additional issues, such as a changed set of coupon specimens.
        && errors.len() == missing + usize::from(missing==qty)
        && p.copies.iter().filter(|c| c.included && c.plate.is_none()).all(|c| {
            s.stock
                .part(c)
                .is_some_and(|part| part.placement_blocker(c, profile).is_none())
        });
    let risk = check.hazardous(None);
    let shift = check
        .plates
        .iter()
        .find(|r| r.plate == plate)
        .map_or([0.; 2], |r| r.shift_mm);
    let preview = s.preview;
    let off_plate = c.plate.is_some_and(|id| id != plate);
    // A transfer failure still leaves the measured plan available for recovery.
    let can_export = availability == Availability::Ready;
    let free = !matches!(availability, Availability::Busy(_));
    let quantity_pending = s.quantity.is_some();
    let fields_enabled = free && current && !quantity_pending;
    let busy = s.drag.is_some() || s.draft || !free;
    let disabled = busy || !current;
    let dirty = *p != s.saved || s.draft;
    let arrange_first = current && (missing > 0 || !errors.is_empty());
    let plate_blocked = !can_export
        || disabled
        || missing > 0
        || !p.errors(&s.stock, Some(plate)).is_empty()
        || check.hazardous(Some(plate)) && !s.acknowledged;
    let status = project_status.as_deref().unwrap_or("Standalone · unsaved");
    let locked = c.locked || !c.included;
    let back = move |_| {
        if dirty
            && !web_sys::window()
                .unwrap()
                .confirm_with_message("Discard unsaved plan changes?")
                .unwrap_or(false)
        {
            return;
        }
        actions.close.call(())
    };
    let mut export = move |only: Option<u32>| {
        let s = state.peek();
        let check = s.plan.import_check(&s.stock, only);
        if !can_export
            || missing > 0
            || !s.current()
            || s.draft
            || s.drag.is_some()
            || !check.source_errors.is_empty()
            || check.hazardous(only) && !s.acknowledged
        {
            return;
        }
        let plan = s.plan.clone();
        drop(s);
        state.write().last_download = Some((plan.clone(), only));
        actions.export.call((plan, only));
    };
    rsx! {
        section {id:"workspace", aria_label:"Prepare", tabindex:"-1","data-pane":pane(),"data-overview":overview(),
            onmounted:move |e|async move{let _=e.set_focus(true).await;},
            onkeydown:move |e|{
                if e.is_composing(){return}
                if e.key()==Key::Escape{e.prevent_default();state.write().cancel();return}
                if e.modifiers().intersects(Modifiers::CONTROL|Modifiers::META){
                    match e.key().to_string().to_lowercase().as_str(){
                        "s"=>{e.prevent_default();if free && !download_only {state.write().save(actions,true)}}
                        "z" if !editing_field()=>{
                            e.prevent_default();
                            if !busy {state.write().history(e.modifiers().contains(Modifiers::SHIFT))}
                        }
                        _=>()
                    }
                }
            },
            div {class:"prepare-tools flex flex-wrap items-center gap-2 border-b border-base-300 bg-base-100 px-4 py-3","data-expanded":tools()||s.draft,
                button{class:"btn btn-ghost",disabled:!free,onclick:back,"← Design"}
                div{class:"prep-source",h1{class:"text-lg font-bold","Prepare"} strong{"{identity}"}}
                button{class:"btn btn-sm prep-more",aria_expanded:tools(),onclick:move |_|tools.toggle(),if tools(){"Less"}else{"Plan tools"}}
                div{class:"printer-summary",
                    div{strong{"{profile.name}"} p{class:"text-xs","{width} × {depth} mm · Gap "{mm(profile.gap).to_string()}" mm"}}
                    button{class:"btn btn-sm",disabled,onclick:move |_|{pane.set("Printer");focus_printer();},"Change printer"}
                }
                div{class:"arrangement-actions flex flex-wrap gap-2",
                button{id:"arrange",class:"btn",class:if arrange_first{"btn-primary"},disabled,onclick:move |_|{attempted.set(true);state.write().edit(|s|s.plan.arrange(&s.stock,None));},"Arrange all"}
                if !plate_blocked {
                    button{class:"skip-download btn",onclick:move |_|{
                        pane.set("Export");
                        let cb=wasm_bindgen::closure::Closure::once_into_js(||focus_control("export-plate"));
                        let _=web_sys::window().unwrap().request_animation_frame(cb.unchecked_ref());
                    },"Go to download"}
                }
                button{class:"btn",disabled,onclick:move |_|{attempted.set(true);state.write().edit(|s|s.plan.arrange(&s.stock,Some(plate)));},"Arrange current"}
                }
                div{class:"plan-actions flex flex-wrap gap-2",
                button{id:"plan-undo",class:"btn",disabled:busy||s.undo.is_empty(),onclick:move |_|state.write().history(false),"Undo"}
                button{class:"btn",disabled:busy||s.redo.is_empty(),onclick:move |_|state.write().history(true),"Redo"}
                button{class:"btn",disabled:!free||(!s.draft&&s.drag.is_none()),onclick:move |_|state.write().cancel(),"Cancel draft"}
                }
                span {class:"ml-auto text-xs",role:"status","Design: {status}"
                    if dirty{" · Plan unsaved"}else if s.has_saved && persistence==Persistence::Saved{" · Plan saved locally"}else if s.has_saved{" · Plan in memory"}else{" · Temporary plan"}}
                if persistence==Persistence::Failed && !download_only && project_status.is_some(){
                    div{class:"recovery-actions",role:"alert",
                        "Local save failed. Keep this tab open."
                        button{class:"btn",disabled:dirty||busy,onclick:move |_|{if let Err(e)=actions.rescue.call(()){state.write().notice=e}},"Save as separate project"}
                        button{class:"btn",disabled:dirty||busy,onclick:move |_|{state.write().last_download=None;actions.backup.call(())},"Download rescue backup"}
                    }
                }
                if !download_only {
                    if project_status.is_none() && let Some(mut name)=project_name {
                        details{class:"plan-name text-sm",
                        summary{"Project name"}
                        label{"Project name"
                            input{id:"plan-name",class:"input input-sm w-full",value:"{name}",disabled:busy,
                                aria_invalid:name.read().trim().is_empty()||name.read().len()>128,
                                oninput:move |e|name.set(e.value())}
                            if name.read().trim().is_empty()||name.read().len()>128{
                                span{role:"alert","Use 1–128 UTF-8 bytes."}
                            }
                        }}
                    }
                    button{id:"save-plan",class:"btn",class:if !arrange_first && current && dirty && plate_blocked{"btn-primary"},disabled,onclick:move |_|state.write().save(actions,true),"Save plan"}
                }
                if download_only {
                    span{class:"text-xs","Download plates before leaving. Layouts are temporary."}
                }else if project_status.is_none(){
                    button{class:"btn",disabled,onclick:move |_|state.write().save(actions,false),"Create session project"}
                }else{
                    button{class:"btn",disabled:dirty||busy,onclick:move |_|{state.write().last_download=None;actions.backup.call(())},"Private backup"}
                }
            }
            if !feedback.is_empty() && s.last_download.is_none(){
                p{role:"status",class:"download-receipt wrap-anywhere","{feedback}"}
            }
            if !current{
                div{class:"alert alert-warning m-4",
                    div {
                        if p.revision==s.revision {
                            strong {"Saved quantities · review placement."}
                            p {"This copy needs a new layout. Keep quantities for matching parts or reset changed parts."}
                        }else{
                            strong {"Source changed. Review before export."}
                            p {"Previous plan r{p.revision} · design r{s.revision}. Keep quantities for matching occurrences. Changed geometry needs a new placement."}
                        }
                        p {id:"copy-review",class:"font-semibold tabular-nums",{s.review().unwrap_or_else(|e|e)}}
                    }
                    button{class:"btn btn-primary",disabled:busy,onclick:move |_|state.write().edit(|s|s.plan.review_source(&s.stock,s.revision,true)),"Review and reconcile"}
                    button{class:"btn",disabled:busy,onclick:move |_|state.write().edit(|s|s.plan.reconcile(&s.stock,s.revision)),"Reset changed parts to one"}
                }
            }
            div{class:"prep-grid",
                div{class:"space-y-3 rounded-box bg-base-100 p-4",
                    div{class:"printer-fields grid gap-2",
                    h2{class:"font-bold","Printer · mm"}
                    select{id:"printer",class:"select w-full",aria_label:"Printer",disabled,value:"{profile.name}",
                        onchange:move |e|state.write().edit(|s|{
                            s.plan.profile=match e.value().as_str(){
                                "Generic"=>Profile::rectangular("Generic",[220000,220000,250000]),
                                "Custom"=>Profile{name:"Custom".into(),..s.plan.profile.clone()},
                                _=>Profile::default()
                            };Ok(())
                        }),
                        for name in ["Bambu Lab A1","Generic","Custom"]{option{value:name,selected:profile.name==name,"{name}"}}
                    }
                    p{class:"text-xs","{width} × {depth} × {height} · usable {uw} × {uh}"}
                    fieldset{class:"grid grid-cols-2 gap-2",disabled:!fields_enabled,
                        for (j,title) in ["Width","Depth","Height","Edge","Gap"].into_iter().enumerate(){
                            if j>=3||profile.name=="Custom"{
                                Field{key:"bed-{s.fields}-{j}",state,j,title,value:[width,depth,height,mm(profile.edge),mm(profile.gap)][j]}
                            }
                        }
                    }
                    if profile.name=="Custom"{
                        details{
                            summary{class:"cursor-pointer","Printable area & exclusions"}
                            fieldset{class:"grid grid-cols-2 gap-2",disabled:!fields_enabled,
                                for (j,title) in ["Min X","Min Y","Span X","Span Y"].into_iter().enumerate(){
                                    Field{key:"bounds-{s.fields}-{j}",state,j:7+j,title,value:mm(profile.printable[j])}
                                }
                            }
                            for (k,r) in profile.keepouts.iter().enumerate(){
                                fieldset{class:"grid grid-cols-2 gap-2",disabled:!fields_enabled,
                                    for (j,title) in ["X","Y","Width","Depth"].into_iter().enumerate(){
                                        Field{key:"ko-{s.fields}-{k}-{j}",state,j:11+k*4+j,title,value:mm(r[j])}
                                    }
                                button{class:"btn btn-sm",disabled,onclick:move |_|state.write().edit(|s|{s.plan.profile.keepouts.remove(k);Ok(())}),"Delete"}
                                }
                            }
                            button{class:"btn btn-sm mt-2",disabled,onclick:move |_|state.write().edit(|s|{
                                s.plan.profile.keepouts.push([0,0,10000.min(bed[0]),10000.min(bed[1])]);Ok(())
                            }),"Add exclusion"}
                        }
                    }
                    }
                    div{class:"copy-list",
                    h2{class:"border-t border-base-300 pt-3 font-bold",if !current {"Previous plan · "}"Copies · {qty} included / {p.copies.len()}"}
                    if current && !s.stock.coupon{
                        {let multi=s.stock.parts.len()>1;
                        let sets=multi&&!part_only();
                        let counts=s.stock.parts.iter().map(|part|{
                            let count=p.copies.iter().filter(|copy|copy.included&&copy.occurrence==part.occurrence).count();
                            (source.labels.get(&part.occurrence).cloned().unwrap_or_else(||part_name(&part.occurrence)),count)
                        }).collect::<Vec<_>>();
                        let mixed=sets && counts.iter().any(|(_,count)|*count!=requested);
                        rsx!{
                            if multi {
                                label{class:"grid gap-1 text-sm","Quantity for"
                                    select{id:"quantity-scope",class:"select select-sm w-full",disabled,
                                        onchange:move |e|part_only.set(e.value()=="part"),
                                        option{value:"sets",selected:sets,"Complete sets"}
                                        option{value:"part",selected:!sets,"Selected part only"}
                                    }
                                }
                                p{class:"text-sm wrap-anywhere",role:"status",{counts.iter().map(|(name,n)|format!("{n} × {name}")).collect::<Vec<_>>().join(" · ")}}
                            }
                            Quantity{state,disabled:!free||s.drag.is_some()||(s.draft&&!quantity_pending),index:i,requested:(!mixed).then_some(requested),sets,label:copy_label(c)}
                        }}
                    }
                    if s.stock.parts.iter().any(|part|part.restricted) {
                        p {id:"restricted-stock",class:"text-sm font-semibold","Restricted parts cannot be exported on any plate. Changing printers will not remove this restriction."}
                    }
                    div{class:"space-y-1",
                        for (k,item) in p.copies.iter().enumerate(){
                            button{key:"list-{item.id}",class:"prep-row",aria_pressed:"{!off_plate && i==k}",disabled:busy,
                                onclick:move |_|{state.write().select(k);pane.set("Placement");follow+=1;},
                                span{"#{item.id} · "{copy_label(item)}}
                                if item.locked{" ⚿"}
                                span{class:"ml-auto text-xs",if let Some(id)=item.plate{"P{id} · {u16::from(item.turn)*90}°"}else if item.included{"Unplaced"}else{"Excluded"}}
                            }
                        }
                    }
                    if missing>0 && !waiting{h3{class:"font-semibold","Unplaced · {missing}"}}
                    }
                }
                div{class:"min-w-0",
                    if !current {
                        {let matches=p.copies.iter().filter(|c|c.plate==Some(plate) && s.stock.part(c).is_some()).count();
                        rsx!{p {class:"mb-2 text-sm","{matches} of {placed} previous placements match this plate. Review and reconcile to update quantities."}}}
                    }
                    div{class:"plate-tools mb-3 flex flex-wrap items-center gap-1",
                        for &id in &p.plates{
                            button{class:"btn btn-sm",aria_pressed:"{id==plate}",disabled:busy,onclick:move |_|state.write().show_plate(id),
                                "Plate {id} · " {p.copies.iter().filter(|c|c.plate==Some(id)&&s.stock.part(c).is_some()).count().to_string()}}
                        }
                        button{class:"btn btn-sm",disabled,onclick:move |_|{
                            let mut s=state.write();
                            let mut added=None;
                            s.edit(|s|{added=Some(s.plan.add_plate()?);Ok(())});
                            if let Some(id)=added && s.plan.plates.contains(&id){s.show_plate(id);}
                        },"+ Plate"}
                        button{class:"btn btn-sm remove-empty",disabled:disabled||placed!=0||p.plates.len()==1,onclick:move |_|state.write().edit(|s|{
                            s.plan.plates.retain(|&id|id!=plate);Ok(())
                        }),"Remove empty"}
                        if !perspective(){button{class:"btn btn-sm",title:"Zoom bed",aria_pressed:zoom(),disabled:busy,onclick:move |_|zoom.toggle(),if zoom(){"Fit bed"}else{"Zoom to copy"}}}
                        button{class:"btn btn-sm ml-auto",disabled:busy||preview,onclick:move |_|perspective.toggle(),if perspective(){"Bed view"}else{"Perspective"}}
                        if !perspective(){button{class:"toggle-bed btn btn-sm",aria_expanded:overview(),onclick:move |_|overview.toggle(),if overview(){"Hide bed"}else{"Show bed"}}}
                    }
                    if perspective(){
                        if let Some(geometry)=s.geometry(actions){
                            div{class:"relative h-[60dvh] rounded-box bg-base-100",
                                "data-copies":geometry.0.bodies().len().to_string(),
                                "data-triangles":geometry.0.bodies().iter().map(|b|b.mesh.triangles.len()).sum::<usize>().to_string(),
                                Viewport{mesh:geometry.clone(),projection:Projection::Perspective,show_edges:true,whole_part:true,
                                    label:"Prepare perspective",
                                    appearance:dioxus_viewport::Appearance{
                                        views:reserved_views,budget_mib,..Default::default()
                                    },
                                    onselect:move |h:Option<preview::Hit>|{
                                        if let Some(h)=h{
                                            let mut s=state.write();
                                            if !s.draft && s.drag.is_none() && let Some(i)=s.plan.copies.iter().position(|c|c.id==h.instance.0){s.select(i)}
                                        }
                                    }}
                            }
                        } else {
                            p {class:"p-4","No copies available to preview on this plate."}
                        }
                    }else{
                        div{id:"bed-window",class:"bed-window","data-zoom":zoom(),
                        div{id:"bed",class:"prep-bed",style:"aspect-ratio:{width}/{depth};width:min(100%,{width/depth*57.}dvh);--mobile-bed:{width/depth*31.}dvh",
                            min_width:if zoom(){format!("{}%",s.stock.part(c).map_or(200.,|part|(width/mm(part.extent(c.turn)[0])*24.).clamp(200.,1000.)))}else{"0".into()},
                            onpointermove:move |e|{if state.peek().drag.is_some(){state.write().motion(e,false)}},
                            onpointerup:move |e|state.write().motion(e,true),
                            onpointercancel:move |e|state.write().cancel_pointer(e),
                            onlostpointercapture:move |e|state.write().cancel_pointer(e),
                            div{class:"absolute border border-slate-400",style:position(profile.printable,bed)}
                            div{class:"prep-usable",style:position(profile.usable(),bed)}
                            for &rect in &profile.keepouts{div{class:"prep-exclusion",style:position(rect,bed)}}
                            for (k,item) in p.copies.iter().enumerate().filter(|(_,c)|c.plate==Some(plate)){
                                if let Some(part)=s.stock.part(item){
                                    {let [a,b]=part.extent(item.turn);
                                    rsx!{button{key:"bed-{item.id}",id:"copy-{item.id}",class:"prep-copy",aria_pressed:"{k==i}",
                                        aria_label:format!("Copy {} {}",item.id,copy_label(item)),disabled:disabled||preview,
                                        style:{
                                            let mut style=position([item.xy[0],item.xy[1],a,b],bed);
                                            if preview{style.push_str(&format!(";transform:translate({}%,{}%)",100.*shift[0]/mm(a),-100.*shift[1]/mm(b)))}
                                            else{style.push_str(";transform:none")}
                                            style
                                        },
                                        onpointerdown:move |e|if free {state.write().begin(k,e)},
                                        onclick:move |_|state.write().select(k),
                                        onkeydown:move |e|{
                                            if disabled||preview||locked||i!=k{return}
                                            let delta=match e.key(){Key::ArrowUp=>[0,1000],Key::ArrowDown=>[0,-1000],Key::ArrowLeft=>[-1000,0],Key::ArrowRight=>[1000,0],
                                                Key::Character(v) if v=="r"=>{state.write().turn();return},_=>return};
                                            e.prevent_default();state.write().edit(|s|{let c=&mut s.plan.copies[k];c.xy[0]+=delta[0];c.xy[1]+=delta[1];Ok(())})
                                        },
                                        strong{"#{item.id} " {["↑","←","↓","→"][item.turn as usize]}}
                                        span{{copy_label(item)}}
                                    }}}
                                }
                            }
                        }
                        }
                        div{class:"bed-guide mt-2 text-center text-xs","(0,0) front left · X → {width} · Y ↑ {depth} mm · dashed usable area"}
                        if preview{
                            p{class:"mt-2 text-center font-bold","Predicted import · fields and downloads retain original positions"}
                        }else if current{
                            p{class:"bed-guide mt-2 text-center text-xs","Drag or use arrows for 1 mm · R turns · Esc cancels"}
                        }
                    }
                    div{role:"status",class:"placement-status mt-3 rounded-box bg-base-100 p-3",
                        if current {strong{"{qty-missing} of {qty} placed · Plate {plate} · {p.plates.len()} total"}}
                        else {strong{"Previous plan · {qty-missing} of {qty} placed at r{p.revision}. Review before placing the current design."}}
                        if dirty && current {
                            p {id:"keep-plan",class:"text-xs",if download_only {"Download plates before returning to Design. Layout changes will be lost."} else if project_status.is_none() {"Save locally or create a session project with this design and plan. Session projects last until reload."} else {"Save the plan before returning to Design to keep these changes."}}
                        }
                        if !s.notice.is_empty(){p{class:"font-semibold","{s.notice}"}}
                        if quantity_pending{"Set quantity or press Escape to cancel."}else if s.draft{"Finish or cancel the numeric draft."}
                        if let Some(reason)=&conflict {
                            p{class:"limit-warning","{reason} Download only as a test prototype."}
                            if let Some(check)=check_pairs{
                                button{class:"btn btn-sm",disabled:busy,onclick:move |_|check.call(()),"Check all assembly pairs"}
                            }
                        }else if fit_clear{p{"Fit checked · no interference detected"}}
                        if errors.is_empty()&&current&&!s.draft{p{class:"font-semibold",class:if conflict.is_none(){"text-success"},"Placement checked · {placed} on this plate"}}
                        if waiting{
                            p{if missing==1{"1 copy awaiting placement."}else{"{missing} copies awaiting placement."}" Choose Arrange all."}
                        }else{
                            for error in errors{p{class:"text-error","{error}"}}
                            if attempted() && p.copies.iter().any(|c|c.included && c.plate.is_none() && s.stock.part(c).is_some_and(|part|!part.restricted)){
                                p{"Check bed size, gap and allowed rotations. Try another plate for copies that don’t fit."}
                            }
                        }
                    }
                    nav{class:"prep-nav",aria_label:"Preparation panels",
                        for name in ["Copies","Placement","Printer","Export"] {
                            button{class:"btn btn-sm",disabled:quantity_pending && name!="Copies",aria_pressed:pane()==name,onclick:move |_|pane.set(name),"{name}"}
                        }
                    }
                }
                div{class:"space-y-3 rounded-box bg-base-100 p-4",
                    div{class:"plate-export grid gap-2",
                        if let Some(reason)=&conflict {
                            p{class:"limit-warning desktop-fit","{reason}"}
                        }
                        p{class:"export-check text-sm font-semibold",
                            "{placed} of {qty} included copies on this plate · {p.plates.len()} " if p.plates.len()==1{"plate total"}else{"plates total"}
                            " · {profile.name} · {width} × {depth} mm · Gap "{mm(profile.gap).to_string()}" mm."
                        }
                        p{class:"text-sm","Check placement and brim clearance in the slicer. Test close fits first."}
                        if missing>0 && placed>0{p{role:"status",
                            "Arrange or exclude " if missing==1{"the unplaced copy"}else{"the {missing} unplaced copies"} " before downloading."
                        }}
                        if check.hazardous(Some(plate))&&!s.acknowledged{
                            button{class:"btn btn-sm",onclick:move |_|focus_control("accept-import"),"Review slicer risks ↓"}
                        }
                        button{id:"export-plate",class:"btn",class:if !plate_blocked{"btn-primary"},disabled:plate_blocked,
                            onclick:move |_|export(Some(plate)),if conflict.is_some(){"Download test prototype · plate {plate} · 3MF"}else{"Download plate {plate} · 3MF"}}
                        if !feedback.is_empty() && s.last_download.is_some(){div{role:"status",class:"download-receipt",
                            if let Some((sent,scope))=&s.last_download && (sent!=p || scope.is_some_and(|id|id!=plate) || s.draft){
                                strong{"Earlier layout · "}
                            }
                            if feedback.starts_with("Download started") && let Some((sent,scope))=&s.last_download{
                                strong{"Download started · "{sent.copies.iter().filter(|c|c.included && (scope.is_none()||c.plate==*scope)).count().to_string()}" pieces · r{sent.revision}"}
                                details{summary{"Filename"} "{feedback}"}
                            }else{"{feedback}"}
                        }}
                        button{id:"export-plates",class:"btn",disabled:!can_export||disabled||!errors.is_empty()||risk&&!s.acknowledged,onclick:move |_|export(None),if conflict.is_some(){"Test prototype · "}"All plates · ZIP"}
                    }
                    div{class:"placement-fields grid gap-3",
                    if off_plate {
                        p{"Plate {plate} is empty. Select a copy from Copies to move it here."}
                    } else {
                    h2{class:"font-bold","Copy #{c.id} · "{copy_label(c)}
                        if let Some(n)=c.plate{" · Plate {n}"}else if c.included{" · Unplaced"}else{" · Excluded"}
                    }
                    if let Some(part)=s.stock.part(c){
                        {let [a,b]=part.extent(c.turn).map(mm);
                        rsx!{details{class:"mesh-note",summary{"Print mesh bounds: {a} × {b} × " {mm(part.size[2]).to_string()} " mm · {u16::from(c.turn)*90}°"}
                            p{"Placement uses the print mesh. Curved surfaces are faceted, so measurements may differ slightly from design dimensions and the coarser preview."}
                        }}}
                    }
                    p{class:"text-xs","Lower-left position · mm"}
                    div{class:"grid grid-cols-2 gap-2",
                        for (j,title) in ["X","Y"].into_iter().enumerate(){
                            Field{key:"xy-{s.fields}-{j}",state,j:5+j,title,value:mm(c.xy[j]),disabled:locked||!fields_enabled}
                        }
                    }
                    div{class:"flex flex-wrap gap-2",
                        button{id:"rotate-copy",class:"btn btn-sm",disabled:disabled||locked,onclick:move |_|state.write().turn(),"Rotate 90°"}
                        button{class:"btn btn-sm",disabled:disabled||locked,onclick:move |_|state.write().edit(|s|{
                            let c=&mut s.plan.copies[i];c.turn=0;c.allowed=15;Ok(())
                        }),"Reset pose"}
                        button{class:"btn btn-sm",disabled:disabled||!c.included,onclick:move |_|state.write().edit(|s|{
                            s.plan.copies[i].locked= !s.plan.copies[i].locked;Ok(())
                        }),if c.locked{"Unlock"}else{"Lock"}}
                        button{class:"btn btn-sm",disabled:disabled||locked,onclick:move |_|state.write().edit(|s|{
                            let c=&mut s.plan.copies[i];c.allowed=if c.allowed==15{1<<c.turn}else{15};Ok(())
                        }),if c.allowed==15{"Fix angle"}else{"Allow turns"}}
                    }
                    select{class:"select w-full",aria_label:"Move to plate",disabled:disabled||locked,
                        onchange:move |e|state.write().edit(|s|{
                            let target=e.value().parse::<u32>().ok();s.plan.copies[i].plate=target;
                            if let Some(p)=target{s.plate=p}Ok(())
                        }),
                        option{value:"",selected:c.plate.is_none(),"Unplaced"}
                        for &id in &p.plates{option{value:"{id}",selected:c.plate==Some(id),"Plate {id}"}}
                    }
                    div{class:"flex flex-wrap gap-2",
                        button{class:"btn btn-sm",disabled:disabled||s.stock.coupon,onclick:move |_|{
                            attempted.set(false);
                            state.write().edit(|s|{
                                s.plan.duplicate(i)?;s.index=s.plan.copies.len()-1;Ok(())
                            })
                        },"Duplicate"}
                        button{class:"btn btn-sm",disabled:disabled||c.locked||s.stock.coupon,onclick:move |_|state.write().edit(|s|{
                            let c=&mut s.plan.copies[i];c.included= !c.included;c.plate=None;Ok(())
                        }),if c.included{"Remove"}else{"Include"}}
                        if c.extra&&!c.included {
                            button{class:"btn btn-sm",disabled:disabled||c.locked||s.stock.coupon,onclick:move |_|state.write().edit(|s|{
                                s.plan.copies.remove(i);Ok(())
                            }),"Delete copy"}
                        }
                    }
                    }
                    }
                    div{class:"plate-export grid gap-2 border-t border-base-300 pt-4",
                        button{class:"btn",disabled,onclick:move |_|{attempted.set(true);state.write().notice="Rechecked production bounds".into();},"Validate"}
                        if current && !check.plates.is_empty(){
                            div{id:"import-check",class:if risk{"rounded-box bg-warning p-3 text-warning-content text-sm"}else{"text-sm"},
                                strong{if risk{"Import risk · check before download"}else{"Slicer recentering"}}
                                p{"Estimated shift on this bed. Other profiles and tools may place parts differently."}
                                for r in &check.plates{
                                    if r.plate==plate || !r.violations.is_empty(){
                                        p{class:"font-semibold",{format!("Plate {} · X {:+.3}, Y {:+.3} mm",r.plate,r.shift_mm[0],r.shift_mm[1])}}
                                        for v in &r.violations{
                                            p{{format!("Copies {:?}: {}",v.copies,v.reason)}}
                                        }
                                    }
                                }
                                if placed>0{
                                    button{id:"preview-import",class:"btn btn-sm mt-2",disabled,onclick:move |_|{perspective.set(false);state.write().preview= !preview},
                                        if preview{"Show original"}else{"Preview import"}}
                                }
                                if risk{
                                    label{class:"flex items-start gap-2 mt-2",
                                        input{id:"accept-import",r#type:"checkbox",class:"checkbox",disabled,checked:s.acknowledged,
                                            onchange:move |e|state.write().acknowledged=e.checked()}
                                        "I accept the listed risks and will recheck placement in the slicer."
                                    }
                                }
                            }
                        }
                        if let Availability::Busy(text) | Availability::Failed(text) = &availability {p{"{text}"}}
                        p{class:"text-xs","Conservative rectangles only. Check slicer placement, brims, purge and tool clearance. No sequential-print guarantee."}
                        p{id:"fit-check",class:"text-xs","Test close fits on your printer. STEP excludes plate edits."}
                        if !download_only {p{class:"text-xs","Private prototype · review geometry rights before sharing. Plans require a v2 or newer project reader."}}
                        if s.has_saved{
                            button{id:"delete-plan",class:"btn btn-ghost btn-sm",disabled:busy||dirty,onclick:move |_|state.write().delete_saved(actions),"Delete saved plan"}
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Quantity(
    mut state: Signal<Session>,
    disabled: bool,
    index: usize,
    requested: Option<usize>,
    sets: bool,
    label: String,
) -> Element {
    let original = requested.map(|n| n.to_string()).unwrap_or_default();
    let value = state
        .read()
        .quantity
        .clone()
        .unwrap_or_else(|| original.clone());
    let pending = state.read().quantity.is_some();
    rsx! {
        form{class:"batch-quantity",onsubmit:move |event|{
            event.prevent_default();
            if !disabled{
                state.write().edit(|s|{
                    let n=s.quantity.as_deref().and_then(|v|v.parse().ok()).or(requested.filter(|_|s.quantity.is_none())).ok_or("Enter a whole number.")?;
                    if sets{s.plan.sets(n)?}else{s.plan.quantity(index,n)?}
                    Ok(())
                });
                let mut s=state.write();
                if !s.draft && s.notice.is_empty() {
                    let count=s.plan.copies.iter().filter(|c|c.included).count();
                    s.notice=format!("Included copies: {count}.");
                }
            }
        },
            label{if sets{"Complete sets"}else{"Quantity · {label}"}
                input{id:"quantity",class:"input input-sm w-full",r#type:"number",min:"1",max:"{LIMIT}",step:"1",value:"{value}",placeholder:"Mixed",required:true,disabled,oninput:move |e|{
                    let mut s=state.write();
                    s.quantity=(e.value()!=original).then(||e.value());
                    s.draft=s.quantity.is_some();
                    s.notice.clear();
                }}
            }
            button{class:"btn btn-sm",class:if pending{"btn-primary"},r#type:"submit",disabled,"Set quantity"}
            if pending {button{class:"btn btn-sm",r#type:"button",onclick:move |_|state.write().cancel(),"Cancel quantity"}}
        }
    }
}

#[component]
fn Field(
    mut state: Signal<Session>,
    j: usize,
    title: &'static str,
    value: f64,
    #[props(default)] disabled: bool,
) -> Element {
    let mut text = use_signal(|| value.to_string());
    rsx! {
        label{class:"text-xs", "{title}"
            input{class:"input input-sm w-full",r#type:"number",step:"0.001",disabled,value:"{text}",
                oninput:move |e|{text.set(e.value());state.write().draft=true},
                onchange:move |e|state.write().edit(|s|{
                    let v=e.value().parse::<f64>().map_err(|_|"Enter millimetres")?;
                    if !v.is_finite()||v.abs()>2000.{return Err("Expected at most 2000 mm".into())}
                    let d=(v*1000.).round() as i64;
                    if v!=mm(d){return Err("Use a multiple of 0.001 mm".into())}
                    let p=&mut s.plan.profile;
                    if matches!(j,5|6){
                        s.plan.copies[s.index].xy[j-5]=d;
                    }else{
                        match j{
                            0..=2=>{
                                if j<2 && p.printable[j]==0 && p.printable[j+2]==p.bed[j]{
                                    p.printable[j+2]=d;
                                }
                                p.bed[j]=d;
                            }
                            3=>p.edge=d,4=>p.gap=d,7..=10=>p.printable[j-7]=d,
                            _=>p.keepouts[(j-11)/4][(j-11)%4]=d,
                        }
                    }
                    Ok(())
                })
            }
        }
    }
}
