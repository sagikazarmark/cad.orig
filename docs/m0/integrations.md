# M0 upstream survey · 2026-12-20

Inspected manifests, packaged sources, examples and [release notes](https://github.com/DioxusLabs/dioxus/releases/tag/v0.7.12) before implementing. Rust stable 1.100.1 for builds; ? = undeclared/unchecked MSRV. Latest GitHub 0.7.12 includes dx toolchain fixes but `cargo info dioxus-native@0.7.12` fails. Use published 0.7.10 pair; direct Cargo + matching wasm-bindgen, no dx (if using dx, match 0.7.10). MA = MIT OR Apache-2.0.

|Source / signal|License, Rust / Dioxus|Host, JS and assessment|
|---|---|---|
|[Dioxus Web](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/web/src/events/mounted.rs) stable 0.7.10, active backports|MA 1.83 / 0.7|browser owns loop; `onmounted`, `use_drop`, wasm-bindgen DOM interpreter. Built.|
|[three-d](https://github.com/asny/three-d/blob/0.19.0/src/window/winit_window/windowed_context.rs) current 0.19.0|MIT ? / independent|Built without window; external WebGL2 via reexported glow 0.17 `from_webgl2_context` → `Context::from_gl_context`; browser, no JS engine dependency.|
|[wgpu](https://docs.rs/wgpu/26.0.1/wgpu/enum.SurfaceTarget.html) 26.0.1 vs current 31|MA 1.84 / independent|Built `webgpu`, `wgsl`, `SurfaceTarget::Canvas`, browser owns events. WebGL needs separate `webgl`/core, downlevel limits, new context and possibly different formats; not enabled.|
|[Dioxus Native example](https://github.com/DioxusLabs/dioxus/tree/v0.7.10/examples/10-integrations/wgpu-texture) 0.7.10, experimental Blitz|MA ? / 0.7|winit/Blitz owns loop, no JS. `use_wgpu`, `CustomPaintSource` via anyrender_vello; upstream example pins wgpu 26.0.1. See E.|
|[dioxus-three](https://github.com/eftech93/dioxus-three) 0.0.4, older host; [trioxus](https://github.com/GoCoder7/trioxus) 0.1.0 newer|MA 1.76 / 0.6; MA ? / 0.7|inspected, Dioxus browser or WebView; both require Three.js, not three-d.|
|[bevy_dioxus](https://github.com/JunichiSugiura/bevy_dioxus) 0.1.1 legacy; [dioxus-in-bevy](https://github.com/carlosdp/dioxus-in-bevy/tree/8f316ad) pre-release|MA ? / 0.2; license not declared in manifest ? / 0.6|inspected, Bevy app/plugin 0.7 desktop or 0.16 native/optional web with bindgen. Wrong ownership, not a canvas adapter.|
|[cadrum](https://docs.rs/cadrum/0.9.3/cadrum/) current 0.9.3, [WASM example](https://github.com/lzpel/opencascade-wasm32-unknown-unknown-example/blob/main/src/main.rs)|MIT ? / independent + OCCT|no window. Native or wasm32-unknown-unknown with bindgen, legacy EH SDK and explicit ctor call. See C/D.|

`cargo search` for `dioxus cadrum`, `dioxus three`, `dioxus wgpu` found no direct published cadrum binding or maintained drop-in Rust viewport covering both replacement and CAD picking. Not proof of absence. Canvas glue, packet, selection, protocol and pipeline here are original.

## Verification matrix

Pass here means the scoped experiment ran on the named system. [Exact commands](../../README.md) · [reproducers and limitations](evidence/failures.md) · [numbers](evidence/summary.md) · [method and isolated copy checks](evidence/method.md).

|ID|Tested combination|Status and evidence|
|---|---|---|
|A|Dioxus Web 0.7.10 + three-d 0.19.0 / glow 0.17.0|**Passed** Chromium WebGL2 [fixed](evidence/a-fixed.png), [live](evidence/a-live.png), [selected](evidence/a-selected.png), [samples](evidence/a.json); Firefox startup smoke passed.|
|B|Same host + wgpu 26.0.1|**Passed** Chromium WebGPU with explicit SwiftShader/Vulkan, [fixed](evidence/b-fixed.png), [live](evidence/b-live.png), [selected](evidence/b-selected.png), [samples](evidence/b.json). **Blocked** in [Firefox](evidence/firefox.log) by missing WebGPU; fallback through wgpu **untested**.|
|C|cadrum 0.9.3 + OCCT 8.0.2 rev0, bindgen 0.2.130|**Passed** dedicated WASM worker in A/B, coupon, rebuilt gauges, all three formats, restart, [error and timeout](evidence/recovery.log).|
|D|Same model and kernel, x86_64-unknown-linux-gnu|**Passed** CLI, [NUC7](evidence/nuc7.json), [NUC8](evidence/nuc8.json), PNG and [cross-reader verification](evidence/geometry.json).|
|E|Dioxus Native 0.7.10, anyrender_vello 0.6.2 + wgpu 26.0.1|**Passed** in-window depth-tested [NUC7](evidence/native7.png) → [NUC8](evidence/native8.png) under Xvfb/Mesa 26.3.1 lavapipe. [Paint sizes](evidence/native.log).|
|F|[Dioxus Desktop](https://docs.rs/dioxus-desktop/0.7.10/dioxus_desktop/) 0.7.10 MA Rust 1.76, Wry 0.53.5, GTK 3.24.52, WebKitGTK 2.54.2 (4.1)|**Passed smoke** [local A iframe](evidence/webview.png), worker ready with real gauge. Initial loopback iframe **failed**. Downloads, B and other operating systems **untested** here.|

### Data and rendering

`model` builds in final print coordinates directly, f64 through modeling and analytic measurements. `preview` has no framework or kernel. Its bincode 1.3.3 packet carries mm, revision, f32 positions/normals, bounds, u32 indices, per-triangle keys and optional parts. A Rust map assigns dense keys in first-seen order; no JS conversion of kernel IDs. Face splits and triangle order survive conversion. STL loader keys are synthetic, one per triangle. Only `?fixed` displays the six-face wedge. The live web view waits for the first CAD packet. The native spike embeds the two reference STLs and links no CAD kernel.

Both views use the same orthographic right-handed Z-up pose, vertex-normal lighting calculated on mesh/selection change, and nearest positive ray/triangle intersection. They expand triangles for a single non-instanced draw with per-face highlight; picking reads the original indices. A uses `CpuMesh`/`Gm<Mesh, ColorMaterial>`, GL clip Z −1..1 and color conversion; B uses an explicit vertex buffer, camera uniform, WGSL, clip Z 0..1 and a matching-size Depth24Plus attachment. Expect minor differences from quantization and antialiasing. A's orthographic height parameter is **relative to eye distance**. No continuous render loop in the web apps. Each mounted panel owns a `View` outside Dioxus state. `use_drop` cancels RAF, removes listeners, disconnects resize tracking, frees the Rust object and guards late initialization. CSS-zero dimensions skip submission. Browser code uses a DPR media-query watcher. The axes show projected X/Y/Z.

### Worker and packaging

`scripts/worker.sh` pins the [upstream cross image](https://github.com/lzpel/cadrum/blob/main/docker/Dockerfile_wasm32-unknown-unknown) by digest, stable Rust 1.97.0 in image, WASI SDK 33 path with rebuilt legacy EH sysroot. No nightly, wasm-opt or hand-stripping. Host bindgen 0.2.130 matches Cargo. `[wasm_bindgen(start)]` retains WASI stubs and calls `__wasm_call_ctors` once before exported methods: without a CRT entry point OCCT type tables need initialization. `ready` follows a real boolean/coupon STEP write (25,967 bytes observed); successful fresh module loads and restart exercise symbol retention.

The build script fetches [prebuilt OCCT archives](https://github.com/lzpel/cadrum/releases/tag/occt-8_0_2_rev0) on a cold target tree. GitHub API SHA-256 metadata, **not an independent signature or Cargo.lock pin**:

* `occt-8_0_2_rev0-x86_64_unknown_linux_gnu.tar.xz`: `a9c4378a0e9d5f4bda3da6892656f1073b350922658a504528940a66cc34626b`
* `occt-8_0_2_rev0-wasm32_unknown_unknown.tar.xz`: `a706e9dafc33ed12ad981bb41ec907f2432b6e5b656cd8bd4fb32bf812ae58d5`

Extracted beside builds in `target/occt-*` and `target/worker/target/occt-*`. `OCCT_ROOT` supports preprovisioning. Host Cargo and worker Cargo registries are separate. Cache the image, registry, SDK and vetted archives for offline builds. Running the app only needs the static modules. Tested `/a/`, `/b/` and sibling `/cad/` under Python's loopback server without COOP/COEP. CAD is separately fetchable but eagerly started; total initial = UI plus worker. No post-start HTTP requests observed during editing and export. Restart loads a fresh module.

`web/controls.js` serializes `build` and `export`, debounces by 150 ms, replaces pending work and drops obsolete answers, including downloads after a newer edit. `web/worker.js` retains one Rust Job; `preview` and `artifact` transfer owned buffers. Remaining copies: OCCT → Rust mesh → packet → encoded bytes → JS typed array; receiver copies into UI WASM, decodes and expands for GPU upload. Export goes through a Blob and temporary URL. No GLB parsing in the edit path. `error`, worker traps or timeout lead to termination and explicit retry, without assuming an interrupt can reach busy WASM. `ready` and worker-instance identity prevent mixing restarts. GPU and download errors have separate paths.

### Native reuse and desktop bridge

E registers a custom paint source in Blitz. It owns the color texture (Rgba8Unorm, one sample), registers a clone for composition, unregisters the previous handle on resize, and drops local state on suspend. The same `Pipeline` implements upload, camera uniform, WGSL draw and depth for E and B. Browser surface creation/configuration/presentation stay in B. E switches via an atomic index outside the GPU state. No visible overflow in the resized clipped panel. Blitz considers a sourced canvas animated; native idle efficiency, pointer capture, picking and complex clip stacks remain open. No second window.

F uses the Dioxus Desktop event loop and system WebView. The Rust host cannot borrow an HTML canvas directly. A complete Web build runs in an iframe loaded via a constrained `fitlab://` local handler. The WASM renderer talks to its own worker, so there is no native geometry IPC here. A native component would need a JS bridge (`document::eval`/IPC, or local byte-serving protocol with a revision token) and WebView-side WASM; evaluate transfer costs separately. Linux WebKitGTK, macOS WKWebView and Windows WebView2 have distinct support and origin rules.

### Feature audit

`scripts/inventory.py` runs `cargo tree -e features` and `cargo tree -d` per package/target and emits [active normal and build dependencies](evidence/licenses.tsv). A and B have separate feature sets; neither links cadrum or native window dependencies. No duplicate active wgpu in B/E; 0.19.4 in the workspace lock is not the paint type. `glow` 0.16 in native graphics dependencies is independent of 0.17 in A. Multiple syn/bitflags versions in tools and desktop trees do not cross a shared public type boundary. C disables PNG; D enables it. Do not combine both web features or build all platforms together.
