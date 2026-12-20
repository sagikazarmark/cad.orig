use wasm_bindgen::prelude::*;
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=performance)]
    fn now() -> f64;
}

#[wasm_bindgen(start)]
pub fn start() {
    cadrum::wasi_stub_anchor();
    unsafe extern "C" {
        fn __wasm_call_ctors();
    }
    // SAFETY: bindgen's single start call, before any CAD operation, in a fresh
    // single-threaded module. No CRT entry point initializes the OCCT statics.
    unsafe { __wasm_call_ctors() };
}
#[wasm_bindgen]
pub fn smoke() -> Result<Vec<u8>, String> {
    model::coupon().map_err(|e| e.to_string())
}
#[wasm_bindgen]
pub struct Job(model::Gauge);
#[wasm_bindgen]
impl Job {
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, gap: &str, rev: u32) -> Result<Job, String> {
        model::generate(name, gap, rev, now)
            .map(Job)
            .map_err(|e| e.to_string())
    }
    pub fn packet(&self) -> Vec<u8> {
        self.0.packet.encode()
    }
    pub fn manifest(&self) -> String {
        self.0.manifest.to_string()
    }
    pub fn export(&self, ext: &str) -> Result<Vec<u8>, String> {
        self.0.export(ext).map_err(|e| e.to_string())
    }
}
