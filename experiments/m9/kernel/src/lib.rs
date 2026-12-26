#![cfg(target_arch = "wasm32")]

mod probe;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    cadrum::wasi_stub_anchor();
    unsafe extern "C" {
        fn __wasm_call_ctors();
    }
    // SAFETY: same startup as cad-worker. Bindgen calls start once per
    // single-threaded module before use. This target has no CRT startup.
    unsafe { __wasm_call_ctors() };
}

#[wasm_bindgen]
pub fn experiment(case: &str) -> Result<Vec<u8>, JsValue> {
    probe::run(case).map_err(|error| JsValue::from_str(&format!("{error:#}")))
}
