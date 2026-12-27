# µcad preview (M5)

**Browser build:** µcad now publishes a separate WebAssembly crate under
the `mucad` name. [The 0.7.1 browser example](model-forms-m5-wasm.md)
runs entirely in a web worker after the static assets load. The original
0.5.1 native build below remains available for comparison.

The [mounting plate](../examples/microcad/mount.µcad) is an independent µcad
implementation of [the native fixture](../examples/sketch/mount.json).
It exercises the [shared descriptor and form](model-forms-m1.md) and the
same viewport as Customizer. The native CLI can regenerate a mesh locally.
This experiment does not add a µcad reader to Studio or Customizer.

## Run

From the repository root with the usual Rust, WASM and Node tools:

```sh
just model-forms-m5
HEADED=1 node scripts/model-forms-m5.mjs
```

Set `CHROME` to a local Chromium executable for both commands. Otherwise
the recipe installs the Playwright headless shell for tests; for the
interactive window also run `npx --no-install playwright install chromium`.
The first run installs the pinned CLI with its published lockfile under
`target/microcad-0.5.1`. No OCCT build or container is required.

The second command opens a private Chromium window. Choose **Pin for
comparison** and change **Plate width** from 80 to 100 mm. Check for
+20 mm in X and +6,000 mm³ in volume. Choose **Top** and check
**Overlay pinned edges** to see the original bore at X = 68 mm beside
the current bore at X = 88 mm. **Restore pin** brings back the
80 mm plate as one undoable edit. The pin lasts only for this session.
Use **Undo** and **Redo** beside **Parameters** to revisit the last 20
accepted changes without running the CLI. The [keyboard shortcuts and
history rules](model-forms-m5-wasm.md#undo-and-redo) match the browser preview.
Use [Variations](model-forms-m5-wasm.md#keep-named-variations) to name,
compare and apply up to six designs without calling the CLI again.
The native preview keeps them in memory only and has no JSON file controls.
Then try `-`, `0` and `12`. The last valid preview stays
visible. **Restore last valid** returns all inputs to the displayed
preview without running the native compiler again. Try **Compact**,
**Wide** and **Reset**. Closing the window ends
the session. Serving `dist` alone has no native bridge.

The recipe writes the generated descriptor, screenshots and measurements
to `out/model-forms-m5.*/runtime/`. The browser test reads vertices from
the displayed scene, checks the bore center moves from 68 to 88 mm at a
constant 12 mm edge offset and checks the mesh volume increases by
6,000 mm³. It also delays old successes and errors across newer edits,
injects a broken mesh and verifies recovery.

## What the provider can do

- [`microcad` 0.5.1](https://crates.io/crates/microcad/0.5.1) exposes
  resolved documentation via `doc --no-std -g mdbook`. The adapter reads
  the description, ordered argument names and literal millimetre defaults
  from `src/Mount.md`. It requires the four known names. Labels, bounds,
  steps, presets and the identity revision are adapter policy. A change to
  the source or its bindings requires a revision bump. Markdown is a
  version-specific dependency; unsupported declarations stop loading.
- The launcher serves static assets on loopback. A Playwright binding on
  its main page accepts a full numeric draft. The adapter checks names,
  types and ranges again, then appends one named `Mount(...)` call to a
  fresh copy of the fixed source. Each export runs in a private directory
  with a ten-second timeout. At most one process runs with one edit queued.
  The page matches replies by `DraftId`, including after unparseable edits.
- `export` can report a failed assertion with exit status zero. The adapter
  maps the known clearance assertion to `/width`. Other failures stay at
  form level. It requires a successful export message and a fresh bounded
  ASCII STL, checks finite vertices, directed edge pairing and positive
  signed volume, then converts to binary STL for `preview::Packet`. The
  viewport reconstructs normals from winding. Mesh measurements are
  approximate at the chosen `0.1mm` resolution.

## Original 0.5.1 findings

Keep the provider opt-in. The published CLI's locked
`wasm32-unknown-unknown` check failed in `microcad-lang-base` 0.5.1 at
`src/lib.rs:40` (`Url::to_file_path`, E0599). Its driver also relies on
filesystem paths and a locally installed standard library. The CLI and
driver are AGPL-3.0-or-later. Review licensing and runtime isolation before
distribution or hosting. The experiment adds no dependency to the workspace,
worker or application bundles.

Only run the reviewed checkout fixture. A separate process and temporary
home are **not a sandbox**. There is no source upload, arbitrary program
execution endpoint, template serialization, project persistence, exact
solid, STEP export or print preparation here. For those native workflows
see [M4](model-forms-m4.md).
