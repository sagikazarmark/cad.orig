# M0 decision · static web generator and matching CLI

**Proceed with a shared Rust model on cadrum 0.9.3 / OCCT 8.0.2, a dedicated WASM worker and Dioxus Web 0.7.10 with three-d 0.19.0 (WebGL2).** Keep the native CLI for reproducibility. Retain the wgpu 26.0.1 spike as a measured alternative for larger scenes and Native. Start with one static web build plus the worker; no backend service or desktop installer required.

**CAD.** Both default STEP solids from the CLI and from both browser builds passed independent OCP reimport against the supplied references. One solid each, correct guide spacing and hole geometry, dimensions 123.6 × 117 × 10 and 125.6 × 118 × 10 mm. Volumes 32,999.77 and 33,539.77 mm³. STL volumes match the curved approximations (33,001.53 and 33,541.53), with closed, oriented meshes. GLB scale and the separate coupon passed. The same model passed the gap sweep. This establishes gauge feasibility; complex booleans and larger assemblies remain unmeasured.

**Web.** Matched software adapter, Chromium 157 on Linux. Times in ms; edit is worst of the two model p95s excluding 150 ms debounce. See [measurements](evidence/summary.md), [method](evidence/method.md) and [matrix](integrations.md).

|Release path|Live median / p95|Edit p95|Orbit p95: gauge / 111,616 triangles|Gzip incl. CAD|
|---|---:|---:|---:|---:|
|A · three-d|899 / 1,357|62.4|27.5 / 51.4|6.22 MiB|
|B · wgpu|558 / 579|60.9|16.8 / 26.4|6.21 MiB|

Both numerical results are below the provisional 5 s, 500 ms, 33 ms gauge and 20 MiB thresholds here. **Accelerated targets remain unverified.** Cold process state and competing builds can affect startup. No idle redraw observed. Worker capacity was 11,468,800 bytes after both 10 and 100 edits; live allocation unknown. A preview is 70,215 bytes; transfer median ≤0.2 ms. CAD dominates payload (~5.93 MiB gzip) and warm work (~21 ms solid + 18–19 ms tessellation).

**Why A despite B's stress advantage?** A meets generator needs with a short material adapter, no custom shaders and broader observed coverage (including Firefox 160, where B had no WebGPU). B's explicit pipeline and WGSL paid off on stress and reuse, but required browser-specific diagnosis. Both support whole-face selection now. An editor needs stable semantic identities, a spatial index and cheaper highlight updates before choosing a renderer on this evidence. Retest B on real hardware for that workload; avoid shipping both by default.

**Desktop.** Prefer CLI plus local web initially. For a required native host, prefer the Native custom paint path: same wgpu pipeline, embedded depth, real resize and model switch. Validate events and continuous redraw cost next. Desktop WebView proved the bundled web app can run via a custom protocol; it adds WebKit/platform packaging and a process boundary without demonstrating native mesh transfer.

**Keep** validated inputs, model/export library, packet, pose/ray tests, revision and export rules. **Rewrite** the prototype DOM/status glue around typed events before expanding it. **Discard** fixture embedding, benchmark globals and synthetic face keys from product builds. Release gates: [license, provenance and static relinking review](notices.md), accelerated and cross-platform tests, larger model memory and recovery from asynchronous device loss. **Smallest next M1 task:** add one independently specified, rights-cleared rack cross-section to the model library with a dimensional round-trip test before adding controls.
