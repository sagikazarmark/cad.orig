# M3 decision: keep directed assemblies experimental

Use the upgraded libraries and assembly v2 for **private development**.
Keep the CLI and static Studio on the same document, generator registry
and resolver. The plate workflow, independent export readers and warm
placement counters support that choice. Frame pacing, long-session UI
memory and untested platforms remain reasons to limit the scope. Digital
alignment does not establish a safe fit, print strength or load rating.
The [distribution restrictions](../m1/distribution.md) remain in effect.

## What changed

| Area | Outcome |
|---|---|
| Upgrade | `2422f71` is the independently runnable application checkpoint. `ebb25ac` adds the old/new standalone replay. All eight issue closures were traced to included PRs. [Evidence, versions and migration decisions](upgrades.md). |
| Protocol | `785413c` checks the UI, worker bootstrap and WASM versions and exercises mismatch recovery. Replace the static files as one set. |
| Assembly | `4f7edb6` adds [rigid poses](transforms.md), [named anchors](relationships.md), [editor](editor.md) and [viewport](viewport.md). `18e0925` adds independent geometry checks. V1 opens as free occurrences; only explicit links move children. The CLI still exports a v1 input as v1. |
| Inspection | `da12b9e` adds [CLI interference](interference.md). `14f4bf1` adds two-point measurements, [local STEP](references.md) and gesture replay. `442d41c` adds rejection and browser tests. |
| Limits | One parent per child, 32 occurrences and 16 definitions. Explicit offsets, no automatic normal flip, no general constraint solving. Three axes and rings; plane dragging deferred. Exact checks run on request in the CLI. Overlapping boxes can yield `unknown`. |
| Compatibility | Chromium WebGL2 and WebGPU, Firefox and Linux WPE exercised. Safari/Metal and physical display timing unavailable. The optional private UGREEN source was absent. Only the original wedge fixture is included. |

### Form integrations

Pin `dioform =0.11.0` with `dioxus-field`, `schemaform =0.10.0`,
`schemaform-dioxus =0.10.0` and kit
`c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615`. The
[upstream ledger](upstream.md) and [consumer matrix](repros/README.md)
record the old and new results:

* **Dioform #145**: opt into focus-exit formatting; retain finite and
  unfinished-decimal checks. **#146**: validation alone still permits a
  stale typed value. Keep parse-aware dirty, submit and download guards.
* **Schemaform #89**: use reactive snapshots for canonical JSON, retained
  input and paths after reorder. **#90**: remove nullable-object rewriting
  and preserve absence, null and populated values. **#91**: use the
  fixed-object renderer and presence actions.
* **Kit #65**: internal focus transitions preserve focus. **#66**:
  rejected choices reconcile displayed value and FormData. **#67**:
  the preset is repeatable after orbit; clear the selection only on
  external camera changes. Keep IME handling, external diagnostics,
  numeric normalization and the fractional timing decoder.

## Review route

Follow the [tour](../../README.md#five-minute-assembly-tour) or run
`SOFTWARE=1 sh scripts/check3.sh` with the [local prerequisites](testing.md).
The regression starts with the v1 plate, previews a wrong alignment and
cancels, attaches both spacers and changes pitch from 48 to 52 mm and
thickness from 4 to 6 mm. [The readout](evidence/tests/attached.png) shows
the new centres at (±26, 0, 6). [Dragging](evidence/tests/move.png) changes
three views without worker traffic. Numeric extrinsic XYZ angles
(23°, −37°, 41°) test a different basis. [Detach and undo](evidence/tests/rotated.png)
preserve the world transforms. Reopen [the saved design](evidence/tests/edited.json)
in Studio or a new CLI process:

```sh
scripts/verified.sh cargo build --locked --release -p cad-cli --bin cad
cad="${CARGO_TARGET_DIR:-target}/release/cad"
"$cad" generate docs/m3/evidence/tests/edited.json --format step,zip,stl --out out/review
"$cad" inspect out/review/assembly.step --json
"$cad" interference examples/attached.json --json
```

The [independent readers](geometry.md) check the notch as well as hole
axes: a 180° plate reversal can look aligned at both holes and still be
wrong. The reference ring is absent from the three manufactured solids.
Treat [imported STEP](evidence/tests/reference.png) as private data:
editable JSON and bundles retain source bytes. Limit imports to trusted
single-solid files. The size, entity and face checks cannot bound every
kernel cost.

## Costs and next task

[Raw observations and timing definitions](benchmarks.md) separate the
5,020 gzip bytes added by A from 126,691 more for M3. The 283-edit
comparison shows slower medians than A. The clean one-bay p95 was
1,358 ms, above the 1,000 ms goal. The runs overlapped other work.
One warm placement still requires a worker round trip on release.
No measured motion required an immutable upload or worker request.

The 33 ms goal applies to consecutive submissions during motion. The
[quiet WebGL2 replay](evidence/perf/gl.json) on an RTX 3060 passed
across all three views: worst p95 17.4 ms translating, 17.3 ms rotating.
Under concurrent load WebGL2 missed it. [WebGPU on Xvfb](evidence/perf/gpu-clean.json)
also missed it on a quiet host, with a worst p95 of 52.8 ms. Input cadence
itself exceeded the budget in those runs. Worker capacity and cached geometry
remained stable, while UI capacity grew beyond the history limit.
**Smallest next task:** replay the same gestures on a physical display
with timestamped pointer delivery and presentation. Compare input gaps
with missed frames, retaining the zero-build and pose assertions. A
separate longer memory trace should distinguish retained allocations
from allocator capacity before increasing assembly limits.
