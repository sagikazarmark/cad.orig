# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Part Studio is for makers and hobbyists with varying CAD experience. They
design parts for real projects, adjust dimensions to suit their hardware,
and prepare models for 3D printing. A first-time user should be able to
finish a part without a walkthrough. A returning user should be able to
change a dimension and check its consequences quickly.

## Product Purpose

Help people turn measurements into editable mechanical designs they can
inspect, revise and export locally. Three workflows have equal priority:

- **Model a part.** Start from blank stock, link dimensions with expressions,
  add operations and inspect how a change propagates through the history.
- **Customize a design.** Start with a generator such as an enclosure, rack
  or Gridfinity bin, adjust the fit and inspect the resulting parts.
- **Assemble and prepare.** Position components, check relationships and
  clearances, then arrange copies on print beds and review the export.

Success means the maker can explain what changed, recover the editable
design and identify what still needs checking in the slicer or in a fit test.

## Positioning

Part Studio combines parametric generators, editable solid models and
assembly snapshots with local print preparation. Studio and the `cad` CLI
share design formats, so makers can inspect geometry in the browser and
validate or regenerate designs from files.

## Operating Context

Studio runs in the browser with a local CAD worker. Users move between
numeric inputs, operation history and a 3D viewport. The native CLI is a
companion tool. The current build is for private evaluation; public release
and redistribution remain on hold.

Work in a standalone session stays in the tab unless the user downloads a
copy or creates a local project. Browser storage depends on the origin and
profile and can be cleared. Distinguish session changes, confirmed local
saves and downloaded backups.

## Capabilities and Constraints

- Solid editing currently requires `?parts`; `/studio/?parts&new` starts a
  blank part. Preserve read-only access without the flag.
- Keep draft previews separate from applied edits. Distinguish a shared
  definition from an independent copy and an assembly snapshot from its
  source document. Preserve undo, cancellation and conflict recovery.
- View changes such as clipping and isolation leave exported geometry
  unchanged. STEP retains assembly poses; print meshes use bed placement.
  Recheck arrangements after edits and verify placement after slicer import.
- Preserve compatible copies before file upgrades or operations that older
  readers reject. Editable JSON, manifests, bundles and backups can contain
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

- [Plate walkthrough](docs/m6.45/guide.md) and [solid examples](examples/solid/)
- [Rack project](examples/rack.cadproject.json) and [Gridfinity project](examples/gridfinity.cadproject.json)
- [Attached assembly](examples/attached.json) and [two-plate project](examples/prepare-small.cadproject.json)
- [Project recovery](docs/m4.5/recovery.md) and [slicer import limits](docs/m5-followups/compatibility.md)
- [Evaluation decision](docs/m6.45/decision.md), [viewport checks](docs/viewport.md) and [manual acceptance checklist](docs/m6.46/acceptance.md)
