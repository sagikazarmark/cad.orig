# M0.5 implementation and acceptance tracker

Baseline: ca9c001. Keep `docs/m0` immutable. Keep the two old demos and
WebView as regression targets; new examples use a Rust Dioxus host. No
release or M1 work. Record exact limitations alongside each measured run.

## Order, dependencies and ownership

1. [x] Inspect M0 sources, docs, scripts, local fixtures and environment.
   Six checksums and eight Rust tests pass. M0 startup and recovery passed
   in Chromium, including 20 remounts per renderer. Found toolchain
   mismatch (plain devenv selects rustc 1.99.1; repository pins 1.100.1).
2. [x] P0/01,04 + P1/05: renderer workstream owns `view-wgpu`, WGSL,
   renderer notes and CPU/upload accounting. Compare original A with forced
   WebGPU, forced WebGL2 and automatic choice. Prove real backend via adapter
   and pixels, including missing WebGPU. Keep selection/camera uniform-only.
   Check depth, feature lines, instancing, visibility, loss and cleanup.
3. [x] P0/03: runtime workstream owns `cad-runtime`, worker bootstrap and
   runtime notes. Single active operation, coalescing, epoch and revision
   checks before accepting errors or exports. Deterministic failure tests;
   preserve preview and retry latest explicitly. Exercise real downloads.
4. [x] P1/06 (prerequisite for viewport): geometry workstream owns `preview`,
   picks, camera, BVH experiments and geometry notes. Keep existing APIs,
   validate wire and STL, compare transformed nearest hits, timings and memory.
5. [x] P0/02: integration owns `dioxus-viewport`, browser examples, original
   demo adapter, build and test orchestration. Three mounted canvases share
   geometry, independent pose, controlled selection, DPR, resize, mount cycles,
   axis cue, projection, errors. Check interactions, pixels and idle draws.
6. [x] P1/07: modeling workstream owns `model`, workload exports in
   `cad-worker`, workload runners and notes. Measure eight workload families,
   precision and boolean strategies on host and WASM, invalid input and
   independent geometry checks. Keep default gauges and CLI compatible.
7. [x] P1/10: distribution workstream owns provisioning, devenv, worker
   build and distribution notes. Verify archive hashes before use, check
   source provenance, SDK, license/relink gaps; retain pinned container.
8. [x] P1/08: integration runs fresh-process alternating browser comparisons,
   captures raw timings, capacity, payload, draws, selection hits and screenshots.
   Scale ~2k to ~5M triangles subject to memory. Document local hardware run.
9. [x] P2/09: native workstream owns `native`, Vulkan smoke and Native notes.
   Reuse pipeline with live models, multiple views, coordinates, input and
   idle/resize checks. Bound unavailable platform work.
10. [x] Review changes and evidence, isolated build, format, per-feature
    lint/tests, independent round trips, document compatibility and decisions.

Graph (arrows point to consumers):

```
preview (Packet, Scene, Hit, Pose) -> view-wgpu -> dioxus-viewport -> lab
                                  -> model -> cad-cli / cad-worker
model + view-wgpu + preview -> native
cad-runtime (state machine + web adapter) -> lab <-> engine-worker.js -> cad-worker
```

Contract: immutable `Arc<Packet>` shared by translated scene instances,
revision-local typed hits, shared camera math. No kernel in UI WASM.
Per-canvas device first; evaluate sharing after measurement. Keep OCCT and
protocol bootstrapping independently testable. Use separate commits and
evidence filenames for each workstream. No global renderer entry points in
the new host. Acceptance is based on executed tests; mark inspection,
software-only results, failed runs and untested platforms separately.

## Integration checkpoint

The lab and viewport type-checked on wasm32 with both backend features.
The host uses mounted elements, scoped effects, gloo callbacks and signal
props. The four demo routes, browser regression harness and cold/warm runner
are in place. First release build raced a renderer manifest update; repeat
against the integrated lock. M0 probes show ANGLE/NVIDIA and Dawn/SwiftShader
can occur together, so label each measurement individually. WebKit WPE and
Firefox are locally available in addition to Chromium.

## Integrated results

* P0: all three lab builds ran. [Web viewport](dioxus-integration.md),
  [scheduler](cad-runtime.md), [pipeline and readback](rendering.md).
  Fixed cancellation starvation during continuous drag and distinguished
  recoverable model errors from worker-wide traps. Verified real GL loss,
  deliberate WebGPU destruction and remounts.
* P1: [geometry](geometry.md) through 5.09M triangles, [ten CAD workload
  families](workloads.md) including the supplemental bracket and shell,
  [33 browser trials](benchmarks.md) and [distribution investigation](distribution.md).
  Real hardware results cover Vulkan, GL and flagged WebGPU. Static redistribution, full
  source correspondence and relinking remain unresolved.
* P2: [Dioxus Native](native.md) passed Xvfb interaction and idle checks
  with two views; OS-specific event workarounds and synchronous modeling
  remain. No macOS host available.
* Integration: [compatibility and reproduction](compatibility.md),
  [architecture](architecture.md), [bounded recommendation](decision.md).
  Completion here records the experiment and limitations. No release
  clearance, performance guarantee or M1 implementation.
