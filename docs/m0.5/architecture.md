# M0.5 architecture

**Use a static Dioxus Web client, a dedicated local CAD worker and a matching
CLI.** Keep one wgpu drawing implementation. Build the browser client with
both web backends by default, with separate forced variants for diagnosis.
The [decision](decision.md) limits this recommendation to private development.

## Code and ownership

```text
Browser main thread                       dedicated worker (separate WASM)
lab::Generator -> use_cad_engine  <---->  engine-worker.js -> cad-worker::Job
   |             cad-runtime::Scheduler       ^                |
   |             preview::Packet              |                v
   v                                    module bootstrap   model -> cadrum / OCCT
preview::Scene + Pose + Hit                                   ^
   |                                                          |
dioxus-viewport::Viewport -> view-wgpu::Web -> Pipeline     cad-cli (host)
                                                 ^
native -> Blitz/winit host -> custom paint ------+
       -> model (synchronous in this experiment)
```

Arrows show calls; the worker sends data back through a message port.
`preview` is shared throughout. It contains no kernel, Dioxus or GPU code.
`model` owns dimensions, validation, solid construction, tessellation and
exports. The host chooses how to run it. `cad-runtime` has a pure scheduler,
mock, optional thread adapter and optional web driver. The renderer and web
component have no dependency on that runtime. See the [dependency inventory](evidence/licenses.tsv)
and [graph assertions](../../scripts/inventory.py). Cargo resolves features
per invocation; compiling the entire workspace on one target would combine
incompatible platform and backend choices.

|Boundary|What crosses it|Lifetime and cost|
|---|---|---|
|Form → scheduler|Two raw fields, command and ticket|Every edit supersedes previous work, including invalid input. One pending build and one active job.|
|Worker → UI|Manifest and versioned packet or requested file|Transfer JS buffer ownership, copy packet into UI WASM and decode. The solid stays on its owner. No kernel handles in props.|
|UI → viewport|`Geometry(Rc<Scene>)`, signals and options|Memoize the scene. Clones share BVHs and packets. Pointer equality avoids an array scan.|
|Scene → GPU|Unique indexed meshes, line lists and instance records|Each canvas owns a cache. Geometry replacement can reuse unchanged `Arc<Packet>` allocations. A new allocation counts as a new mesh.|
|Input → scene → renderer|`Pose`, projection, normalized ray, optional `Hit`|Pick CPU geometry once, then update a 96-byte uniform on each affected view. No readback in the input path.|
|Native → custom paint|Shared wgpu device, registered textures|One depth buffer and mesh cache per source. Only dirty views redraw.|

## Data flow and failure boundaries

1. The first valid request boots a worker and runs the coupon. Build the
   latest input once ready. The last accepted geometry stays visible while
   waiting, during invalid edits and on failure. Export requires current
   successful work. A separate request ID distinguishes repeated exports
   at the same revision. [Scheduler rules and copies](cad-runtime.md).
2. The worker produces B-rep STEP, triangulated STL in mm and Y-up GLB in
   metres. The preview is a separate, right-handed Z-up mm representation.
   The UI validates the reply and shares a scene. The BVH, camera, selected
   instance/part/face and GPU caches are derived state. Geometry authority
   stays with the solid; GPU data cannot reconstruct an editable STEP model.
3. Use a fresh revision for changed geometry. A hidden or replaced occurrence
   loses selection. Several instances can share a part and mesh; occurrence
   ID disambiguates them. One part per translated body, no hierarchy or
   general transforms. A body can have an RGB color and visibility.
   [Wire format, compatibility and hit rules](geometry.md).
4. `Viewport` observes its own canvas, poses and options. A failed view
   shows an error; the worker can still export. Destroy and remount a failed
   canvas. A worker trap needs a new worker. A modeling rejection can recover
   on the next edit. No automatic replay of downloads. Both examples work
   with all other panels unmounted.

## Tradeoffs

* **Rendering:** Three-d remains the small WebGL2 reference. The shared
  wgpu path costs more bytes on the web when GL is enabled, but supports
  GPU highlighting, large repeated objects and the same desktop pass.
  Keep the browser-specific wgpu surface separate from WGSL and drawing.
  [Renderer internals](rendering.md) · [measurements](benchmarks.md).
