//! A trial owns one immutable starting scene. Only Panel and the readout
//! subscribe to pointer motion. The worker sees the final document once.
use super::{Change, Document, Editor};
use daisy::components::button::{Button, ButtonSize};
use dioxus::prelude::*;
use dioxus_parameters::placement::{AttachmentChoice, AttachmentForm, anchor_label};
use dioxus_viewport::{Geometry, Gizmo, Manipulation, Marker};
use generators::assembly::v2::Attachment;
use parameters::Rigid;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Action {
    #[default]
    Idle,
    Choose,
    Align,
    Drag,
    Component,
}

#[derive(Clone, Default, PartialEq)]
pub struct Overlay {
    pub gizmo: Option<Gizmo>,
    pub markers: Vec<Marker>,
    pub locked: bool,
}

struct Start {
    doc: Document,
    revision: u32,
    epoch: usize,
    index: usize,
    mesh: Geometry,
    poses: Vec<Rigid>,
    follows: Vec<bool>,
}

pub struct Trial {
    start: Rc<Start>,
    next: Document,
    pub mesh: Geometry,
    pub overlay: Overlay,
    text: String,
    valid: bool,
}

const BASIS: [[f64; 3]; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

fn axes(frame: Rigid) -> [[f64; 3]; 3] {
    BASIS.map(|v| frame.vector(v))
}

fn reposition(mesh: &Geometry, poses: &[Rigid]) -> Result<Geometry, String> {
    let transforms = poses
        .iter()
        .map(|pose| {
            (
                axes(*pose).map(|v| v.map(|n| n as f32)),
                pose.translation().map(|n| n as f32),
            )
        })
        .collect::<Vec<_>>();
    mesh.0.reposition(&transforms).map(Geometry::from)
}

impl Editor {
    pub fn busy(self) -> bool {
        self.session.read().action != Action::Idle
    }

    fn index(self, doc: &Document) -> usize {
        doc.instances
            .iter()
            .position(|o| o.id == self.session.peek().selected)
            .unwrap_or(0)
    }

    fn matches(self) -> bool {
        self.engine.manifest()["configuration"] == serde_json::json!(&*self.design.peek())
    }

    fn start(self, mesh: Geometry) -> Option<Rc<Start>> {
        let revision = mesh.0.bodies().first()?.mesh.revision;
        if (self.exploded)() || !self.matches() || self.engine.manifest()["revision"] != revision {
            return None;
        }
        let doc = self.doc();
        let index = self.index(&doc);
        let poses = doc.resolve().ok()?;
        // Compute the subtree once. A parent rigid delta acts identically on
        // all descendants in world space, including rotated offset frames.
        let mut follows = vec![false; poses.len()];
        follows[index] = true;
        loop {
            let mut changed = false;
            for (i, o) in doc.instances.iter().enumerate() {
                if !follows[i]
                    && let Some(a) = &o.attachment
                    && let Some(j) = doc.instances.iter().position(|p| p.id == a.parent)
                    && follows[j]
                {
                    follows[i] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        Some(Rc::new(Start {
            doc,
            revision,
            epoch: self.session.peek().epoch,
            index,
            mesh,
            poses,
            follows,
        }))
    }

    pub fn overlay(self, ready: bool) -> Overlay {
        let state = self.session.read();
        let mut overlay = Overlay {
            locked: state.action != Action::Idle,
            ..Default::default()
        };
        if ready && !(self.exploded)() && self.measurement.read().active {
            overlay.markers = self.measurement.read().markers();
            return overlay;
        }
        if !state.handles || !ready || (self.exploded)() {
            return overlay;
        }
        let doc = self.doc();
        let i = self.index(&doc);
        let o = &doc.instances[i];
        if o.attachment.is_none()
            && !self.hidden.read().contains(&o.id)
            && let Some(frame) = Rigid::from_xyz(o.translation, o.rotation)
        {
            overlay.gizmo = Some(Gizmo {
                origin: o.translation,
                axes: if state.local { axes(frame) } else { BASIS },
                snap: state.snap,
            });
        }
        overlay
    }

    pub fn cancel(mut self) {
        if !self.busy() {
            return;
        }
        self.trial.set(None);
        self.session.write().action = Action::Idle;
        self.engine.set_draft(self.pending());
    }

    fn finish(mut self) {
        let trial = self.trial.write().take();
        self.cancel();
        let Some(t) = trial else { return };
        if !t.valid
            || t.start.epoch != self.session.peek().epoch
            || self.engine.manifest()["revision"] != t.start.revision
            || !self.engine.can_export()
            || !self.matches()
            || t.start.doc != self.doc()
        {
            self.message
                .set("Placement discarded. Check the revision and position limits.".into());
            return;
        }
        if t.next != t.start.doc {
            let before = self.session.peek().epoch;
            self.change(Change::Replace(t.next));
            if self.session.peek().epoch != before && self.doc() != t.start.doc {
                // Hold the final local frame during the worker round trip.
                // The host clears this on rejection, acceptance or replacement.
                self.submitted.set(Some(t.mesh));
            }
        }
    }

    fn attach(mut self, choice: AttachmentChoice) {
        let Some(mut scene) = self.engine.preview() else {
            return;
        };
        if !self.hidden.peek().is_empty() {
            let doc = self.doc();
            let mut bodies = scene.bodies().to_vec();
            for b in &mut bodies {
                b.visible = !self
                    .hidden
                    .peek()
                    .contains(&doc.instances[b.instance.0 as usize].id);
            }
            let Ok(filtered) = preview::Scene::new(bodies) else {
                return;
            };
            scene = Rc::new(filtered);
        }
        let Some(start) = self.start(Geometry(scene)) else {
            return;
        };
        let mut next = start.doc.clone();
        let index = start.index;
        let item = &mut next.instances[index];
        item.translation = [0.; 3];
        item.rotation = [0.; 3];
        item.attachment = Some(Attachment {
            parent: choice.parent.clone(),
            parent_anchor: choice.parent_anchor.clone(),
            child_anchor: choice.child_anchor.clone(),
        });
        let poses = match next.resolve() {
            Ok(poses) => poses,
            Err(errors) => {
                self.message
                    .set(format!("{}: {}", errors[0].path, errors[0].message));
                return;
            }
        };
        let mut overlay = Overlay {
            locked: true,
            ..Default::default()
        };
        if let Some((_, a)) = next
            .anchors(index)
            .into_iter()
            .find(|(name, _)| name == &choice.child_anchor)
        {
            let frame = poses[index].compose(a);
            overlay.markers.push(Marker {
                origin: frame.translation(),
                axes: axes(frame),
                label: anchor_label(&choice.parent_anchor).to_owned(),
            });
        }
        match reposition(&start.mesh, &poses) {
            Ok(mesh) => {
                self.message.set(String::new());
                self.session.write().action = Action::Align;
                self.trial.set(Some(Trial {
                    start,
                    next,
                    mesh,
                    overlay,
                    valid: true,
                    text: format!(
                        "{} → {}.{}",
                        anchor_label(&choice.child_anchor),
                        choice.parent,
                        anchor_label(&choice.parent_anchor)
                    ),
                }));
            }
            Err(e) => self.message.set(e),
        }
    }

    pub fn manipulate(mut self, event: Manipulation, mesh: &Geometry) {
        match event {
            Manipulation::Begin => {
                if self.pending() || !self.engine.can_export() {
                    return;
                }
                let overlay = self.overlay(true);
                if overlay.gizmo.is_none() {
                    return;
                }
                let Some(start) = self.start(mesh.clone()) else {
                    return;
                };
                self.import_id += 1;
                self.trial.set(Some(Trial {
                    next: start.doc.clone(),
                    start,
                    mesh: mesh.clone(),
                    overlay: Overlay {
                        locked: true,
                        ..overlay
                    },
                    text: "Drag an axis or ring".into(),
                    valid: true,
                }));
                self.session.write().action = Action::Drag;
                self.engine.set_draft(true);
            }
            Manipulation::Cancel if self.session.peek().action == Action::Drag => self.cancel(),
            Manipulation::End if self.session.peek().action == Action::Drag => self.finish(),
            Manipulation::Move {
                axis,
                rotation,
                delta,
            } if self.session.peek().action == Action::Drag => {
                let mut trial = self.trial.write();
                let Some(t) = trial.as_mut() else { return };
                if axis >= 3 || !delta.is_finite() {
                    t.valid = false;
                    return;
                }
                let s = &t.start;
                let initial = s.poses[s.index];
                let local = self.session.peek().local;
                let mut angles = [0.; 3];
                let mut shift = [0.; 3];
                if rotation {
                    angles[axis] = delta;
                } else {
                    shift[axis] = delta;
                }
                let Some(delta_pose) = Rigid::from_xyz(shift, angles) else {
                    t.valid = false;
                    return;
                };
                let pivot = Rigid::from_xyz(initial.translation(), [0.; 3]).unwrap();
                let moved = if local {
                    initial.compose(delta_pose)
                } else {
                    pivot
                        .compose(delta_pose)
                        .compose(pivot.inverse())
                        .compose(initial)
                };
                let world_delta = moved.compose(initial.inverse());
                let poses = s
                    .poses
                    .iter()
                    .enumerate()
                    .map(|(i, &p)| {
                        if s.follows[i] {
                            world_delta.compose(p)
                        } else {
                            p
                        }
                    })
                    .collect::<Vec<_>>();
                let new = &mut t.next.instances[s.index];
                let original = &s.doc.instances[s.index];
                new.translation = if rotation || delta == 0. {
                    original.translation
                } else {
                    moved.translation()
                };
                new.rotation = if rotation && delta != 0. {
                    moved.degrees()
                } else {
                    original.rotation
                };
                t.valid = poses
                    .iter()
                    .all(|p| p.translation().iter().all(|n| n.abs() <= 1000.));
                t.text = format!(
                    "{} {delta:.2} {}",
                    ["X", "Y", "Z"][axis],
                    if rotation { "°" } else { "mm" }
                );
                if !t.valid {
                    t.text.push_str(" · outside ±1000 mm");
                    return;
                }
                match reposition(&s.mesh, &poses) {
                    Ok(scene) => {
                        t.mesh = scene;
                        if let Some(g) = &mut t.overlay.gizmo {
                            g.origin = new.translation;
                            if local {
                                g.axes = axes(moved);
                            }
                        }
                    }
                    Err(error) => {
                        t.text = error;
                        t.valid = false;
                    }
                }
            }
            _ => {}
        }
    }
}

#[component]
fn Readout(editor: Editor) -> Element {
    let value = editor.trial.read();
    rsx! { if let Some(t)=&*value {
        output {class:"text-xs tabular-nums wrap-anywhere", "data-trial":"{t.valid}", "{t.text}"}
    }}
}

#[component]
pub(super) fn Tools(mut editor: Editor) -> Element {
    let doc = editor.doc();
    let i = editor.index(&doc);
    let item = &doc.instances[i];
    let state = editor.session.read();
    let action = state.action;
    let hidden = editor.hidden.read();
    let enabled = editor.engine.can_export()
        && !editor.pending()
        && editor.matches()
        && !(editor.exploded)()
        && !hidden.contains(&item.id);
    let linked = item.attachment.is_some();
    rsx! {
        div {class:"grid min-w-0 gap-2 rounded-box bg-base-200 p-2",
            if action==Action::Choose {
                AttachmentForm {
                    children_anchors:doc.anchors(i).into_iter().map(|a|a.0).collect(),
                    targets:doc.instances.iter().enumerate().filter(|(j,o)|*j!=i && !hidden.contains(&o.id))
                        .map(|(j,o)|(o.id.clone(),o.name.clone(),doc.anchors(j).into_iter().map(|a|a.0).collect())).collect(),
                    onpreview:move |a|editor.attach(a), oncancel:move |_|editor.cancel()
                }
            } else if action==Action::Align {
                Readout {editor}
                div {class:"flex gap-2",
                    Button {size:ButtonSize::Sm,onclick:move |_|editor.finish(),"Confirm attachment"}
                    Button {size:ButtonSize::Sm,onclick:move |_|editor.cancel(),"Cancel"}
                }
            } else {
                div {class:"flex gap-2 flex-wrap",
                    if let Some(link)=&item.attachment {
                        p {class:"text-xs wrap-anywhere", {anchor_label(&link.child_anchor)} " → {link.parent}." {anchor_label(&link.parent_anchor)} ". Edit offset or detach to move freely."}
                        Button {size:ButtonSize::Sm,disabled:!enabled,onclick:move |_| {
                            let mut doc=editor.doc();
                            let pose=doc.resolve().unwrap()[i];
                            doc.instances[i].attachment=None;
                            doc.instances[i].translation=pose.translation();
                            doc.instances[i].rotation=pose.degrees();
                            editor.change(Change::Replace(doc));
                        },"Detach in place"}
                    }
                    Button {size:ButtonSize::Sm, disabled:!enabled || doc.instances.len()<2,
                        onclick:move |_| {
                            editor.import_id+=1;
                            editor.session.write().action=Action::Choose;
                            editor.engine.set_draft(true);
                        }, if linked {"Reattach"} else {"Attach"} }
                    if !linked && !editor.measurement.read().active {
                        Button {size:ButtonSize::Sm, disabled:!enabled, aria_pressed:"{state.handles}", id:"handles",
                            class:"aria-pressed:bg-primary aria-pressed:text-primary-content",
                            onclick:move |_| {let mut s=editor.session.write();s.handles = !s.handles;},
                            "Move / rotate"}
                    }
                }
                if state.handles && !linked && !editor.measurement.read().active {
                    div {class:"flex gap-2",
                        Button {size:ButtonSize::Sm,disabled:!enabled, id:"space",onclick:move |_|{
                            let mut s=editor.session.write();s.local = !s.local;
                        },if state.local {"Local axes"} else {"World axes"}}
                        Button {size:ButtonSize::Sm,disabled:!enabled, id:"snap",aria_pressed:"{state.snap}",
                            class:"aria-pressed:bg-primary aria-pressed:text-primary-content",
                            onclick:move |_|{let mut s=editor.session.write();s.snap = !s.snap;}, "Snap 1 mm / 15°"}
                    }
                    p {class:"text-xs","Drag arrows or rings · Esc cancels. Enter exact world values below."}
                    Readout {editor}
                }
                if (editor.exploded)() || hidden.contains(&item.id) {
                    p {class:"text-xs","Show the part in the assembled view to use placement tools."}
                }
            }
        }
    }
}
