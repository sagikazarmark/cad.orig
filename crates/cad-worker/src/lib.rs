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

/// Standalone measurement harness only. The UI worker always uses Job.
#[wasm_bindgen]
pub struct Workload(model::workloads::Output);
#[wasm_bindgen]
impl Workload {
    #[wasm_bindgen(constructor)]
    pub fn new(
        name: &str,
        quality: &str,
        strategy: &str,
        input: &[u8],
    ) -> Result<Workload, String> {
        model::workloads::run(name, quality, strategy, input, now)
            .map(Workload)
            .map_err(|e| format!("{e:#}"))
    }

    pub fn report(&self) -> String {
        self.0.report.to_string()
    }

    pub fn take(&mut self, extension: &str) -> Result<Vec<u8>, String> {
        Ok(std::mem::take(match extension {
            "step" => &mut self.0.step,
            "stl" => &mut self.0.stl,
            "glb" => &mut self.0.glb,
            _ => return Err("unsupported format".into()),
        }))
    }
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
