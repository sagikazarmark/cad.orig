//! A pick belongs to one retained scene and one editor transaction.
use super::*;
use cad_runtime::Ticket;
use dioxus_viewport::Scene;
use picking::Picks;
use std::{rc::Rc, sync::Arc};

const STALE: &str = "The view changed. Cancel and select again on the current output.";

pub(super) struct Pick {
    scene: Rc<Scene>,
    ticket: Ticket,
    authority: Authority,
    revision: u64,
    import: u64,
    target: Link,
    source: String,
    map: SelectionMap,
    picks: Picks,
    edge: bool,
    replace: Option<String>,
    choice: Option<Member>,
    missed: bool,
}

fn member_id(m: &Member) -> &str {
    match m {
        Member::Edge(id) | Member::Face(id) => id,
    }
}

impl Ui {
    pub(super) fn retained(self, source: &str, draft: bool) -> Option<(Ticket, Rc<Scene>)> {
        let desk = self.desk;
        if !desk.application().solid_editing()
            || (self.blank)()
            || (self.draft)() != draft
            || desk.pending()
            || desk.prepare.active()
            || desk.library.deleting()
            || desk.assembly().trial.read().is_some()
            || desk.assembly().submitted.read().is_some()
            || desk.measurement.read().active
            || (desk.exploded)()
            || self.inspection.read().is_some()
            || self.appearance.read().clip_z.is_some()
            || (self.fine)()
            || (self.isolate)()
            || self.drawing.read().is_some()
        {
            return None;
        }
        let design = desk.design.read();
        let ticket = desk.engine.retained_build(&design, draft)?;
        let manifest = desk.engine.manifest();
        if manifest["selection_source"].as_str()? != source
            || manifest["parts"].as_array()?.len() != 1
            || manifest["parts"][0]["id"] != "root"
            || manifest["parts"][0]["reference"] != false
            || manifest["configuration"] != serde_json::json!(&*design)
        {
            return None;
        }
        let scene = desk.engine.preview()?;
        Rc::ptr_eq(&scene, &desk.preview_plain()?.0).then_some((ticket, scene))
    }

    fn start_pick(mut self, edge: bool, replace: Option<String>) {
        let pick = {
            let s = self.state.peek();
            let Some(session) = &s.session else { return };
            let doc = session.document();
            let Ok(plan) = doc.compile() else { return };
            let Some(map) = plan.selectable.get(&doc.root.id) else {
                return;
            };
            let Some((ticket, scene)) = self.retained(&plan.source, false) else {
                return;
            };
            let Some(picks) = Picks::verify(&scene, map) else {
                return;
            };
            Pick {
                scene,
                ticket,
                authority: self.desk.authority(),
                revision: s.revision,
                import: *self.desk.import_id.peek() + 1,
                target: doc.root.clone(),
                source: plan.source,
                map: map.clone(),
                picks,
                edge,
                replace,
                choice: None,
                missed: false,
            }
        };
        self.change(|f| *f = Form::default());
        self.desk.selection.set(None);
        self.pick.set(Some(pick));
        reveal("pick-title".into());
    }

    fn choose(mut self, member: Option<Member>) {
        if self.checking.peek().is_some() {
            return;
        }
        let ui = self;
        let mut pending = self.pick.write();
        let Some(pick) = pending.as_mut() else { return };
        let mut s = self.state.write();
        if !pick.current(ui, &s) {
            pick.choice = None;
            s.error = STALE.into();
            return;
        }
        s.error.clear();
        pick.missed = member.is_none();
        pick.choice = member;
        self.desk.selection.set(None);
    }
}

impl Author {
    /// Only this verified non-geometric draft can keep the current preview
    /// label. Export and Prepare remain blocked until Apply or Cancel.
    pub fn picking_current(self) -> bool {
        (self.draft)()
            && self.current().is_some_and(|ui| {
                ui.pick
                    .read()
                    .as_ref()
                    .is_some_and(|p| p.current(ui, &ui.state.read()))
            })
    }

    pub fn pick(self, event: cad_workspace::views::PickEvent) {
        let Some(mut ui) = self.current() else { return };
        if ui.pick.peek().is_none()
            && !self.pending()
            && !ui.desk.measurement.peek().active
            && event.hit.is_some()
            && ui.desk.engine.can_export()
            && ui
                .desk
                .engine
                .preview()
                .is_some_and(|scene| Rc::ptr_eq(&scene, &event.displayed.0))
        {
            let root = ui
                .state
                .peek()
                .session
                .as_ref()
                .map(|s| s.document().root.id.clone());
            if let Some(id) = root {
                ui.filter.set(String::new());
                ui.state.write().select(id);
                ui.panel.set("Inspector");
                if let Some(panel) = element("part-output") {
                    panel.set_scroll_top(0);
                }
            }
            return;
        }
        if ui.state.peek().form.input.is_some() {
            // A finish shows exactly its saved input edge. A viewport click
            // must not leave an unrelated face overlaid on that edge.
            ui.desk.selection.set(None);
            return;
        }
        let member = {
            let pending = ui.pick.peek();
            let Some(p) = pending.as_ref() else { return };
            event
                .hit
                .filter(|_| p.same_scene(&event.displayed.0))
                .and_then(|h| p.picks.resolve_visible(&h, p.edge, event.view?))
        };
        ui.choose(member);
    }
}

impl Pick {
    fn same_scene(&self, scene: &Rc<Scene>) -> bool {
        Rc::ptr_eq(&self.scene, scene)
            && Arc::ptr_eq(&self.scene.bodies()[0].mesh, &scene.bodies()[0].mesh)
    }

