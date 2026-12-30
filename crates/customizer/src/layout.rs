//! Customizer layout editing. Only accepted designs enter layout history.
use cad_workspace::projects::Desk;
use dioxus::prelude::*;
use dioxus_viewport::Hit;
use parameters::{Design, Parameters};

mod grid;
mod subrack;
pub(crate) use grid::{Grid, copy_label as grid_label};
pub(crate) use subrack::Configurator;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Custom {
    Rack,
    Grid,
}

pub(crate) fn custom(id: &str) -> Option<Custom> {
    match id {
        generators::subrack::Subrack::ID => Some(Custom::Rack),
        generators::gridfinity::Layout::ID => Some(Custom::Grid),
        _ => None,
    }
}

struct Snapshot {
    design: Design,
    selected: String,
}

#[derive(Default)]
pub(crate) struct Session {
    add_failed: bool,
    draft: Option<Design>,
    drag: Option<grid::Drag>,
    selected: String,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    serial: usize,
}

impl Session {
    fn pending(&self) -> bool {
        self.draft.is_some() || self.drag.is_some()
    }

    fn next_id(&self, prefix: &str, taken: impl Fn(&str) -> bool) -> (usize, String) {
        let mut serial = self.serial;
        loop {
            serial += 1;
            let id = format!("{prefix}{serial}");
            if !taken(&id) {
                return (serial, id);
            }
        }
    }
}

#[derive(Copy, Clone, PartialEq)]
pub(crate) struct Editor {
    pub desk: Desk,
    pub session: Signal<Session>,
}

impl Editor {
    fn draft_changed(mut self) {
        let pending = self.session.peek().pending();
        self.desk.import_id += 1;
        self.desk.pending.set(pending);
        self.desk.engine.set_draft(pending);
    }

    pub(crate) fn cancel_layout(mut self) {
        if !self.session.peek().pending() {
            return;
        }
        {
            let mut state = self.session.write();
            state.draft = None;
            state.drag = None;
        }
        self.draft_changed();
    }

    fn snapshot(self) -> Snapshot {
        Snapshot {
            design: self.desk.design.peek().clone(),
            selected: self.session.peek().selected.clone(),
        }
    }

    fn commit(mut self, next: Design, selected: String) -> bool {
        let before = self.snapshot();
        if !self.desk.publish(next, true) {
            return false;
        }
        self.cancel_layout();
        let mut state = self.session.write();
        state.add_failed = false;
        if state.undo.len() == 64 {
            state.undo.remove(0);
        }
        state.undo.push(before);
        state.redo.clear();
        state.selected = selected;
        true
    }

    pub(crate) fn history(mut self, redo: bool) {
        if *self.desk.pending.peek() {
            return;
        }
        let next = {
            let state = self.session.peek();
            let stack = if redo { &state.redo } else { &state.undo };
            let Some(snapshot) = stack.last() else {
                return;
            };
            snapshot.design.clone()
        };
        let before = self.snapshot();
        // A project may reject even a previously accepted configuration.
        if !self.desk.publish(next, true) {
            return;
        }
        let mut state = self.session.write();
        state.add_failed = false;
        if redo {
            state.selected = state.redo.pop().unwrap().selected;
            state.undo.push(before);
        } else {
            state.selected = state.undo.pop().unwrap().selected;
            state.redo.push(before);
        }
    }

    pub(crate) fn pick(mut self, hit: Option<Hit>) {
        if let Some(kind) = custom(&self.desk.design.peek().model)
            && let Some(h) = hit
        {
            let m = self.desk.engine.manifest();
            if m["revision"] == h.revision
                && let Some(id) = m["instances"][h.instance.0 as usize]["id"]
                    .as_str()
                    .and_then(|id| match kind {
                        Custom::Rack => id.split_once('-').map(|v| v.0),
                        Custom::Grid => (id != "plate").then_some(id),
                    })
            {
                self.session.write().selected = id.into();
            }
        }
    }
}
