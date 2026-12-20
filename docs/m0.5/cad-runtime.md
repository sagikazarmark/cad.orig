# M0.5-03 · CAD sessions

`cad-runtime` has three configurations. The default builds the scheduler and
`Mock` without Dioxus or a kernel. `native` adds a `model` backend and a
channel adapter. `web` adds a Dioxus hook and a dedicated module Worker.
`model` is a host-only optional dependency. The browser UI can start, stop,
and export independently of any canvas.

## Web API

Call `use_cad_engine()` inside the component that owns the input fields.
The `Copy` handle points to two component-scoped Dioxus signals. Keep it
within that lifetime. Each hook instance owns its own session.

```rust
let engine = use_cad_engine();
let model = use_signal(|| "nuc7".to_owned());
let gap = use_signal(|| "0.30".to_owned());
use_effect(move || engine.generate(&model(), &gap()));
```

* `generate(&self, model: &str, gap: &str)` takes the raw fields on first
  render and each edit, including invalid edits. Models are `nuc7` and `nuc8`;
  gap is mm per side from 0 through 1 inclusive.
* `preview()` returns `Option<Arc<preview::Packet>>`. Only accepted geometry
  updates this signal, so a memo that builds a scene from it can retain its
  acceleration structure across status changes. Cloning the Arc shares the
  packet. A restart, failed job or new edit keeps the previous preview.
* `status() -> String` labels the last valid revision while a new one is
  pending or failed. `restart()` replaces the worker and immediately retries
  the latest valid fields with a fresh revision. If the current fields are
  invalid, the worker waits for a valid edit. There is no automatic replay.
* `can_export() -> bool` gates `export(ExportFormat::{Step, Stl, Glb})`.
  Calls while busy, failed or stale are ignored. Accepted artifacts trigger
  a browser download such as `nuc8-r4.step`. Blob URLs are revoked after
  one second or on scope teardown. A download event cannot guarantee the
  user saved the file.
* `diagnostics() -> String` returns JSON. `revision` identifies the latest
  inputs; `accepted`, `manifest` and its `timings_ms` (also `timings`) refer
  to the last good preview. `active` identifies the dispatched command.
  `capacity` and `initialCapacity` are worker WASM linear memory bytes at
  reply and ready, not live allocations. `coupon` counts startup STEP bytes.
  `worker`, `start` and `received` are page performance timestamps for ready,
  most recent dispatch and preview arrival. `ready` measures startup request
  to coupon completion and receipt; `build` measures dispatch to receipt,
  excluding debounce. `encoding` times `job.packet()` including bindgen;
  `transfer` measures send to handler entry across performance time origins,
  including scheduling, subject to clock precision. `decode` includes the
  typed-array copy, decoding and first validation. All times are milliseconds.
  `bytes` counts packet bytes. `artifact` records export time (`ms`), format,
  revision, byte count and transfer. Missing metrics are null.

Serve `engine-worker.js` beside the lab index, with `../cad/cad_worker.js`
and its WASM served as ES module and `application/wasm`. A nested prefix
works with this relative layout. M0's separate `worker.js` and `controls.js`
remain in use by the original demos.

## Protocol and lifecycle

1. The first valid edit starts a fresh epoch. `start` initializes the module
   and runs the existing boolean/STEP coupon before `ready`. Edits during
   startup update the desired build without restarting initialization.
2. `Scheduler::poll(now_ms)` admits at most one start, build or export at a
   time. The first build is immediate; edits replace one pending value and
   move its deadline by 150 ms. Invalid edits bump the revision and clear
   pending work. A busy synchronous kernel call runs to completion.
3. Every command and response carries `(epoch, revision, request)`. The
   epoch identifies the worker; request numbers disambiguate repeated exports
   of one revision. `receive` ignores foreign tickets without clearing the
   watchdog. An exact completion of superseded work releases the busy slot
   before discarding its payload, including any job error. `ready` is scoped
   to startup. The scheduler checks the reply type, packet revision and
   validity, and requested artifact format. Export never rebuilds geometry.
