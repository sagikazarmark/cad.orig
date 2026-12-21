# Decision before implementation · compiled adapters

`rg 'modular-subrack|subrack::|prototype_parts|bom_text|\\.model' crates`
found product coupling in catalog generation, assembly reference validation,
project parse/derive, CLI materialize and BOM export, cad-kit ZIP and Studio
main, projects, assembly, views and the rack editor. Keep the existing
`Parameters → Spec → Design` boundary and extend Entry. A hierarchy of
generator, reporter, materializer, exporter and UI traits would duplicate
the feature-gated Build/Anchored registration and complicate simple solids.
Choose optional function pointers and fixed names instead.

* Headless family metadata and optional layout callback live with each
  compiled entry. Presence answers historical fork eligibility; only invoking
  the callback on a validated design establishes current availability.
  Return an ordinary v2 document and report/text. Adapter owns historical
  manifest key and optional coupon declaration. Never read operations from
  project data. Preserve assembly v1 lookup, gauge benchmark fields and
  the explicit four-ID prototype guard. Use fixed `bom.json`, `bom.txt`.
* Studio chooses a Rust editor by registration, falling back to Schemaform.
  Keep assembly/STEP interaction and rack selection/isolation local. A move
  previews locally, then uses existing history and engine tickets. Only active
  Design crosses cad-runtime to cad-worker → generators → cad-kit. CLI
  calls the same registry. No geometry dependency in layout or project.
* Example: layout snapshots `[plate 3×2, a:2×1, b:1×2, c:d:1×1]`
  → plate root and four children at centres (42,21), (105,42), (21,63),
  (63,63) z=2. Group equal component designs, excluding occurrence ID,
  position and rotation from geometry. A fork embeds all recipes. Project
  v1 keeps the historical source ID/revision; edited or trashed sources
  remain valid ancestors. No live references.
* Third family budget: one generator module and registration in generators
  lib.rs, optional new component registration in assembly.rs if new local
  shapes are required, optional Studio editor. Zero persistence, worker,
   CLI logic or generic export edits. Exercise an assembly family reusing
   existing components and the default editor. Rebuild all clients together.

## Implementation and extension exercise

`generators/src/lib.rs` holds the single compiled catalog. Build without
`kernel` for the Studio shell and CLI-independent validation. Kernel builds
add a typed job factory. `families()` feeds Create, `family` and
`supports_materialize` feed CLI discovery. Two optional capabilities remain
coupled: all current layout adapters supply both a materialized document
and quantities. An invalid design has neither. Original top-level IDs and
versioned lookup still work. `Entry` is private, with no plugin ABI.

`just m5-third` takes a tracked archive, adds [one module](../../examples/third.rs)
and one registration, then exercises the new `Lab` family. The Rust test
derives a fork and parses the project. The CLI lists the model, rejects an
out-of-range lift and makes a STEP and ZIP with counts. The JSON from
`quantities` matches the exported BOM. [Chromium](evidence/grid-third.json)
chooses Create → Lab, uses the default Schemaform editor, rejects 21 mm,
accepts 6 mm and opens a v2 fork. Both kernel and headless fork tests
passed. The script contains the only registration edits; the installed
catalog never includes Test stand.
Custom grid and rack controls are opt-in Rust adapters under Studio
`assembly`; the generic placement form remains Dioform. The Create menu,
project and engine do not interpret a schema as executable code.

For another family, implement `Parameters` (strict serde, schema, version,
validated default and presets), then `Build` under `kernel`. For a layout,
return `Expansion` with a resolvable document and a distinct report key;
call the same expansion from `build_cached`. Use the compiled component
list for new local shapes. `Anchored` supplies coordinate frames and the
reference-only rule for rack envelopes. STEP size, source and v2 checks
stay at the import boundary. Keep product layers out of the viewport.
Registry tests exercise defaults, presets, ID uniqueness and future versions.
The compiler cannot guarantee that a custom Build matches its report;
the export reader tests this for each real family.

The grid stores a plate plus bounded, self-contained placement snapshots.
IDs are unique lowercase alphanumerics (1–32 bytes, `plate` reserved).
Coordinates are zero-based integer southwest corners. A counterclockwise
quarter turn exchanges footprint axes before adding the half-span to get
the centre. Test coordinates against the remaining extent before addition
to avoid overflow. Occupancy uses at most 36 cells. A bin covers ≤9 cells;
there are ≤31 bins, ≤15 distinct recipes. A 6-cell side triggers a clearance
warning. Equal full recipes share a definition; `bin-N` is a local BOM
key in first-use order. Stable placement and document IDs carry identity
across reordering. No live links, quantities inferred from bounding boxes,
or automatic repacking. Invalid attempts leave the prior design and history
intact. Hover/focus annotate cells; valid drag poses reuse scene meshes.
Drop enters one history snapshot, generation and project commit. The
existing revision/epoch checks gate acceptance and export.

An ordered list may declare the names of its input field and order field
in the registry. Comparison then reports `/bins/c/bin/height` in U even
after removal of a preceding sibling. Reordering generates separate order
differences. The rack retains its existing `/bays` and `/bay_order`
paths. This normalization only runs for comparison. Project bytes, conflict
tokens and part cache keys keep the original ordered data.

## What stays product-specific

The compiled catalog and the Studio editor map are separate so a generator
can build headlessly. `assembly::custom` in Studio chooses Grid or Rack;
the default branch renders `ParameterForm`. The special editors own their
placement logic and colors. An ordinary registered family gets no
interactive grid or custom icons. Studio still chooses the initially
expanded family, Gridfinity's short dimension labels, the rack return
button text and the rack coupon help. The component inspector asks the
same reference-only predicate as the assembly validator. It offers basic
primitives for addition, plus STEP import. A fork exposes product parts
for placement and attachment; edit bin dimensions in the source layout
and fork again to obtain a different part. The assembly never follows
a later change to that source.

The stand used the default `Build` path, which reconstructed its parts
on the fork. This exercise proves dispatch and persistence only. Authors
who need reuse across the layout and its fork should also implement
`build_cached` by delegating to the expanded assembly with the supplied
cache, as PS1 does. Restore the normal binary pair and CLI after any
experiment using shared compiler outputs.
