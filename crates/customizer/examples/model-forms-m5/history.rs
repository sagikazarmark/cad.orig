//! Per-editor history. Each preview shares its checked scene with the viewport.
use super::Preview;
use dioxus::prelude::*;
use serde_json::Value;
use std::collections::VecDeque;

const STEPS: usize = 20;

pub(super) enum Action {
    Undo,
    Redo,
    Restore,
    RestorePin(Preview),
}

#[derive(Default)]
pub(super) struct History {
    entries: VecDeque<Preview>,
    cursor: usize,
    drag: Option<u32>,
}

// Published values are scalars. Numeric spellings like 80 and 80.0
// represent the same argument at the compiler boundary.
pub(super) fn same_values(a: &Value, b: &Value) -> bool {
    a.as_object().is_some_and(|fields| {
        fields.iter().all(|(key, value)| {
            value == &b[key] || (value.is_number() && value.as_f64() == b[key].as_f64())
        })
    })
}

impl History {
    pub fn new(opening: Option<Preview>) -> Self {
        Self {
            entries: opening.into_iter().collect(),
            ..Self::default()
        }
    }

    pub fn current(&self) -> Option<&Preview> {
        self.entries.get(self.cursor)
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    pub fn navigate(&mut self, action: Action) -> Option<Value> {
        match action {
            Action::Undo if self.can_undo() => self.cursor -= 1,
            Action::Redo if self.can_redo() => self.cursor += 1,
            Action::Restore => (),
            Action::RestorePin(preview) => {
                if same_values(&self.current()?.values, &preview.values) {
                    return None;
                }
                self.accept(preview, None);
            }
            _ => return None,
        }
        self.drag = None;
        self.current().map(|p| p.values.clone())
    }

    pub fn accept(&mut self, preview: Preview, drag: Option<u32>) {
        let matches = |p: &Preview| same_values(&p.values, &preview.values);
        if self.current().is_some_and(matches) {
            // A retry can refresh the frame without invalidating redo.
            self.entries[self.cursor] = preview;
            return;
        }
        self.entries.truncate(self.cursor + 1);
        if drag.is_some() && self.drag == drag {
            // Replace intermediate frames of one pointer gesture. If it
            // returns to its starting values, remove the step altogether.
            self.entries.pop_back();
            if self.entries.back().is_some_and(matches) {
                self.entries.pop_back();
                self.drag = None;
            }
        } else {
            self.drag = drag;
        }
        self.entries.push_back(preview);
        if self.entries.len() > STEPS + 1 {
            self.entries.pop_front();
        }
        self.cursor = self.entries.len() - 1;
    }
}

// Install once for the lifetime of the standalone page. The slider stops
// pointerdown propagation, and remounts may leave focus on the document body.
pub(super) fn use_history_input() -> Signal<Option<u32>> {
    let mut drag = use_signal(|| None);
    use_future(move || async move {
        let mut events = document::eval(INPUT);
        while let Ok(gesture) = events.recv::<Option<u32>>().await {
            drag.set(gesture);
        }
    });
    drag
}

const INPUT: &str = r#"
    let next = 0, pointer;
    const finish = () => {
        if (pointer === undefined) return;
        pointer = undefined;
        dioxus.send(null);
    };
    document.addEventListener('pointerdown', event => {
        if (!event.isPrimary || event.button !== 0) return;
        finish();
        if (!event.target.closest('.parameter-form [data-slider-pointer-capture]')) return;
        pointer = event.pointerId;
        dioxus.send(++next);
    }, true);
    for (const type of ['pointerup', 'pointercancel', 'lostpointercapture']) {
        document.addEventListener(type, event => {
            if (event.pointerId === pointer) finish();
        }, true);
    }
    window.addEventListener('blur', finish);
    document.addEventListener('keydown', event => {
        if (event.defaultPrevented || event.isComposing || event.altKey ||
            !(event.ctrlKey || event.metaKey) || event.target.isContentEditable ||
            event.target.matches?.('input:not([type=checkbox]), textarea, select')) return;
        const key = event.key.toLowerCase();
        if (key !== 'z' && !(key === 'y' && event.ctrlKey && !event.shiftKey)) return;
        const redo = key === 'y' || event.shiftKey;
        const button = document.getElementById(redo ? 'preview-redo' : 'preview-undo');
        if (!button) return;
        event.preventDefault();
        if (pointer === undefined && !event.repeat && !button.disabled) button.click();
    });
"#;
