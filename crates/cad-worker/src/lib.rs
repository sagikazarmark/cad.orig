use wasm_bindgen::prelude::*;

// Keep in sync with cad-runtime/web.rs and engine-worker.js.
const PROTOCOL: u32 = 1;

#[wasm_bindgen]
pub fn protocol() -> u32 {
    PROTOCOL
}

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
pub struct Job(cad_kit::Job);

// Each module instance belongs to a dedicated single-flight worker. Never
// share OCCT objects between workers; termination discards the whole cache.
thread_local! {
    static CACHE: std::cell::RefCell<cad_kit::BuildCache> = Default::default();
}

#[wasm_bindgen]
impl Job {
    #[wasm_bindgen(constructor)]
    pub fn new(design: &str, rev: u32) -> Result<Job, JsValue> {
        Self::display(design, rev, false)
    }
    pub fn display(design: &str, rev: u32, fine: bool) -> Result<Job, JsValue> {
        cad_input::preflight(design.as_bytes(), cad_input::DESIGN_BYTES)
            .map_err(|d| JsValue::from(serde_json::json!([d]).to_string()))?;
        let design = serde_json::from_str(design)
            .map_err(|e| JsError::new(&format!("Invalid design document: {e}")))?;
        CACHE
            .with_borrow_mut(|cache| {
                let quality = if fine {
                    cad_kit::Quality::Manufacturing
                } else {
                    cad_kit::Quality::Preview
                };
                cad_documents::generate_cached(&design, rev, quality, now, cache)
            })
            .map(Job)
            .map_err(|errors| serde_json::json!(errors).to_string().into())
    }
    pub fn scene(&self, protocol: u32) -> Vec<u8> {
        // An old UI and old worker JS could both skip negotiation. Even old
        // bindgen glue passes zero for a missing WASM integer argument. Throw
        // through its existing Vec ABI so the worker sends a readable error.
        if protocol != PROTOCOL {
            wasm_bindgen::throw_str(
                "CAD protocol mismatch. Reload the page or update the UI and CAD worker together.",
            );
        }
        self.0.scene.encode()
    }
    /// Legacy single-mesh measurement pages only.
    pub fn packet(&self) -> Result<Vec<u8>, String> {
        let [body] = self.0.scene.bodies() else {
            return Err("Expected one preview body".into());
        };
        Ok(body.encode_legacy_packet())
    }
    pub fn manifest(&self) -> String {
        let job = &self.0;
        if job.manifest["configuration"]["model"] != "assembly" {
            return job.manifest.to_string();
        }
        // Bound pairwise kernel work on the preview path. Larger assemblies
        // remain available to the explicit, unbounded CLI interference check.
        let mut manifest = job.manifest.clone();
        if job.assembly.instances.len() <= 8 {
            let report = job.interference();
            manifest["interference"] = serde_json::json!(report.pairs);
        }
        manifest.to_string()
    }
    pub fn export(&self, ext: &str, part: Option<String>) -> Result<Vec<u8>, String> {
        cad_documents::manufacturing::transfer(&self.0, ext, part.as_deref())
            .map_err(|e| e.to_string())
    }
}
