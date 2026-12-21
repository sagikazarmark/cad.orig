# M2 — Part Studio UI migration and composable parametric assemblies

You are implementing M2 in the existing Part Studio Rust workspace. Execute the work, run verification, and leave working applications and evidence. Begin with the UI migration. The milestone ends when a user can build a small assembly from editable components, save it, reopen it, and reproduce it through the CLI.

Read repository instructions, README, Cargo manifests and lockfiles, devenv configuration, scripts/ui.sh, scripts/worker.sh, and docs/m1/{decision,architecture,forms,parameters,model-api,configuration,runtime,assemblies,exports,benchmarks,testing,distribution}.md. Inspect the implementation. Reference M1 commit bc13a415 if available. Preserve newer work. Record the actual starting commit, tool versions and existing failures. Write docs/m2/plan.md, then proceed without waiting for approval of the plan.

## 1. Owner decisions

Use these existing projects. This is a migration, not an open-ended survey of alternatives.

- [Dioform](https://github.com/sagikazarmark/dioform) for fixed, compile-time typed forms with handwritten controls.
- [Schemaform](https://github.com/sagikazarmark/schemaform), including [schemaform-dioxus](https://docs.rs/schemaform-dioxus/latest/schemaform_dioxus/), for runtime JSON Schema forms. This includes the existing generated generator panels even though Rust types produce their schemas.
- [Dioxus DaisyUI Components](https://github.com/sagikazarmark/dioxus-daisyui-components) for the UI, with [Tailwind CSS](https://tailwindcss.com/) and [daisyUI](https://daisyui.com/).
- Retain Rust, Dioxus Web, wgpu dual WebGPU/WebGL2, cadrum/OCCT, the dedicated browser worker, native CLI, static hosting, and the existing Nix/devenv workflow.

Use each form library where its model fits. Do not have both libraries own the same field or mirror each other's complete state. Keep presentation dependencies out of the model, native CLI and CAD worker. Preserve typed parameters, domain validation, versioned designs and machine-readable diagnostics.

Do not publish, deploy, push, or modify upstream projects. Keep reference models and derivatives private. Work in focused checkpoints, with independent tests and concise progress notes. Use commits if the checkout supports them.

## 2. First checkpoint — verify compatibility and prove the migration

Inspect upstream manifests, current releases, examples, guides, tests and relevant source. Check whether sibling checkouts are available. Record exact compatible versions or pinned revisions, features, MSRV, Dioxus version, wasm-bindgen, dioxus-field conventions, Tailwind and daisyUI requirements. Check for duplicate incompatible Dioxus types. Inspect any existing Schemaform renderer or Dioform binding for the chosen component kit before writing glue. Verify the selected APIs in compiling code. Avoid absolute development paths in committed configuration.

M1 uses Dioxus 0.7.10 and a custom Cargo/wasm-bindgen static build. Keep that working. If an upgrade is necessary, isolate it and rerun the existing mounted-canvas, recovery and browser tests. Do not rewrite the CAD build just to adopt the styling pipeline.

Prove three small vertical slices before converting the rest of the UI.

1. Render the actual M1 washer schema through Schemaform with DaisyUI widgets, live edits, numeric validation, reset, and the same Design JSON the CLI consumes.
2. Implement a typed Dioform component placement form with a name, XYZ position in mm and a rotation. Demonstrate incomplete numeric drafts, invalid values, cancel and apply. Reuse this actual form in the assembly UI.
3. Produce a clean release build showing both examples styled in light and dark themes. Verify computed styles and keyboard interaction, not just class names. Keep the forms-only example runnable without OCCT, renderer, GPU or worker.

Record compatibility findings, exact commands and screenshots in docs/m2/migration.md. If an integration is blocked, isolate a minimal reproducer, try a compatible pinned release or supported extension API, and continue independent work. Clearly report any remaining legacy path. Do not declare the migration complete based on a standalone demo.

## 3. Replace M1's custom form and styling infrastructure

### Generated forms

Audit crates/parameters, crates/dioxus-parameters, crates/generators and crates/studio. Inventory M1 behavior before deleting anything. Use Schemaform's public definition, reactive form state, rendering and extension APIs. Prefer upstream-provided behavior for schema interpretation, arrays, draft state, findings, focus and reset. Keep a small CAD-specific adapter for units, presets, annotations and diagnostics. Do not maintain a second generic JSON Schema interpreter in the UI.

- Exercise every actual generator schema and the nested practice-planner example, including references, enums, optional members, objects, repeated entries and reorder operations. Document any translation needed between schemars output and the pinned Schemaform version. Keep M1 schema consumers compatible.
- Preserve x-unit, x-step, x-slider, x-advanced, x-visible-if and x-disabled-if. Define what happens to hidden values. Never silently change saved geometry on hide/show. Keep a route to correct invalid hidden inputs.
- Keep labels, help text, units, field paths, stable error codes, cross-field errors and warnings. Map external CAD findings to the current revision. Ensure warning-only designs can build.
- Seed forms from explicit model defaults or the loaded document. Presets, external JSON loads, model switches and reset must update the visible draft and validation together. Failed imports retain the previous design.
- Keep live generation. Use reactive draft/valid-value access rather than requiring submit for every edit. Preserve incomplete input such as a minus sign or trailing decimal. Immediately invalidate stale export eligibility, keep the last valid preview and send only valid, current requests. Avoid stacked debounce timers, feedback loops and resets after every worker reply.
- Keep authoritative domain validation in the headless path for CLI and worker. If replacing shared structural validation with Schemaform core, first prove parity on accepted and rejected documents. UI state and schema annotations must never be the sole execution safeguard.

### Fixed forms

Use Dioform for the placement editor and other genuinely fixed multi-field forms. Prefer typed paths, supported bindings and parse blockers. Use dioxus-field where compatible. A toolbar toggle or camera button need not become a form. Reinitialize on instance change and prevent stale edits from updating a newly selected instance.

### Presentation and build

Use the owner's DaisyUI components for supported buttons, fields, selectors, toggles, ranges, alerts, dialogs and other controls. Verify which components actually exist. Use accessible native controls with DaisyUI classes for documented gaps. Avoid inventing another UI kit.

Choose a reproducible documented consumption path, such as pinned registry sources installed into the project or a pinned Cargo dependency with stable Tailwind source discovery. Document how to update it. Ensure Tailwind scans all Rust/RSX widget sources, including shared crates and installed components. Use explicit @source paths where necessary. Avoid Cargo cache hash paths, runtime CDN dependencies and dynamic class concatenation that production scanning misses.

Integrate pinned CSS compilation with scripts/ui.sh, package lockfiles and devenv. Keep direct URLs, subpath hosting, worker asset paths and the forms-only route working. Replace redundant handcrafted widget CSS. Retain focused styles for viewport sizing, canvas interactions and specialized layout. Use theme tokens and data-theme consistently.

Preserve the desktop editor layout, responsive panels, light/dark mode, accessible labels, focus, errors, keyboard operation and model visibility. Test narrow widths and three-view resizing. Retire the obsolete M1 form renderer after parity, reducing dioxus-parameters to a thin adapter or removing it. Existing benchmark labs may retain legacy styling if isolated.

**Checkpoint exit:** migrate all four existing catalog entries and the standalone forms demo. Run real browser flow tests and show before/after screenshots. Report what code was removed, what remains custom and why. Preserve an independently runnable migration checkpoint before substantial new CAD features.

## 4. Composable modeling and incremental execution

M1 has a compiled catalog, cad-kit::Build returning Assembly, one solid per Part, placements and print poses, and a single-flight scheduler. Extend those working boundaries incrementally.

### A. Reusable components

Extract the existing rack holder, optional spacers and reference envelopes into small, typed builders. Keep left/right-specific flange and ear geometry distinct. Reuse existing enclosure or washer geometry in a second composition. Use ordinary Rust functions and types first. Add placement, alignment, batched cutting and hole-pattern helpers where repeated real code benefits. Keep direct cadrum access available. Include a short before/after modeling example.

Distinguish a reusable definition and its validated inputs from a placed occurrence. Support stable document instance IDs, names, translation, rotation, visibility and reference-only items. Keep semantic IDs distinct from revision-local face keys. Preserve assembly, part-local and print coordinates through picking, preview and export. Avoid a general modeling DSL, constraint solver, persistent topology or arbitrary scripts.

### B. Bounded document editor

Add an experimental assembly route with a versioned serializable document. Preserve all M1 Design v1 files, CLI behavior and presets without changing their meaning. Define and document the new format, units, transform order, defaults, supported component types and unsupported version errors. Use a flat list of approved component types with explicit references. Avoid arbitrary executable inputs and recursive assemblies.

Required flow:

1. Open a sample with two different component types and at least one repeated definition.
2. Add, duplicate, rename, select, hide, move, rotate and remove occurrences. Define when editing a shared definition affects all copies and provide an explicit way to make one independent.
3. Edit component parameters through Schemaform. Edit occurrence properties through Dioform. Keep invalid drafts separate from accepted document state.
4. Synchronize selection between parts list and three live viewports. Preserve independent cameras and clear invalid selections on rebuild. Keep view-only state out of manufacturing decisions.
5. Support undo/redo for committed edits, coalescing a continuous gesture. Save, reopen and validate the document. Reproduce geometry and part identities through the native CLI.
6. Export individual parts and assembled STEP/GLB plus manufacturing STL/3MF through the existing pipeline. Verify repeated quantities, transformations and exclusion of reference-only items. Do not imply arbitrary placements are mechanically compatible.

Use a concrete, original example such as a mounting plate and repeated spacers with editable spacing. A small coherent assembly is sufficient. Keep the existing functional rack and enclosure configurators accessible.

### C. Measured incremental rebuilding

M1 repeated dual-NUC8 edits took about 1.58 s median on the reference machine, including about 1.17 s for solid construction. Profile real inputs first.

- Reuse an unchanged definition when only its occurrence moves. Camera, selection and visibility changes must not invoke OCCT. A placement-only edit must not rebuild unchanged solids.
- Test an asymmetric edit such as changing the left device while keeping the right bay fixed. Shared side clearance currently affects both halves. Do not claim a cache hit on a part whose actual inputs changed.
- Key reusable solids by all geometry-affecting inputs, recipe/version, handedness and relevant context. Separate solid, tessellation-quality and occurrence identities. Preserve exact manufacturing geometry even after draft previews. Investigate OCCT mutation and triangulation sharing before caching native handles.
- Keep caches bounded, local to the execution context and disposable on worker restart. Instrument hits, misses, evictions, retained memory, solid builds, tessellation and GPU uploads. Test A→B→A, stale replies, undo/redo, failed generation and export after preview.
- Compare cached results to forced clean builds with independent geometry probes. Never trade correctness for speed. If solid caching is unsound, retain safe reuse and document the blocker.

## 5. Correctness and regressions

Fix the M1 washer boundary case. Outside diameter 4.1 mm and bore 2.1 mm should satisfy an inclusive 1 mm radial-wall minimum. Add tests just below, exactly on and just above the limit, including genuinely insufficient material. Define a consistent numeric comparison policy without weakening manufacturing constraints.

Preserve validation, past designs, worker fault isolation, native/browser parity and independent export checks. Test hard cases including switching presets while editing, bad imports, invalid hidden fields, interrupted builds, late worker failures, stale downloads, GPU loss and failed placement commits. Reproduce the M1 WebKit selection discrepancy and fix it if possible. Label Linux WebKit separately from Safari.

Keep standard 3MF and slicer-specific project files distinct. Check a representative assembly in an available slicer if practical. Print packing, physical tests and release permissions remain separate concerns. Avoid claiming load, fit, thermal or distribution clearance.

## 6. Measurement and acceptance

Run formatting, feature-specific Clippy and tests, native and WASM release builds, browser automation, screenshot checks, geometry verification and a clean-checkout reproduction. Update selectors for accessible behavior instead of weakening assertions. Preserve earlier evidence. Verify:

- No Dioxus form bindings, widget components or styling framework in native generation or CAD worker dependency graphs. The standalone forms example remains independent of the kernel and GPU.
- A newly registered test recipe gains a styled generated form without changes to Studio, scheduler or worker. No generator-specific switch in the shared renderer.
- M1 saved configurations still load, validate and produce equivalent geometry. Record any diagnostic or schema differences.
- Both browser rendering backends retain selection and resize behavior. Report actual adapters, skipped targets and unavailable hardware.
- Compare M1 and M2 release gzip sizes for CSS, UI WASM, glue and worker independently. Compare cold startup, edit-to-preview including debounce, solid construction, selection and export. Report same-run phases, sample counts, median and p95. Measure at least 20 warm samples per key path where feasible.
- Target under 1 s p95 for a one-bay change that can reuse the other half on comparable hardware. Report shared-input edits separately. Use zero unnecessary solid rebuilds as the placement-only correctness criterion. Check memory over 100 mixed edits and model switches.

## 7. Handoff

Update README and docs/m2 with migration decisions, dependency pins, form integration examples, the assembly document specification, component authoring tutorial, performance results, compatibility matrix, known issues and raw evidence. Include runnable sample documents, before/after screenshots and a short local tour with exact URLs and commands.

End with a concise decision report answering:

- Did Studio actually switch to Schemaform, Dioform and the owner's DaisyUI components? Which custom code remains?
- What, if anything, should be improved upstream in those libraries? Provide minimal reproducers and proposed API changes without editing upstream.
- Can a new component be added without modifying the editor or runtime? Can a CLI user reproduce the saved assembly?
- Which rebuilds were eliminated, how much time and memory did that save, and did exports stay equivalent?
- Which M1 limitations remain and what should the next milestone prioritize?

Prioritize the complete UI migration and regression coverage, followed by the working assembly workflow and measured incremental execution. Keep unrelated work moving when one target is unavailable. Report partial or blocked outcomes honestly. Do not start M3.
