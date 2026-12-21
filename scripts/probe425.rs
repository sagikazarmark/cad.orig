use dioxus::prelude::*;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

#[cfg(feature = "internal")]
mod memory;

#[cfg(feature = "stats")]
#[global_allocator]
static ALLOC: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;

#[cfg(feature = "stats")]
#[wasm_bindgen]
pub fn live_bytes() -> usize {
    let s = ALLOC.stats();
    s.bytes_allocated.wrapping_sub(s.bytes_deallocated)
}

#[cfg(feature = "stats")]
#[wasm_bindgen]
pub fn live_count() -> usize {
    let s = ALLOC.stats();
    s.allocations.wrapping_sub(s.deallocations)
}

thread_local! {
    static HELD: RefCell<[Option<Box<[u8]>>; 4]> = const { RefCell::new([None,None,None,None]) };
}

#[wasm_bindgen]
pub fn hold(count: usize) {
    HELD.with_borrow_mut(|slots| {
        for (i, slot) in slots.iter_mut().enumerate() {
            *slot = (i < count).then(|| vec![11u8; 4096].into_boxed_slice());
        }
    });
}

#[wasm_bindgen]
pub fn churn(n: usize) {
    for i in 0..n {
        let mut v = std::hint::black_box(vec![i as u8; 64]);
        v.resize(192, 0);
        std::hint::black_box(v);
    }
}

#[component]
fn Child() -> Element {
    let buf = use_hook(|| std::rc::Rc::new(vec![1u8; 8192]));
    rsx! { output { "{buf.len()}" } }
}

fn app() -> Element {
    let mut tick = use_signal(|| false);
    let mut show = use_signal(|| false);
    rsx! {
        button { id: "tick", onclick: move |_| tick.toggle(), "{tick}" }
        button { id: "show", onclick: move |_| show.toggle(), "Toggle" }
        if show() { Child {} }
    }
}

fn main() {
    dioxus::web::launch::launch_cfg(app, Default::default());
}
