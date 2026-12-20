# Architecture · Part Studio

The browser and CLI are two consumers of one catalog. The two applications
share a shell; `?model=nuc-rackmount` and `?model=enclosure` can each start
directly without creating a design for the other. The host knows no
dimensions, model IDs or device-specific widget rules.

```text
                              parameters
                     Serde + Schemars + diagnostics
                       /             |               \
        dioxus-parameters       generators           cad-kit
        form + forms demo     /           \       parts, STEP, mesh,
                         recipes only    + kernel    GLB, 3MF, ZIP
                             |              |       /     |
                             |           model ----'    cadrum/OCCT
                             |              |
 studio UI WASM              |     cad-worker WASM  OR   cad CLI
 ┌───────────────────────────┴─┐    ^         |          (native)
 │ Dioxus 0.7.10 · cad-runtime ├────┘         |
 │     forms      scheduler    │   Design     |
 │     parts      downloads    │ <────────────┘
 │     dioxus-viewport × 1–3   │   Scene + manifest / bytes
 └─────────┬───────────┬───────┘
         preview    view-wgpu (wgpu 26.0.1)
         CPU BVH    WebGPU → WebGL2
```

Arrows between realms are messages. The worker has no DOM, form or GPU
dependency. UI builds use the schema/validation half of `generators`.
The optional `kernel` feature enables `Build`, `cad-kit`, and `model`
(legacy gauge construction). Build the two WASM targets separately to
avoid feature unification. The CLI uses the catalog directly; no graphics
adapter or Dioxus event loop is needed. The native runtime adapter supports
the same scheduled protocol for asynchronous hosts. The CLI has no need
for debounce or worker lifetimes.

## What changed since M0.5

* `parameters::Spec` holds data and a validation function pointer. Serde
  handles decoding at the boundary. `generators::entry::<T>()` binds one
  typed recipe to one erased function pointer at compile time. No dynamic
  plugins, global constructor registration, or extra procedural macros.
* A [retained job](model-api.md) owns each exact solid and a separate
  [placed scene](assemblies.md). The worker transfers one validated scene
  instead of exposing topology pointers. The GL and WebGPU paths share
  shader, vertex, edge and selection logic. Legacy A/B and the lab retain
  their own HTML and measurement conventions.
* The [scheduler](runtime.md) invalidates export on **every edit**, even a
  partial number. The current versioned document must match the accepted
  manifest. A valid import replaces the form and can change models. Invalid
  files leave the current document intact. Preview selection, visibility,
  camera and theme are separate signals. Debug frame JSON is opt-in.
* `model` still contains the legacy workload benchmark and links `cad-kit`
  for packet conversion. `generators` contains a `nuc-gauge` compatibility
  shim for old manifest keys. Remove both dependencies from new product
  builds once the older lab can be retired. Native desktop integration and
  three-d stay separate experiments.

## Review checkpoints

|Concern|Code|Countercheck|
|---|---|---|
|Input contract|`crates/parameters/src/lib.rs`, `crates/generators/src/lib.rs`|`scripts/cli1.sh`, `crates/dioxus-parameters/src/bin/forms.rs`|
|Solid geometry|`crates/generators/src/{rack,enclosure,gauge,washer}.rs`|[Reference](reference.md), [independent readers](verification.md)|
|Placement and exports|`crates/cad-kit/src/{lib,packet,features,export}.rs`|`crates/cad-kit/tests/assembly.rs`, `scripts/verify1.py`|
|Scheduling and transfer|`crates/cad-runtime/src/`, `crates/cad-worker/src/lib.rs`, `web/engine-worker.js`|`crates/cad-runtime/tests/scheduler.rs`, `scripts/recovery05.mjs`|
|Reactive state|`crates/studio/src/`, `web/studio.html`, `crates/dioxus-parameters/src/`|`scripts/test1.mjs`, `scripts/forms1.mjs`, `scripts/compat1.mjs`|
|Measurement|`scripts/bench1.mjs`, `scripts/summary1.py`, `crates/generators/examples/quality.rs`|[Method](benchmark-method.md), [clock correction](workload-timing.md)|
|Release engineering|`scripts/{worker,verified,occt,m1-relink}.sh`, `Cargo.lock`|[Distribution](distribution.md)|
