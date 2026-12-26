# µcad 0.7.1 in the browser

Run `just model-forms-m5-wasm` with the checkout's pinned Rust, WASM and
Node tools. Set `CHROME` to an existing Chromium executable to skip the
Playwright download. To use the result in an ordinary browser:

```sh
python3 -m http.server 8081 --bind 127.0.0.1 --directory target/mucad-0.7.1/site
```

Open <http://127.0.0.1:8081/>. After the first preview, disconnect and
change **Plate width** to 100 mm. Try `-`, `0`, `12`, **Compact**, then
**Reset**. Compilation and rendering run in a dedicated module worker.
The static server is needed again for a reload or worker restart.

## Why the earlier build failed

| Published crate | `wasm32-unknown-unknown` result |
| --- | --- |
| `microcad` 0.5.1 (CLI) | E0599 in `microcad-lang-base/src/lib.rs:40`. `ResourceLocation` calls `Url::to_file_path()` unconditionally at compile time. The locked `url` 2.5.8 only provides that method for selected OS targets. A runtime `file:` scheme check cannot make the method available. |
| `mucad` 0.7.1 (CLI) | The URL issue is fixed. E0433 in `commands/watch.rs:28`: the driver omits `Watcher` on WASM, while the CLI still builds `watch`. |
| `mucad-wasm` 0.7.1 | Builds and runs with the published lockfile and `wasm-bindgen` 0.2.130. Uses an embedded standard library and a virtual filesystem. |

In [0.7.1](https://codeberg.org/mucad/mucad/src/tag/v0.7.1),
`mucad-lang-base/src/source/location.rs` uses a target-specific fallback
based on `url.path()`. In an isolated copy of the CLI, applying the driver's
`#[cfg(not(target_arch = "wasm32"))]` to the `watch` module, its re-export,
the `Watch` command variant and the dispatch arm let both `cargo check` and
the release build succeed. That only proves the CLI can link. Its native
process and filesystem interface is unsuitable for a browser.

The recipe builds the upstream [WASM crate](https://crates.io/crates/mucad-wasm/0.7.1)
directly. `scripts/mucad-wasm.sh` verifies the archive checksum, isolates
the extracted manifest from this workspace and builds with `--locked`.
No CLI patch, native launch bridge, OCCT installation or application
dependency change is required. The AGPL-3.0-or-later compiler and example
stay under `target/`, outside the application distribution. Review license
obligations before publishing or hosting.

## What the browser test covers

- The worker evaluates `Mount()` from [mount.mu](../examples/microcad/mount.mu).
  The fixture prints four ordered default dimensions. The adapter checks
  their names, units and bounds and supplies the same form policies and
  presets as the [native example](model-forms-m5.md). This explicit contract
  covers one trusted fixture; the WASM API has no general parameter schema.
- Each valid draft becomes a bounded numeric call to `Mount`. The compiler's
  clearance diagnostic is attached to `/width`. Rejected and obsolete
  replies leave the last accepted mesh and measurements intact.
- At 0.1 mm resolution, `renderMeshes()` returns 280 triangles for this
  plate, including eight with repeated vertices. `exportStl()` gives those
  faces non-finite normals. The display adapter drops only exact repeats,
  checks the remaining directed edges pair and volume is positive, and
  lets the viewport compute normals. This is a mesh preview only.
- The test switches Chromium offline after the first frame and measures
  the actual displayed vertices. Width 80 → 100 mm moves the bore center
  68 → 88 mm and adds 6,000 mm³. It also checks presets, blocked input,
  stale replies, broken mesh recovery and mobile width. Results are in
  `out/model-forms-m5-wasm.*/runtime/summary.json`.
