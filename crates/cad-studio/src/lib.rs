//! CAD Studio owns solid creation, editing and operation shortcuts.
// Exercise the exact viewport mapping on the host without a browser.
#[cfg(target_arch = "wasm32")]
mod part;
#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "part/picking.rs"]
mod picking;
#[cfg(target_arch = "wasm32")]
mod publish;
#[cfg(target_arch = "wasm32")]
use cad_workspace::{projects::Desk, views};
#[cfg(target_arch = "wasm32")]
use dioxus::prelude::*;
#[cfg(target_arch = "wasm32")]
pub use part::{Author, NewPart, use_author};

#[cfg(target_arch = "wasm32")]
#[component]
pub fn Editor(desk: Desk, author: Author, debug: bool, ready: bool) -> Element {
    let Desk {
        engine,
        target,
        revision_key,
        ..
    } = desk;
    let parts = engine.manifest()["parts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    rsx! {
        for session in [revision_key()] {
            part::Workspace {key:"part-{session}",desk,author,debug,
                if !author.blank() {
                    views::ExportPanel {desk,engine,ready,parts:parts.clone(),target,embedded:false,
                        publish::Publish{desk,ready}
                    }
                }
            }
        }
    }
}
