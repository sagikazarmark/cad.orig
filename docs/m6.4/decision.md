# M6.4 · owner review only

**Hold broader release.** The analytic controls passed. Software WebGPU
missed the motion budget. Physical frame pacing, attended usability and
fit have no sign-off. No publishing or manufacturing authorization.
[Matrix](plan.md) · [Walkthrough](guide.md) · [Wire schema](schema.json).

## What ran

Release source 67a0528 (modeling d5e0d0e). Tests and evidence tooling
through 35cffad. The ignored `out/m6.4` directory on the test machine
contains the matching `cad` and `dist`. For local inspection only:

```
devenv shell -- python3 -m http.server 8785 --bind 127.0.0.1 --directory out/m6.4/dist
```

Use an empty profile at `http://127.0.0.1:8785/studio/?parts&new`.
Release SHA-256:

```
8edb862a7c020fb2dd381a300bd8f9b44f078562e463e5813a26fa95ef583f41  cad
0668a4cf66f6e3cbb58f32e0a63826ddfcdcdb98e09a9f95ecdce8b9bef2c6db  dist/cad/cad_worker_bg.wasm
b955353396902f1a41cd11546e7d5714a80cf0e757d738ff7396587e93c04511  dist/studio/studio_bg.wasm
```

`just studio-contract`, verified locked release kernel tests (69),
CLI tests (4), native and wasm Clippy and pinned worker build/Clippy.
From a matching disposable build: `just studio-profiles DIR` runs the
blank browser studies, CLI replay, independent readers, pose benchmark
and delayed worker test. The browser scripts accept DIST, CHROME and
SOFTWARE; `PYTHON` points to the OCP + lib3mf interpreter. `just
studio-motion DIR` uses the same round part as earlier runs. For the
additional software WebGPU test set WEBGPU=1 and use the slot file
with `node scripts/view625.mjs DIR/webgpu DIR/adapter/slots.json`.
No CAD binaries in the evidence ZIP.

## Findings

* The blank slotted journey including round controls, Undo and Redo
  recorded 95 clicks, 132 input events and 29 scroll events through
  the last edit. 112022.126849 mm³ for slots vs 112862.126849 round.
  CLI replay matched the browser source prefixes. STEP one shell, axes,
  classifier probes, volume and bounds; STL and Core 3MF mesh connectivity,
  orientation, rim coverage, print placement and arranged volume passed.
  The signed +Y control rejected a reversed or zero displacement.
* Step, taper and mirrored pair were created separately from blank.
  Reader results: 7049.203553 and 7104.123246 mm³ remaining in the
  drilled controls. Two slots in 48×32×6 left 8560.380551 mm³, before
  and after moving the source. OCP checked cylinder extents, cone angle
  and section points. `scripts/profiles64.py` checks the resulting
  designs and `scripts/adapter.py` rebuilds every source prefix.
* Both round and slotted snapshots passed browser attachment and native
  reference checks. In a separate CLI control, a +10 local Z offset put
  the child at (−20,87,39). Two rotated STEP solids, signed bore centres,
  separated bed placement and overlap vs separation classifications
  passed. See `raised.*` and `overlap.interference.json` in each adapter
  directory. M3 browser assembly regression also passed.
* The delayed display worker sent the latest 154 mm draft, cancellation
  discarded a held reply, and applying 160 mm generated exactly one
  committed build. The separate display worker received no export.
  The M6.2 UI, fault, storage and reader suite passed on the final host
  (63 successful geometry states per side). The archive's `editor`
  directory is the M6.25 run. Firefox 160.0.1 reached revision/frame 2
  and 7500 mm³; a script timeout warning appeared during shutdown.
* M6.1 live replay, native, worker, storage, readers and summary
  passed after the schema update: 24 solids per side and 26 worker
  diagnostics, 480 native and 240 worker warm observations. Worst mesh
  volume deviation 0.060%. Native project checks, project lint, M5
  tests/examples, M5.5 native checks and the follow-up packing comparison
  passed in scratch. `evidence/legacy` in the archive holds M6.1 receipts.

## Timing and retention

Same host as [M6.25](../m6.25/decision.md). Median / nearest-rank p95
in ms, 20 warm pairs; timings include browser and automation scheduling,
with concurrent tests. Cold page to eligible was 2288.5 ms once.

|Action|Median / p95|
|---|---:|
|Plate input|29.6 / 36.9|
|Plate apply to frame|125.4 / 154.2|
|Plate local save|197.35 / 206.5|
|Long input|24.35 / 39.9|
|Long apply to frame|62.6 / 97|
|Slotted snapshot duplicate|136.15 / 147.6|
|Undo duplicate|148.25 / 226.3|

Full-history profile, 1,000 cycles: 1,228,574 → 1,228,720 live bytes,
20,847 allocations both ends, 64 undo, two cache entries, 8,781,824
worker capacity. See M6.25 for the 1,000-cycle switching run.
WebGL2 round orbit p95 single off/on 21.2/25.7 ms, multi main
18.1/18.1. SwiftShader WebGPU on slots single off/on 68.4/25.1,
multi main 34/33.7. Different scenes, scheduling and adapters preclude
attributing the difference to the meter. Keep classic and native DPR
defaults; compare Fast on slower systems. No GPU completion measurement.

## Compatibility, limits and rollback

M6.3 CLI rejected new operations. The live schema check first failed
on the four additions. It now verifies the new schema and recovers
the entire frozen M6.1 schema by removing only those cases. Keep modern
files and their backups private. Roll back to matching a233661 assets in
a fresh profile for older designs. Do not downgrade newer projects.

The slotted adapter is synthetic. No real enclosure clearance, strength,
printer, G-code, repeated physical display or participant results. No
exhaustive device matrix, full snapshot-specific storage fault matrix,
general mirror of a pattern, arbitrary topology tracking or extended
preview-worker memory study. See the [study card](../m6.25/card.md).

**Upstream ledger.** Reviewed the pinned construction and transform paths.
No new isolated upstream failure. The [existing report](../m6.25/upstream/issues.md)
remains separate from the local schema and performance findings.