4. A recoverable `ModelingError` on the current build suspends dispatch until
   an edit or explicit restart. The worker stays alive. `failure()` reports
   `InvalidParameters`, `Modeling`, `Worker`, `Trap`, `Timeout`, `Serialization`
   or `Download` separately. GPU errors are scoped to a viewport. A malformed
   reply, transport failure, worker trap or 15-second watchdog failure stops
   the session. A stuck worker cannot process a
   cancellation message; the web driver terminates it. A single timer tracks
   the next deadline, including URL cleanup. Component teardown drops the
   signal state: clear the timer, detach callbacks, terminate the worker and
   revoke outstanding URLs. Background-tab timer throttling can delay this
   watchdog; a late response is checked against the absolute deadline.

The worker holds one `Job` and frees it before replacement. The bootstrap
marshals typed requests to bindgen and posts metadata and transferable
`Uint8Array` buffers. Packet encoding allocates in kernel WASM, bindgen
copies into a JS buffer, and transfer moves ownership to the window. Rust
copies the preview into UI WASM and deserializes owned vectors before sharing
the packet. Export bytes go from the transferred array directly to `Blob`,
which can copy them. No shared memory or cross-origin isolation is needed.

## Other hosts and tests

Drive `Scheduler` with monotonic milliseconds. After every input, reply or
deadline, call `poll`, execute the returned `Command` if present, and arm the
next absolute `wake_at()` if any. Route replies through
`scheduler.receive(ticket, || result)`; only a returned `Artifact` authorizes
a save. On disconnection call `fault(epoch, FailureKind::Worker, reason)`. Replace the transport
on restart. With `native::worker::<native::Native>()` the caller gets an mpsc
sender and receiver. OCCT stays on the owner thread and the preview packet
and manifest are cloned for the channel. The native thread exits after sender
drop and completion of any current synchronous call. Rust cannot forcibly
stop a stuck native kernel thread; use process isolation for hard cancellation.
`Mock` returns a fixed wedge and marker bytes. Tests can deliver its replies
in any order with no wall-clock waits.

```sh
cargo test --release -p cad-runtime
scripts/verified.sh cargo test --release -p cad-runtime --features native
scripts/verified.sh cargo clippy --release -p cad-runtime --features native --all-targets
cargo clippy --release -p cad-runtime --target wasm32-unknown-unknown --features web
```

### Executed checks · Linux, 2026-12-20

* Rust 1.100.1: [nine deterministic tests and ten with native](evidence/units.log)
  passed, including the thread/channel build of NUC8
  at 0.60 mm, STEP and GLB header checks, and STL decoding. Both Clippy runs
  above passed with `-D warnings`. The mock tests cover edits during startup,
  coalescing while busy, invalid fields, stale errors and artifacts, duplicate
  exports, malformed previews, timeout in each operation and explicit retry.
* Chromium 157.0.8103.78, Playwright, `/auto/?cad`, WebGPU hidden and
  SwiftShader enabled: `-1` kept the r1 preview. Changing to NUC8 and 0.60 mm
  gave r4, 126.20 × 118.00 × 10.00 mm. Browser downloads `nuc8-r4.step`,
  `.stl` and `.glb` contained 58,386, 87,284 and 62,036 bytes respectively.
  Restart reached r5 with the same dimensions and no console errors.
  The [separate geometry checks](evidence/geometry.json) cover both models at
  0.30 from automatic and deliberately unavailable forced WebGPU builds.
* An isolated Dioxus hook smoke run under `/sub/test/`, with rendering
  omitted, observed three URL revocations and no fourth download when an edit
  immediately followed STEP dispatch. Replacing the next build's gap with
  `NaN` produced an error with last valid r2; pressing retry rebuilt 0.45.
  This predates the [in-place modeling recovery test](evidence/recovery.log).
  Dropping the next outgoing request produced
  `CAD timeout (15 s)` with last valid r5. Retry succeeded; unmount left zero
  workers. This was an ad hoc Playwright run with a temporary host; the
  committed deterministic tests cover the scheduling decisions. Browser
  crash, WASM trap and browser-level download denial were not induced.

Implementation references: Dioxus 0.7.10
[`use_signal`](https://docs.rs/dioxus-hooks/0.7.10/src/dioxus_hooks/use_signal.rs.html),
web-sys 0.3.107 [`Worker`](https://docs.rs/web-sys/0.3.107/web_sys/struct.Worker.html),
wasm-bindgen 0.2.130
[`Closure`](https://docs.rs/wasm-bindgen/0.2.130/wasm_bindgen/closure/index.html).
Callbacks remain owned by their session or timer until the corresponding
browser registration is removed.
