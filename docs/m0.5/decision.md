# M0.5 decision · private rack configurator

**Conditional go for a small, private M1 configurator after review. Hold
distribution and a general editor.** The working path is Dioxus Web, one
wgpu pipeline with WebGPU preference and WebGL2 fallback, and a dedicated
Rust/OCCT worker. Retain the native CLI. The full rack still needs a
rights-cleared specification, dimensions and physical verification. M1 has
not started.

## Eleven decisions

1. **Can wgpu replace the M0 three-d choice?** Yes for the shared path.
   The same WGSL, depth pass, mesh cache and face/part highlight ran on
   both browser backends and Native Vulkan. On RTX WebGL2, selecting a
   face on the same 111,616-triangle array reached submission in 17.1 ms
   median with automatic wgpu versus 66.5 ms with A. A has a smaller viewer
   payload and faster small-scene synthetic orbit. Keep A as a reference;
   avoid maintaining a second production renderer. [Performance](benchmarks.md).
2. **How should browsers choose a renderer?** Build a single dual bundle
   for general use. Ask for the actual WebGPU adapter and device before
   claiming the canvas. Fall back to wgpu GL on early failure. Forced
   variants are useful for diagnosis or a controlled fleet. `navigator.gpu`
   was present with no usable adapter in default headless Chromium. The
   headed Xvfb run with explicit Vulkan flags selected NVIDIA Ampere WebGPU
   and exercised both GPU APIs through 5M triangles. A failed configured
   canvas requires a new mount. Keep export working without a GPU.
   [Compatibility](compatibility.md) · [surface rules](rendering.md).
3. **Is Dioxus suitable for a reusable, multi-view UI?** Yes on Web.
   `Viewport` accepts a shared scene, local or controlled pose and selection,
   visual settings and typed events. Three canvases shared hits, retained
   independent cameras and survived 20 remounts. The main thread needs
   Dioxus and web-sys; application JavaScript is limited to module startup
   and worker interop. Share CPU scene data now, one GPU device per canvas.
   Revisit GPU sharing before scaling the number of large views.
   [Component contract](dioxus-integration.md).
4. **Where does CAD execution belong?** Keep the UI-independent `model`
   crate, `cad-runtime` scheduler and one dedicated worker per web session.
   Rust handles validation, coalescing, sequencing, stale responses, retry,
   timeout, preview retention and export authorization. Keep model rejection
   recoverable on edit; replace a poisoned worker explicitly. The mock and
   native channel exercise the same scheduling boundary. The current command
   input is gauge-specific; introduce another typed recipe when its contract
   is known. [Runtime](cad-runtime.md).
5. **How should geometry and selection be updated?** Retain indexed device
   buffers, instance records, depth and pipelines. Use uniforms for camera,
   edges and selected identity. The RTX Vulkan 101,568-triangle CPU update
   test fell from 2.075 ms and 7,312,896 bytes to 0.0086 ms and 96 bytes.
   The initial indexed upload can be larger when seams split vertices or
   lines dominate. Keep the CPU packet for queries and recovery.
   [Readback and upload tests](rendering.md).
6. **What CAD visualization is sufficient?** Use shaded solids with
   depth-tested tessellated B-rep edges, optional shaded-only mode, axis cue,
   orthographic presets, perspective and a contrasting highlight. Estimate
   boundaries/creases on STL. Thin lines can alias or show seams. This is
   sufficient for inspecting features and picking; do not infer precise
   dimensions, hidden-line drawings or manufacturing fit from these pixels.
   [Images](evidence/live-selected.png) · [alternatives](rendering.md).
7. **Which geometry and picking strategy scales?** Use validated versioned
   packets, shared translated occurrences and a two-level CPU BVH. All 700
   measured queries per target agreed with the exhaustive oracle. At 5.09M
   triangles on Node WASM the shared index took 9.1 ms to prepare versus
   855 ms merged. Offload large unique rebuilds before editor work.
   IDs are revision-local; no stable topology, nested assembly, general
   transform or feature history guarantee. [Geometry](geometry.md).
8. **Does cadrum/OCCT support plausible M1 work?** Yes for the measured
   recipes. Keep batched cuts and separate preview quality from exports.
   Native and worker runs passed 128 original plus 74 supplemental export
   checks including fillets, shelling, brackets, patterns, grids, repeated
   solids and a STEP edit. A 100-hole pattern still spent 2.26 s meshing
   in WASM; draft can exceed the normal STL error target. The rack section
   was synthetic. None of these checks certifies a complete rack, grid
   standard, load capacity or fit. [Cases and verification](workloads.md).
9. **Is the performance envelope adequate?** Yes for the measured generator.
   RTX auto GL cold submission p95 721 ms; 100 model switches p95 61.7 ms
   from dispatch. Browser-driven gauge orbit p95 16.8 ms with no >50 ms
   stalls, while the short synthetic loop missed the 33 ms goal at 33.5 ms.
   Headed WebGPU under Xvfb missed the target too, up to 42.6 ms p95
   during the long drag. Input delivery was slower in that environment;
   qualify on physical displays before promising a frame rate. Dual plus
   CAD is 7.79 MiB gzip. A ~5M unique mesh replacement approached
   one second and 1 GB of UI linear memory; shared occurrences are much
   cheaper. Set explicit size limits and test representative low-end devices
   before promising interactive assembly editing. [Methods](benchmarks.md).
10. **Which desktop path?** Prefer the CLI plus locally served web client.
    Dioxus Native is feasible for targeted Vulkan work and preferable to a
    WebView if direct GPU sharing becomes necessary. It needs a custom
    Blitz/winit adapter for input and redraw, uses synchronous model calls,
    and lacks cross-platform lifecycle evidence. Keep it experimental.
    [Native test](native.md).
11. **Can we build and distribute this, and what is the M1 gate?** Verified
    Linux builds are reproducible from source with the pinned worker image.
    Keep that image until a matching exception-enabled Nix sysroot passes
    the same tests. Archive hashes are integrity checks only. Static linking,
    restricted TKGeomBase files, complete corresponding source, runtime
    notices and an actual modified-library relink need resolution and qualified
    review. Keep fixture rights separate. No publishing or deployment.
    [Distribution review](distribution.md).

## Review gate

Before M1, agree on one authorized rack section with parameter limits,
dimensional acceptance probes, and print/fit criteria. The smallest proposed
task is a native regression for that section and its independently reimported
STEP, followed by worker parity before controls. Reuse the [crate boundaries](architecture.md).
Keep general editing, stable topology, scripting, constraints and desktop
packaging out of that step. Before external delivery resolve all release
blockers above and qualify real target browsers including Safari/Metal.