* **Multiple views:** independent devices simplify teardown, failure isolation
  and WebGL ownership. Three canvases can triple mesh buffers, depth targets,
  pipelines and initialization cost; WebGL context limits also apply.
  WebGPU could share a device and per-device cache; that introduces shared
  loss recovery, reference counting and per-view uniforms. WebGL contexts
  cannot share buffers this way. A single canvas with scissor rectangles is
  a different tradeoff for a large fixed grid: one context, coupled DOM
  layout, hit routing and composition. Use separate mounts for a few views;
  revisit after testing several large models in parallel.
* **Responsiveness:** the worker isolates the kernel, while validation,
  BVH construction, edge inference and upload still run on the UI thread.
  Prefer shared geometry for repeated parts. For very large unique models,
  measure moving preprocessing to another worker, streaming chunks, and
  bounding memory before expanding scope. No hard cancellation of native
  FFI calls; the tested thread adapter can be replaced by a process if needed.
* **Desktop:** the CLI is the reproducible local generator. The Native spike
  uses a custom host to work around missing input and redraw support.
  WebView keeps browser code but adds platform web-engine and packaging
  dependencies. No desktop distribution claim. [Native evidence](native.md).
* **Build:** stable host Rust and a pinned separate stable worker toolchain.
  The local file server needs loopback or HTTPS, correct module/WASM MIME
  types and sibling `cad/` assets. No remote model service, shared memory,
  COOP/COEP, Dioxus CLI or runtime Node dependency. Keep the two WASM
  modules and glue from the same revision together. [Build trust](distribution.md).

## Retention

Keep the model, geometry, runtime, pipeline and host adapters as separate
workspace crates. `lab` owns demo controls, synthetic scenes, telemetry and
routes. Keep A, B and WebView for regression checks. Exclude old global JS
APIs, the test worker bindings, stress meshes and browser instrumentation
from a future product build. No API stability promise, persistent document
schema, undo history, topological naming or product editor in this milestone.

## Independent review map

Start with `git diff ca9c001..HEAD` and compare the [plan](plan.md) and
[decision](decision.md) with the observed results. Paths below are relative
to the repository root.

|Check|Implementation|Independent evidence or countercheck|
|---|---|---|
|Backend claim, loss, depth, line bias, cache lifetime|`crates/view-wgpu/src/{web.rs,lib.rs,geometry.rs,mesh.wgsl}`|`crates/view-wgpu/src/tests.rs`, `scripts/test05.mjs`, `scripts/browser05.mjs`, `docs/m0.5/evidence/renderer-rtx.log`|
|Reactive state and cleanup|`crates/dioxus-viewport/src/lib.rs`, `crates/lab/src/{main.rs,scenes.rs}`, `web/lab.html`|`scripts/test05.mjs`, `scripts/interaction05.mjs`, `docs/m0.5/evidence/browser.json`|
|Job exclusivity, obsolete errors, downloads, timeout and teardown|`crates/cad-runtime/src/{lib.rs,web.rs,native.rs}`, `web/engine-worker.js`, `crates/cad-worker/src/lib.rs`|`crates/cad-runtime/tests/scheduler.rs`, `scripts/recovery05.mjs`, `scripts/verify.py`|
|Wire validity, camera, edge extraction, BVH result and memory|`crates/preview/src/{lib.rs,scene.rs}`|`crates/preview/tests/geometry.rs`, `crates/preview/examples/picking.rs`, `docs/m0.5/evidence/picking*.csv`|
|Dimensions, boolean order and precision|`crates/model/src/{lib.rs,workloads.rs,workloads/parts.rs}`, `crates/model/examples/workloads.rs`|`scripts/workloads{.mjs,-worker.mjs,.py}`, `docs/m0.5/evidence/workloads*.json`|
|Native events, texture persistence and idling|`crates/native/src/{host.rs,main.rs,paint.rs}`|`scripts/native.py`, `docs/m0.5/evidence/native*.log`|
|Timing and comparison fairness|`scripts/{bench.sh,bench.mjs,summary05.py}`, `crates/demo/src/{view.rs,three.rs}`, `web/{canvas.js,controls.js,worker.js}`|`docs/m0.5/evidence/{rtx,rtx-headed,swiftshader,interaction}.json`, [method](benchmarks.md)|
|Toolchain trust and license scope|`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `devenv.{nix,lock,yaml}`, `scripts/{occt.sh,occt.sha256,verified.sh,worker.sh,ui.sh,inventory.py}`|[Distribution](distribution.md), `docs/m0.5/evidence/{distribution.txt,licenses.tsv,archive.log,archive-hashes.txt}`|
