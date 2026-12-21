# A · UI upgrade

Baseline `f4940c7` passed [26 native tests](evidence/upgrade/m3-baseline.log)
and [Chromium adapter checks](evidence/upgrade/m3-base-adapters.json).
Strict CSP still prevents the JS evaluation used by the Dioxus adapters.
There were no other failures in this baseline subset. The old independent
consumers deliberately exercise missing features and defects.

| Library | M2.5 | Selected |
|---|---|---|
| Dioform, core and derive | 0.10.0 | crates.io 0.11.0, `dioxus-field` enabled |
| Schemaform, schemaform-dioxus | 0.9.0 | crates.io 0.10.0 |
| [Kit](https://github.com/sagikazarmark/dioxus-daisyui-components) | `bc4656cef841c87b4483c05aa407de0e34aecf64` | `c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615` (main, no preview) |

[Release and PR checks](upstream.md) · locked Studio identities
[before](evidence/upgrade/tree-before.txt) and [after](evidence/upgrade/tree.txt)
· [target graphs](evidence/upgrade/graphs.json). The [standalone replay](repros/README.md)
at `ebb25ac` covers the old and new consumers for all eight issues. The
application checkpoint is `2422f71`.
Only the form families, the kit and the validator dependencies changed in
Cargo.lock (jsonschema 0.66.1, fancy-regex 0.21.0). `scripts/graphs2.py`
also compares source strings. One Dioxus 0.7.10, dioxus-field 0.9.0,
primitives `8db95e8d6e024f3181547100ba74724db0793780`. The existing
`npm ci` lock (Tailwind and CLI 4.3.5, daisyUI 5.8.3), Rust 1.100.1,
bindgen 0.2.130 and `cargo metadata` CSS staging remain compatible.
Use the historical checkout for M2.5 size attribution; its pinned probes
and prior reports are unchanged.

## Consumer decisions

* **Dioform 145**: remove the spelling signal, formatter closure and event
  handlers in [placement](../../crates/dioxus-parameters/src/placement.rs).
  Opt in to `format_on_focus_exit()`. Keep the parser rejecting nonfinite
  numbers and trailing `.` so an unfinished edit stays blocked across blur.
* **146**: keep dirty **or** parse errors, `can_submit` and the actual
  `begin_submission` gate. Validation of the previous typed value can
  succeed while `-` remains in the field.
* **Schemaform 89**: replace the reader/visible finding/node walk with
  one reactive `snapshot()` in [live.rs](../../crates/dioxus-parameters/src/live.rs).
  Project retained text into the host draft by its current JSON pointer.
  Keep the mechanical `Spec` check, revision-scoped external findings,
  binary64 comparison normalization, keyed external replacements and IME guard.
* **90**: remove the nullable schema rewrite, seed filtering and projection
  of absence back to null. The planner now preserves missing, null and object
  as distinct JSON. `Remove` means absence; setting null is explicit.
* **91**: remove CSS coupled to built-in markup. `FixedObjectRenderer` puts
  the supplied presence actions in kit buttons, retains findings, help,
  summary focus targets and adapter-owned children.
* **Kit 65, 66**: consume the corrected native picker focus and controlled
  value reconciliation directly. No application DOM repair required.
  **67**: keep clearing a standard view only when the camera changes
  externally. This allows successive classic arrow presses as well as a
  repeated Front command after orbit. The recipe preset has a permanently
  controlled placeholder.
* Keep `serde_json::Number` for flattened fractional worker timings with
  `arbitrary_precision`. The adapter replay injects 0.125 and 0.375 ms.
  Keep the explicit CSP limitation from [M2.5](../m2.5/testing.md).

## Replay

At checkpoint A in `devenv shell`, set `ENGINE`, `CHROME` and GPU flags as
in [M2.5 testing](../m2.5/testing.md), then:

```sh
npm ci
sh scripts/ui.sh forms studio auto
sh scripts/worker.sh
sh scripts/upgrades3.sh
node scripts/payload3.mjs dist
```

The script runs the dependency checks, native tests, wasm Clippy and
browser tests including an ephemeral `/studio3/` prefix. See
[baseline files](evidence/upgrade/baseline.json) and
[new files](evidence/upgrade/selected.json) for raw and per-file gzip-9 sizes.

| Delivered bytes / gzip-9 | Frozen M2.5 | A |
|---|---:|---:|
| Forms | 6,053,592 / 1,985,454 | 6,060,853 / 1,988,793 |
| Studio UI WASM | 8,241,711 / 2,799,712 | 8,258,821 / 2,805,741 |
| Studio including bootstrap + worker | 30,820,281 / 9,275,989 | 30,826,849 / 9,281,009 |

Studio grew 5,020 gzip bytes in total. The frozen UI and CAD WASM
matched the local M2.5 release archive by SHA-256. [Build](evidence/upgrade/build.log)
and [SDK](evidence/upgrade/m3-worker-A.log) used existing dependency caches.
Chromium 157 / SwiftShader passed the [planner](evidence/upgrade/forms.json),
[typed form](evidence/upgrade/slices.json), [three views](evidence/upgrade/assembly.json)
and [CSP, IME and preset tests](evidence/upgrade/adapters.json).
Compare [before](evidence/upgrade/before/light.png), [light](evidence/upgrade/light.png),
[dark](evidence/upgrade/dark.png), [mobile](evidence/upgrade/mobile.png),
[assembly](evidence/upgrade/mount.png) and [narrow](evidence/upgrade/narrow.png).
The [repeat](evidence/upgrade/m3-verified-a.log) includes 27 native tests,
keyboard focus, caret position, injected worker findings and repair. The
[WebGL2 replay](evidence/upgrade/webgl.json) used an NVIDIA RTX 3060.
