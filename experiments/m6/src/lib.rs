pub mod campaign;
pub mod document;
mod engine;
mod kernel;
#[cfg(test)]
mod tests;
pub use kernel::probe;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn anchor() {
    cadrum::wasi_stub_anchor();
    unsafe extern "C" {
        fn __wasm_call_ctors();
    }
    // SAFETY: once per fresh module at bindgen startup, before any C++ use,
    // matching cad-worker. wasm32-unknown-unknown has no CRT startup here.
    unsafe {
        __wasm_call_ctors();
    }
}
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=performance)]
    fn now() -> f64;
}
#[cfg(not(target_arch = "wasm32"))]
fn now() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1000.
}
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn probes() -> String {
    probe().to_string()
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn experiment(repeats: usize) -> String {
    let doc = document::read(campaign::PLATE).unwrap();
    let mut files = std::collections::BTreeMap::new();
    let rows = campaign::samples(&doc, repeats, |name, data| {
        files.insert(name.to_string(), data);
    });
    serde_json::json!({"rows":rows,"files":files}).to_string()
}
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn cold() -> Vec<u8> {
    campaign::first(campaign::PLATE)
}
