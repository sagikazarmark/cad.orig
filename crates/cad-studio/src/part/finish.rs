//! A new finish is proposed on a saved edge of the displayed input.
use super::*;
use cad_runtime::Ticket;
use dioxus_viewport::{Dimension, Geometry, Scene};
use std::rc::Rc;

pub(super) const STALE: &str = "The view changed. Cancel and choose the edge again.";

#[derive(Clone)]
pub(super) struct Input {
    pub source: String,
    ticket: Ticket,
    scene: Rc<Scene>,
    revision: u64,
    import: u64,
    authority: Authority,
    edge: Dimension,
}

impl Input {
    pub(super) fn current(&self, ui: Ui, s: &State) -> bool {
        self.authority == ui.desk.authority()
            && self.authority == s.expected
            && self.import == (ui.desk.import_id)()
            && self.revision == s.revision
            && ui
                .retained(&self.source, true)
                .is_some_and(|(ticket, scene)| {
                    ticket == self.ticket && Rc::ptr_eq(&scene, &self.scene)
                })
    }

    pub(super) fn line(&self) -> (Geometry, Dimension) {
        (Geometry(self.scene.clone()), self.edge.clone())
    }
}

pub(super) fn bind(template: &Operation, ids: &[String]) -> Result<Operation, String> {
    let mut op = template.clone();
    let [id] = ids else { return Err(STALE.into()) };
    match &mut op {
        Operation::Fillet { radius, .. } => radius.clone_from(id),
        Operation::Chamfer { setback, .. } => setback.clone_from(id),
        _ => return Err(STALE.into()),
    }
    Ok(op)
}

struct Plate<'a> {
    base: &'a Link,
    map: &'a SelectionMap,
    radius: Option<f64>,
}

impl<'a> Plate<'a> {
    fn new(doc: &'a Document, plan: &'a Explanation) -> Option<Self> {
        let output = doc.history.iter().find(|f| f.id == doc.root.id)?;
        let (base, radius) = match &output.op {
            Operation::Fillet { target, radius, .. } => (target, Some(plan.values[radius].1)),
            _ => (&doc.root, None),
        };
        Some(Self {
            base,
            map: plan.selectable.get(&base.id)?,
            radius,
        })
    }

    fn verify(&self, scene: &Scene) -> bool {
        match self.radius {
            Some(r) => picking::fillet::verify(scene, self.map, r),
            None => picking::Picks::verify(scene, self.map).is_some(),
        }
    }

    fn choice(&self, row: &Feature, output: &Link) -> Option<(Operation, Dimension)> {
        let Operation::Selection { target, reference } = &row.op else {
            return None;
        };
        let Member::Edge(name) = &reference.member else {
            return None;
        };
        if target != self.base || !self.map.contains(reference) {
            return None;
        }
        let selection = Link {
            id: row.id.clone(),
            role: Role::Selection,
        };
        let expected = reference.clone();
        let target = output.clone();
        let corners = &self.map.lineage.corners;
        let (op, [x, y, _]) = if *name == corners[0] && self.radius.is_none() {
            (
                Operation::Fillet {
                    target,
                    selection,
                    expected,
                    radius: String::new(),
                },
                self.map.lo,
            )
        } else if *name == corners[2] {
            (
                Operation::Chamfer {
                    target,
                    selection,
                    expected,
                    setback: String::new(),
                },
                self.map.hi,
            )
        } else {
            return None;
        };
        Some((
            op,
            Dimension {
                anchors: [[x, y, self.map.lo[2]], [x, y, self.map.hi[2]]],
                id: 3,
                label: format!("Edge {name}"),
                editable: false,
            },
        ))
    }
}

