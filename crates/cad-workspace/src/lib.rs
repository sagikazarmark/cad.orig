//! Browser services and shared assembly and inspection workspaces.
pub mod assembly;
pub mod files;
pub mod focus;
mod icons;
pub mod measure;
#[cfg(feature = "profile-memory")]
mod memory;
pub mod prepare;
pub mod projects;
pub mod services;
pub mod shell;
pub mod templates;
pub mod views;
pub use icons::{Icon, icon};

/// Avoid the automatic web logger's persistent User Timing entries per signal.
pub fn launch(app: fn() -> dioxus::prelude::Element) {
    std::panic::set_hook(Box::new(|p| {
        web_sys::console::error_1(&p.to_string().into())
    }));
    dioxus::web::launch::launch_cfg(app, Default::default());
}

pub fn query() -> web_sys::UrlSearchParams {
    web_sys::UrlSearchParams::new_with_str(&web_sys::window().unwrap().location().search().unwrap())
        .unwrap()
}

pub fn field_focused() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .is_some_and(|e| e.matches("input:not([type=checkbox]):not([type=radio]),select,textarea,[contenteditable=true]").unwrap_or(false))
}
