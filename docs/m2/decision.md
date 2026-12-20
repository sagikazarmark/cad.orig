# M2 decision: keep the migration and bounded assembly editor

Studio uses the three owner-selected libraries in the working editor.
Keep the experimental [assembly route](http://127.0.0.1:8785/studio/?model=assembly&multi)
for local use. [Run the tour](../../README.md#two-minute-assembly-tour)
or [open the sample](../../examples/mount.json). The independent migration
checkpoint is `9374003`; it predates the new modeling work.

## What changed for developers?

**Schemaform and schemaform-dioxus** own generated controls, canonical
values, incomplete edits, list identity and findings. **Dioform** owns
the fixed placement draft. The **DaisyUI component kit** supplies both
sets of bindings and Studio controls. Tailwind scans the locked sources.
The [remaining adapter](migration.md) handles CAD hints, presets, numeric
projection, optional-object translation and revision-scoped diagnostics.
Custom CSS covers layout, canvas sizing and a few unsupported control
slots. The model still owns manufacturing validation. Earlier benchmark
labs retain their isolated presentation.

The most useful upstream changes, with reproductions:

1. [Dioform](dioform.md): retain successful numeric spelling while focused.
   A pending-edit indicator that includes parse errors would also make
   external command gating simpler.
2. [Schemaform](migration.md#upstream-opportunities): expose canonical
   data, invalid input text and paths together for live editors. Offer
   a null/absence policy and a renderer slot for optional fixed objects.
3. [DaisyUI components](presentation.md#upstream-feedback-repeatable-commands-in-nativeselect):
   document a repeatable command picker that clears its value while
   preserving focus. The existing Schemaform renderers and `dioxus-field`
   integration avoided another set of widget adapters.

## Does a saved assembly travel?

Yes, with the same compiled recipes. The [format](document.md) allows
16 definitions and 32 named occurrences. The browser's [saved edit](evidence/assembly/edited.json)
reproduced the stable IDs, +17° plate rotation, 2 mm translation and both
spacers in a fresh CLI process. The hidden copy remained printable.
The reference ring stayed out of STEP, GLB, STL and 3MF. [Independent
readers](geometry.md) also matched the five archived M1 configurations.
PrusaSlicer processed the standard mount and enclosure 3MF files.

The [square-foot trial](authoring.md) added a recipe and registered it
in a disposable source copy. A styled generated form, worker build and
CLI reproduction followed without editing Studio, the scheduler or worker.
Adding a recipe requires rebuilding those consumers. Files carry values
and versions; they cannot load executable extensions.

## Trade-offs and limits

The [cache](cache.md) retains immutable exact definitions and local
tessellations. A one-bay change builds just the changed holder; changing
shared clearance builds both. Going back to a warm pair or moving the
plate needs no new solids. Selection, camera and visibility changes submit
no worker builds. Every accepted placement still creates a revision,
copies exact shapes and regenerates scene packets. Reuse costs memory.

On the [final matched run](benchmarks.md), **one-bay p95 fell from
2,110 to 848 ms** (40 changes). The earlier M2 run reached 1,294 ms.
Immediate dispatch removed about 150 ms for committed choices; host load
also fell. Returning to A took 135 ms p95. Shared-clearance edits took
1,709 ms p95 and their median increased by 68 ms. Across 100 mixed edits
and 60 switches, combined WASM capacity held at 100.31 MiB, up 25.13 MiB
from M1. The release grew 35.4% gzipped, mostly in UI WASM, and cold
startup p95 rose from 1,052 to 1,431 ms. Timing ends at CPU submission.

The editor has no mating constraints. The rotated test intentionally moves
the plate holes off the spacer axes. The simple print layout checks neither
printer capacity nor physical suitability. Fit, strength, thermal behavior,
printer settings, redistribution permissions and hardware presentation
remain open. Keep the [M1 distribution restrictions](../m1/distribution.md)
in force.

For the next milestone, profile changed-holder Booleans and exact-copy
cost, then reduce UI startup cost and investigate retaining unchanged GPU
buffers. Confirm actual display pacing and Safari behavior on target
devices before broadening compatibility claims. No M3 work is included.