fn start(mut ui: Ui, id: &str, source: &str) -> Option<()> {
    let form = {
        let s = ui.state.peek();
        let doc = s.session.as_ref()?.document();
        let plan = doc.compile().ok()?;
        if source != plan.source || ui.checking.peek().is_some() {
            return None;
        }
        let plate = Plate::new(doc, &plan)?;
        let (ticket, scene) = ui.retained(source, false)?;
        if !plate.verify(&scene) {
            return None;
        }
        let (op, edge) = plate.choice(doc.history.iter().find(|f| f.id == id)?, &doc.root)?;
        let mut form = Form::new(kind(&op));
        form.finish = Some(op);
        form.input = Some(Input {
            source: plan.source,
            ticket,
            scene,
            edge,
            revision: s.revision,
            import: *ui.desk.import_id.peek() + 1,
            authority: ui.desk.authority(),
        });
        form
    };
    let field = format!("dim-{}", form.fields[0].0);
    ui.change(|f| *f = form);
    ui.desk.selection.set(None);
    focus_then(field, |input| {
        if let Some(panel) = element("part-output") {
            panel.set_scroll_top(0);
            // A short Inspector can place its sticky action row over the
            // newly focused size. Leave the field and focus ring visible.
            if let Some(apply) = element("part-apply") {
                let bottom = input.get_bounding_client_rect().bottom();
                let limit = apply.get_bounding_client_rect().top() - 16.;
                if bottom > limit {
                    panel.set_scroll_top((bottom - limit).ceil() as i32);
                }
            }
        }
    });
    Some(())
}

pub(super) fn actions(ui: Ui, doc: &Document, plan: &Explanation) -> Element {
    let Some(plate) = Plate::new(doc, plan) else {
        return rsx! {};
    };
    let choices: Vec<_> = doc
        .history
        .iter()
        .filter_map(|row| {
            let (op, edge) = plate.choice(row, &doc.root)?;
            Some((row, kind(&op), edge.label))
        })
        .collect();
    let available = !choices.is_empty()
        && ui
            .retained(&plan.source, false)
            .is_some_and(|(_, scene)| plate.verify(&scene));
    rsx! {
        div{id:"edge-finishes",tabindex:"-1",class:"grid gap-1 scroll-mt-16",
            if plate.radius.is_none(){
                small{"Save the front left edge for a fillet or the back right for a chamfer. To use both, save both edges before adding the fillet."}
            } else if choices.is_empty(){
                small{"For a chamfer, set {plate.base.id} as output, save the back right edge, then set the fillet as output again."}
            }
            for (row,kind,edge) in choices.iter(){
                {let id=row.id.clone();let source=plan.source.clone();rsx!{
                    button{key:"{id}",id:"finish-from-{id}",class:"btn btn-sm h-auto py-2 wrap-anywhere",
                        disabled:!available||doc.history.len()>=32,
                        onclick:move |_|{start(ui,&id,&source);},
                        "{kind} · {edge} · {row.label} ({id})"
                    }
                }}
            }
            if doc.history.len()>=32{small{"History is full. Delete an unused feature before adding a finish."}}
            else if !choices.is_empty() && !available{small{"Return to the standard view and wait for the current edge to be verified."}}
        }
    }
}

pub(super) fn details(mut ui: Ui, op: &Operation, adding: bool, current: bool) -> Element {
    let Some((target, selection, reference)) = op.finish_binding() else {
        return rsx! {};
    };
    let Member::Edge(id) = &reference.member else {
        return rsx! {};
    };
    rsx! {
        p{id:"finish-edge","data-member":id,"data-target":"{target.id}",
            if matches!(op,Operation::Fillet{..}){"Front left"}else{"Back right"}
            " · Edge {id} on {target.id} · selection {selection.id}"
        }
        if !current{small{role:"alert","{STALE}"}}
        else if adding{
            small{"Check the edge on the input. Apply checks the result and sets it as output. Requires M9.7 or later."}
            button{id:"fit-finish",class:"btn btn-sm",onclick:move |_|ui.desk.view.camera.write().fit(),"Fit input"}
        }
        else{small{"To change the edge, remove dependent finishes first."}}
        small{"Enter a length or formula. Leave 0.1 mm clear of the bore and other corners."}
    }
}
