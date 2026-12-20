# M1-05 · CAD sessions

`cad-runtime` schedules a versioned [Design](model-api.md), a preview
`Scene` and exports from one retained `cad_kit::Job`. The scheduler and
`Mock` need neither a browser nor OCCT. The `web` feature adds the Dioxus
hook. Only `cad-worker` and the non-Wasm `native` adapter enable
`generators/kernel`. Adding a registered model requires no runtime changes.

## Web host

Call `use_cad_engine()` once in the component that owns the design. Keep the
`Copy` handle within that scope. Give each independent design its own session;
multiple views of the same design can share a session.

```rust
// `design` is a reactive Option<parameters::Design> from the form.
let engine = cad_runtime::use_cad_engine();
use_effect(move || engine.generate(design()));
let scene = engine.preview(); // Option<Rc<preview::Scene>>
let manifest = engine.manifest(); // serde_json::Value, initially null
```

* Call `generate` on **every edit**, including `None` for incomplete or
  invalid input. The form handles immediate validation. The kernel adapter
  validates the complete design again through `generators::generate`.
* `preview()` and `manifest()` return the last accepted pair. The geometry
  signal changes only on acceptance. Cloning the `Rc` shares the scene and
  its picking indexes. Use the manifest's `instances` and `parts` to map a
  hit to a part ID; clear stale selections when the revision changes.
* Gate downloads with `can_export()`. Call `export(format, None)` for the
  assembly or `export(format, Some(id))` for one printable part definition.
  An unknown or reference-only part is ignored. `ExportFormat` supports
  `Step`, `Stl`, `Glb`, `ThreeMf`, `Zip` and `Manifest`. Filenames are
  `<model>[-<part>]-r<revision>.<suffix>`; the last three suffixes are
  `3mf`, `zip` and `manifest.json`. The exported manifest includes print
  metadata. The preview manifest's `configuration` is the accepted design.
* `status()` names the last valid revision during replacement or failure.
  `failure()` distinguishes invalid form input, modeling rejection, worker
  errors, traps, serialization errors, timeout and download setup failure.
  An edit can correct a modeling rejection in the same worker. After a
  fatal fault call `restart()` to replace the worker and retry the latest
  complete design with a fresh revision. Exports are never replayed.

Serve `engine-worker.js` alongside the application and the bindgen module
and Wasm at `../cad/cad_worker.js` and `../cad/cad_worker_bg.wasm`. The
separate M0 `web/worker.js` converts its legacy gauge fields into a design
and uses `packet()` for its single-mesh renderer. The M0.5 lab uses the
same scene protocol as the studio.

## Dispatch and ownership

1. `Scheduler::generate(design, now_ms)` advances the revision and clears
   queued exports. The first complete edit starts an epoch; startup loads
   the module and runs a boolean/STEP coupon. The first build is immediate.
   Subsequent edits replace one pending design with a 150 ms debounce.
   `None` cancels pending builds. A synchronous kernel call already running
   may finish.
2. `poll(now_ms)` admits one command at a time. After each input, reply or
   timer event, poll and arm the next `wake_at()` using the same monotonic
   clock. Allow 15 s for startup or a preview and 90 s for an export.
   A bundle can include fine tessellation, several exact STEP writes and
   compression; keep the shorter interactive recovery bound for edits.
   Check for expiry before handling a late reply. On a worker fault, call
   `fault` with the worker's epoch. A trap invalidates that worker even if
   the triggering edit was superseded.
3. Each command and reply carries `(epoch, revision, request)`. Pass replies
   to `receive(ticket, || result)`. Foreign tickets cannot free the active
   slot. An exact completion for superseded work releases the slot without
   decoding its payload, including any job error. Startup belongs to the
   epoch. Repeated exports of the same revision have unique requests.
4. A build replaces the old job before generating with `Quality::Preview`.
   The registered recipe can override its preview tessellation. Success
   retains the exact assembly on the worker. `Scene::decode` validates
   meshes and instances and rebuilds picking indexes. Acceptance requires
   matching configuration, revision on every mesh and the manifest, and
   matching instance-to-part references. Rejection preserves the last
   accepted scene and manifest and disables downloads.
5. Export uses the retained job at the requested epoch and revision. The
   exporter chooses exact solids or manufacturing tessellation for the
   requested format independently of viewport visibility. Only an
   `Artifact` returned by `receive` authorizes a save: the format and part
   must match and the revision must still be current.

The browser sends the design and receives the manifest as JSON strings so
their numbers avoid conversion through JS `Number`. Bindgen copies encoded
scene or artifact bytes out of worker Wasm. `postMessage` transfers the
array buffer. Preview decoding copies it into UI Wasm; artifact bytes go
directly to `Blob`. The host revokes download URLs after one second or on
teardown. The browser decides whether to complete a save. Scope cleanup
detaches callbacks, cancels the timer, terminates the worker and releases
URLs. Timer throttling can delay observing a timeout.

`native::worker::<native::Native>()` returns a command sender and a reply
receiver. Kernel objects stay on the owner thread. The channel transports
an owned scene with shared immutable mesh packets and rebuilt indexes, a
manifest, diagnostics or export bytes. Replace the transport on restart.
Dropping the sender stops the loop once a synchronous call returns. Hard
cancellation of a stuck native kernel would require process isolation.

## Diagnostics and checks

`CadEngine::diagnostics()` returns JSON. `revision` tracks edits, `accepted`
tracks the retained preview, `active` identifies the command in flight.
`diagnostics` carries the current build rejection; successful build warnings
live in `manifest.diagnostics`. `timings` mirrors `manifest.timings_ms`.
Times are milliseconds. `worker`, `start` and `received` are page clock
timestamps for startup receipt, latest dispatch and preview arrival.
`ready` measures startup through coupon receipt; `build` measures dispatch
to preview arrival, excluding debounce. `encoding` includes bindgen;
`transfer` includes scheduling across worker and page time origins; `decode`
includes copying, validation and index construction. `bytes` counts scene
bytes. `artifact` records export duration, bytes, transfer, format, part and
revision. `initialCapacity` and `capacity` measure worker linear memory
capacity at startup and reply, respectively. `coupon` counts STEP bytes.

From a developer shell (`devenv shell` at the repository root):

```sh
cargo test --locked --release -p cad-runtime
scripts/verified.sh cargo test --locked --release -p cad-runtime --features native
cargo clippy --locked --release -p cad-runtime -p lab --target wasm32-unknown-unknown --features cad-runtime/web --no-deps -- -D warnings
ACTION=check scripts/worker.sh
```

`crates/cad-runtime/tests/scheduler.rs` exercises the state machine with a
mock clock and, with `native`, a threaded kernel session. After building
the browser hosts, `scripts/recovery05.mjs` injects delayed invalid designs,
transport errors, malformed replies, traps and timeouts in the lab.

On 2026-12-20 the release runs passed 12 tests without the kernel and 14
with `native`. The latter exercised six formats on a retained gauge, lid-only
manifest export, rejection of an unknown model and invalidation of the old
job. Native and Wasm UI Clippy, and the pinned worker `check` and `clippy`,
passed. These checks cover format signatures, STL decoding and manifest
contents; independent geometry and browser checks are separate.