    pub(super) fn current(&self, ui: Ui, state: &State) -> bool {
        self.authority == ui.desk.authority()
            && self.authority == state.expected
            && self.import == *ui.desk.import_id.peek()
            && self.revision == state.revision
            && ui
                .retained(&self.source, true)
                .is_some_and(|(ticket, scene)| ticket == self.ticket && self.same_scene(&scene))
    }

    pub(super) fn command(
        &self,
        ui: Ui,
        s: &State,
    ) -> Result<(String, Command, Option<Document>), String> {
        if !self.current(ui, s) {
            return Err(STALE.into());
        }
        let session = s.session.as_ref().ok_or(STALE)?;
        let member = self.choice.clone().ok_or("Choose a boundary first.")?;
        let reference = Box::new(Reference {
            lineage: self.map.lineage.clone(),
            member,
        });
        if !self.map.contains(&reference) {
            return Err(STALE.into());
        }
        let target = self.target.clone();
        let source = self.source.clone();
        let id = self
            .replace
            .clone()
            .unwrap_or_else(|| fresh(session.document(), Some(session), "s"));
        let edit = if self.replace.is_some() {
            Edit::Reselect {
                id: id.clone(),
                target,
                source,
                reference,
            }
        } else {
            Edit::Select {
                label: format!("Selection {}", &id[1..]),
                id: id.clone(),
                target,
                source,
                reference,
            }
        };
        Ok((
            id,
            Command {
                expected_revision: self.revision,
                action: Action::Batch { edits: vec![edit] },
            },
            None,
        ))
    }

    pub(super) fn ready(&self, ui: Ui, s: &State) -> bool {
        self.choice.is_some() && self.current(ui, s)
    }

    pub(super) fn controls(&self, ui: Ui, s: &State) -> Element {
        let current = self.current(ui, s);
        let edge = self.edge;
        let (kind, names, labels) = if edge {
            (
                "edge",
                &self.map.lineage.corners,
                ["Front left", "Front right", "Back right", "Back left"],
            )
        } else {
            (
                "face",
                &self.map.lineage.sides,
                ["Front", "Right", "Back", "Left"],
            )
        };
        let chosen = self.choice.as_ref().map(member_id).unwrap_or_default();
        let target = &self.target.id;
        rsx! {
            h3{id:"pick-title",tabindex:"-1",class:"font-semibold",
                if self.replace.is_some(){"Reselect"}else{"Select"} " {kind} on {target}"}
            p{class:"text-xs",
                if edge {"Click a side within 1 mm of a vertical edge, or choose a corner below."}
                else {"Click inside a vertical side, or choose it below."}
            }
            div{class:"grid grid-cols-2 gap-1",
                for (id,label) in names.iter().zip(labels){
                    {let member=if edge{Member::Edge(id.clone())}else{Member::Face(id.clone())};rsx!{
                        button{id:"pick-{kind}-{id}",class:"btn btn-sm h-auto py-2 wrap-anywhere",
                            disabled:!current,aria_pressed:"{chosen==id}",class:if chosen==id{"btn-primary"},
                            onclick:move |_|ui.choose(Some(member.clone())),"{label} · {id}"}
                    }}
                }
            }
            p{id:"pick-choice",role:"status","data-member":chosen,
                if !current {"{STALE}"}
                else if self.missed {"No unique {kind} here. Choose another point or use the list."}
                else if chosen.is_empty() {"No {kind} selected."}
                else {"Selected {kind}: {chosen} on {target}"}
            }
            small{"Apply saves this selection in history. Opening it requires CAD Studio M9.6 or later."}
        }
    }
}

pub(super) fn actions(
    ui: Ui,
    doc: &Document,
    plan: &Explanation,
    selected: Option<&Feature>,
) -> Element {
    let Some(map) = plan.selectable.get(&doc.root.id) else {
        return rsx! {};
    };
    let available = ui
        .retained(&plan.source, false)
        .is_some_and(|(_, scene)| Picks::verify(&scene, map).is_some());
    let full = plan.selections.len() >= 16 || doc.history.len() >= 32;
    let replace = selected.and_then(|f| {
        plan.selections
            .get(&f.id)
            .map(|r| (f.id.clone(), matches!(r.member, Member::Edge(_))))
    });
    rsx! {
        div{class:"grid gap-1",
            div{class:"flex flex-wrap gap-1",
                if let Some((id,edge))=replace{
                    button{id:"reselect",class:"btn btn-sm",disabled:!available,
                        onclick:move |_|ui.start_pick(edge,Some(id.clone())),"Reselect"}
                }
                button{id:"select-edge",class:"btn btn-sm",disabled:!available||full,
                    onclick:move |_|ui.start_pick(true,None),"Select edge"}
                button{id:"select-face",class:"btn btn-sm",disabled:!available||full,
                    onclick:move |_|ui.start_pick(false,None),"Select face"}
            }
            if !available{small{"Selection needs the current output in the standard view. Clear clipping, measurement and temporary previews."}}
            else if full{small{"History or selection limit reached. Delete an unused selection to add another."}}
        }
    }
}

pub(super) fn saved(reference: &Reference, target: &Link, visible: bool, active: bool) -> Element {
    let kind = if matches!(reference.member, Member::Edge(_)) {
        "Vertical edge"
    } else {
        "Side face"
    };
    let id = member_id(&reference.member);
    rsx! {p{id:"saved-selection","data-member":id,"data-target":"{target.id}",
        "{kind} {id} on {target.id} · sketch {reference.lineage.sketch}"
        if !visible {
            if active { " · Used by the output." } else { " · Inactive." }
            " Set this producer as output to view it."
        }
    }}
}
