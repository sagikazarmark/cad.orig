# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Part Studio is for makers and hobbyists. Someone fitting an enclosure to
their hardware should be able to finish without learning CAD. Someone
designing a new part needs precise control over how it is constructed and
how later edits depend on earlier ones. The same person can do both jobs.

## Product Purpose

Help people turn measurements into mechanical designs they can inspect,
revise and export locally. Two browser applications share the CAD engine:

- **Customizer** prioritizes fitting a known design. Choose a component,
  adjust exposed dimensions or a layout, check the result, save a reusable
  configuration and prepare copies for printing. For example, change the
  bore of a washer and check the remaining wall thickness.
- **CAD Studio** prioritizes authoring a part. With editing enabled, start
  with a primitive or open an editable solid, link dimensions, add operations
  and inspect how a change propagates through the history.

Both support inspection, assembly editing, mixed projects and print
preparation. Either can open Prepare from an accepted design, including
a read-only preview. Customizer can fork a supported layout into an
independent assembly while keeping the original configuration.

Success means the maker can explain what changed, recover the editable
design and identify what still needs checking in the slicer or in a fit test.

## Positioning

Use `/customizer/` to edit generator settings and `/cad-studio/` to
inspect a solid or opt into editing it. Each runs with the other app
absent. Both share design and project formats with the `cad` CLI.
For a standalone design import, each browser app checks that the original
file and the formatted JSON it would save both fit within 1 MiB. A compact
design can pass CLI validation and exceed that limit when formatted.
A saved configuration needs a build containing its generator. Opening one
in CAD Studio shows a read-only preview of the generated design.

## Operating Context

Each app runs in the browser with a local CAD worker. Users move between
numeric inputs, operation history and a 3D viewport. The native CLI is a
companion tool. The current build is for private evaluation; public release
and redistribution remain on hold.

Work in a standalone session stays in the tab unless the user downloads a
copy or creates a local project. Browser storage depends on the origin and
profile and can be cleared. Distinguish session changes, confirmed local
saves and downloaded backups.

## Capabilities and Constraints

- Solid editing requires `/cad-studio/?parts`; `/cad-studio/?parts&new`
  starts a blank part. In Customizer and in CAD Studio without the flag,
  solid designs are read-only.
- Keep draft previews separate from applied edits. Distinguish a shared
  definition from an independent copy and an assembly snapshot from its
  source document. Preserve undo, cancellation and conflict recovery.
- View changes such as clipping and isolation leave exported geometry
  unchanged. STEP retains assembly poses; print meshes use bed placement.
  Recheck arrangements after edits and verify placement after slicer import.
- Back up the entire project before replacing work. Editable JSON,
  manifests, bundles and backups can contain
  original STEP data and headers even when references are hidden.
- A valid model or successful export does not establish fit, strength or
  printability. Encourage fit tests before a full print.

## Product Principles

1. **Keep the maker in control.** Core modeling and project storage must
   work locally without an account or cloud service.
2. **Make edits predictable.** Show which dimensions, copies and downstream
   operations a change affects before the user commits it.
3. **Support a first successful part.** Explain required inputs and give a
   concrete way to correct invalid geometry where the user is working.
4. **Keep repeat work fast.** Preserve direct numeric entry, keyboard
   shortcuts and efficient ways to find and revise earlier operations.

## Accessibility & Inclusion

Preserve visible keyboard focus, numeric alternatives to dragging and
field-level undo while typing. Check accessible names and announcements,
contrast, reduced motion and narrow touch interactions. Physical device and
assistive technology checks remain open in the acceptance checklist.

## Evidence on Hand

- [Local quickstart](README.md#local-quickstart), [app capabilities](docs/roadmap/separation.md) and [solid examples](examples/solid/)
- [Rack project](examples/rack.cadproject.json) and [Gridfinity project](examples/gridfinity.cadproject.json)
- [Attached assembly](examples/attached.json) and [two-plate project](examples/prepare-small.cadproject.json)
- [Project recovery](docs/m4.5/recovery.md) and [slicer import limits](docs/m5-followups/compatibility.md)
- [Evaluation decision](docs/m6.45/decision.md), [viewport checks](docs/viewport.md) and [manual acceptance checklist](docs/m6.46/acceptance.md)
