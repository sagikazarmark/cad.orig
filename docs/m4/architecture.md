# Generating a reusable assembly

The [source](../../examples/subrack.json) is a normal format-1 `Design`,
model `modular-subrack`, model version 1. Its `Parameters` schema and
defaults are available through `cad schema` and `cad defaults`. It has no
stored meshes, instances or links. [Layout](../../crates/generators/src/subrack.rs)
can run with `generators`' default features, including inside the UI.
`materialize` checks the envelope, decodes typed inputs and runs the same
layout as validation and generation. Layout returns a validated v2
`Document` and a serializable report. The CLI writes `Design::new(&document)`
on stdout. See the [complete fork](../../examples/subrack-fork.json).

## Input and derived data

- Select `Reinforced3U` or `Printed4U`. `coupon` switches the generated
  document to the mating sample while keeping all field inputs. The report
  still includes the saved field allocations and frame stack; the BOM
  describes only the generated document.
- The fit record stores exact integers in tenths of a millimetre:
  `channel_dmm`, `nut_dmm`, `bore_dmm` and a short user-entered provenance
  string. The profile code, side gap, roof gap and face ligament are derived.
  Record a later P1 selection in the three controls and enter the test ID
  under **Fit record**. A record never changes qualification status.
- Each bay has an immutable lowercase alphanumeric `id`, editable `label`,
  zero-based `slot`, width `slots`, `device` and `retention`. `S` selects
  the guided deck, `Filler` reserves empty space. `Empty` can also mean
  a bare S deck. Q and P give explicit unsupported diagnostics. The
  12/20/26 mm boxes are synthetic reference devices. The UI offers no
  arbitrary imported payload. The older NUC generator stays independent.
- The 84-position occupancy check uses whole positions and validates ranges
  before addition. `slot` and `slots` are independent of array order.
  Swap exchanges the selected entry and its successor (wrapping at the
  end), then packs the **entire** list from zero, closing gaps. A move
  touches only the selected start. Add finds the first run of five unused
  slots, without repacking. Invalid positions or oversize proposals stay in
  the draft. Remove or clear devices to fit the occurrence limit, reuse
  widths for the definition limit.

## Resolution, identity and cost

Field order: rail, bearing, upper, then guide/deck/optional device per
guided bay in source order. The rail is the only free root. Its
`first_guide` anchor is (7.5,0,0); the offset is `(5 × slot,0,0)`.
The carrier datum attaches to guide `key`, the reference datum to deck
`payload` at `(W/2 − 7.5,5,5)`. The secondary face, bearing and channel
relationships are checked in sections and interference tests. Moving the
root rotates all these offsets through [v2 resolution](../m3/relationships.md).
The coupon root is `key`; the slide uses `rib` and the abbreviated gauge
carries the head via `middle_bore`. The grid and screw hardware consume
zero occurrences.

`a-guide`, `a-deck`, `a-device` survive a rename, move or swap. Definitions
appear at first use. Within a layout, the shared fit and frame are constant,
so part role plus varying width suffices to group equal solids. The full
cache key is the existing assembly recipe version and serialized component
Design. IDs, labels, placement and test records stay out. `Shape` includes
only relevant dimensions. A channel edit rebuilds decks; a nut edit rebuilds
guides; a bore edit affects rail, guide and flange. Changing the frame
replaces the two reference bands. Mesh entries add tessellation quality.
The [bounded cache](../../crates/cad-kit/src/cache.rs) belongs to one worker.
Even on hits, copying, assembly validation, packet creation and transport
take time. Layout runs more than once for validation, generation and manifest
annotation. No persistent derived-document cache is required.

## Authoring another product

1. Implement typed `Parameters` with a valid default. Keep units explicit,
   reject unknown fields, and return JSON Pointer diagnostics before
   constructing any OCCT solids. Derive a v2 `Document` from IDs, local
   `Design`s, zero or one primary attachment and offsets. Call `resolve()`;
   never silently drop excess copies.
2. Reuse an existing component or follow [single-solid authoring](../m2/authoring.md).
   For product-specific shapes use an internal `assembly::lookup` entry,
   as here. Supply validated local anchors and one identity-placed solid
   per recipe. The internal tagged `subrack-part` is excluded from Add
   component. Its dimensions are fixed in the fork. Assembly operations,
   manual placement, links and history still work. Envelope references
   cannot be promoted to printable by editing the JSON.
3. Implement `Build::build_cached` by delegating to the generated document,
   preserving the worker cache, then add a top-level registry entry. Never
   include the product in component lookup. This first product annotates
   its manifest with IDs and BOM at the existing registry dispatch point.
   The CLI and Studio call the explicit materialization function. Another
   product would need its own dispatch and report mapping. No change to
   the v2 schema, expression evaluator, solver or new worker type is needed.
4. Test headless resolution, the fork with a cold cache, native and worker
   export parity and geometry-specific independent controls. Rebuild all
   three clients together.

## Studio state

The bay list and grid use a specialized Dioxus editor alongside the
existing Schemaform catalog and fixed Dioform placement editor. Controlled
HTML inputs with daisyUI classes keep unfinished slot strings in a draft.
No new per-render binding conversions. The existing editor's 64-snapshot
session stores accepted designs and selection IDs; source sharing for
STEP is unchanged. The draft gate cancels queued or in-flight downloads.
Only a validated change enters `commit`. While editing positions the
preview repositions existing bodies by ID when definitions and membership
match. Other drafts leave the accepted geometry in place. Superseded
worker replies cannot replace a newer scene. The synchronous OCCT operation
itself can finish. Teal highlights the selected bay. Hiding uses definition
IDs across moves. Visibility has no effect on manufacturing.

**Open as editable assembly** is a one-way copy. The tab keeps one source
snapshot; **Download source JSON** recovers it. This slot belongs to the
tab and remains available even when a different assembly is opened there.
It always holds the last fork's source until used to return or replaced.
Save both documents before
closing, opening a second fork or returning. Returning replaces the edited
assembly; its edits do not propagate. Reloading a saved fork needs the
compiled `subrack-part` recipe, no source configuration, browser state or
asset files.
