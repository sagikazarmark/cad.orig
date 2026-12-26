use dioxus::prelude::*;
use wasm_bindgen::{JsCast, closure::Closure};

#[derive(Clone, Copy)]
pub(crate) struct Mount(pub Signal<usize>);

pub fn element(id: &str) -> Option<web_sys::HtmlElement> {
    web_sys::window()?
        .document()?
        .get_element_by_id(id)?
        .dyn_into()
        .ok()
}
pub fn focus(id: String) {
    focus_then(id, |_| {});
}

pub fn reveal(id: String) {
    focus_then(id, |element| element.scroll_into_view());
}

/// The destination may be mounted by the next render. Never focus a
/// replacement document that happens to use the same element ID.
pub fn focus_then(id: String, after: impl FnOnce(web_sys::HtmlElement) + 'static) {
    let Mount(key) = consume_context();
    let mount = *key.peek();
    let cb = Closure::once_into_js(move || {
        if !key.try_peek().is_ok_and(|value| *value == mount) {
            return;
        }
        if web_sys::window()
            .unwrap()
            .document()
            .unwrap()
            .active_element()
            .is_some_and(|e| e.tag_name() == "INPUT" && e.id() != id)
        {
            return;
        }
        if let Some(b) = element(&id) {
            let _ = b.focus();
            after(b);
        }
    });
    let _ = web_sys::window()
        .unwrap()
        .request_animation_frame(cb.unchecked_ref());
}
