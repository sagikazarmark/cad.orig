# Replay and evidence

## Five-minute replay

With the [local build and server](../../README.md#local-quickstart) ready,
use a disposable profile. Preserve a private backup before the first
**Save plan**. The project upgrades to v2 and old readers refuse it.

1. Open [PS1 layout](http://127.0.0.1:8785/studio/?model=gridfinity-layout).
   Choose **Prepare → Arrange all** with A1, edge and gap 5 mm. Check
   [five copies](evidence/arranged.png), bounds (39.75,62.75) to
   (216.25,193.25) and zero import shift.
2. Select #4 in the bed. Press Right to violate the gap; inspect disabled
   downloads, then **Undo**. Press Up. Confirm #5 stayed in place. Save,
   wait for **Saved locally**, reopen [without a model query](http://127.0.0.1:8785/studio/)
   and enter Prepare. The single should still be 1 mm higher. **Delete
   saved plan** requires confirmation; **Undo → Save plan** restores it.
   The design remains intact.
3. In Design import the [edited sample](../../examples/prepare-edited.cadproject.json)
   through Projects. In Prepare check −5.246 mm Y, **Preview import**
   then **Show original**. The [risk control](compatibility.md) adds an
   exclusion to a disposable copy. The yellow panel and unchecked box
   gate the affected 3MF and ZIP. Acknowledgement leaves the poses alone.
4. Import [Two plates](../../examples/prepare-small.cadproject.json).
   Compare the selected partial export with **All plates · ZIP**.
   The two files are independent. Changing a bin height back in Design
   makes the plan stale. Revisit Prepare and verify refusal until review.
   Stop at digital files.

Fast terminal checks from the root, with the matching CLI:

```sh
just follow-summary
target/release/cad prepare predict examples/prepare-edited.cadproject.json --json
just follow-artifact  # when the private ZIP is present
```

## Build and local gates

See the [shell, reader, SDK and browser prerequisites](../m5.5/testing.md).
Linux x86-64, Python 3.13 with assertions on; `PYTHON` runs OCP 8.0.1.1
and lib3mf 2.5.0. PrusaSlicer 2.9.7 information only. Use `CHROME`,
`FIREFOX`, `GECKODRIVER`, `WEBKIT`, Xvfb, Node/Playwright and a verified
Podman worker setup. Preserve the OCCT cache checks, staging locations
and locked versions. Pick fresh paths and allow space for disposable
browser profiles. Serialize builds sharing a Cargo target directory.

```sh
mkdir -p out
export ENGINE=podman OCCT_CACHE="$PWD/target/occt-cache" SLICER_INFO_ONLY=1
just follow-tests                       # native/CLI, portfolio and offline evidence
just project-build                      # lint, release Studio + worker
RESULTS=out/prepare-risk just follow-risk
just follow-cross
PROFILE_DIST=out/allocator just follow-profile
PROFILE_DIST=out/allocator RESULTS=out/retention just follow-soak
PROFILE_DIST=out/allocator RESULTS=out/heap just follow-heap
just follow-bundle follow-artifact
```

`follow-summary` runs offline with standard Python and tracked evidence.
`follow-bundle` uses a matching release CLI in `target/release` or
`CARGO_TARGET_DIR`, the independent readers and fresh temporary directories.
It checks the external allowlist before writing, and refuses to replace
different bytes. `follow-artifact` compares the ZIP
and every member with recorded digests, including both small files inside
their own archive. Both recipes honor `BUNDLE`. No private archive is
necessary in CI. The [workflow](../../.github/workflows/projects.yaml)
uses `just` for native, cross-target packing and offline checks.

### Full local run and historical comparison

Use the frozen M4.5 (`3d24059`) and M5 (`17e7bd6`) release pairs;
verify against [historical hashes](../m5/evidence/payload.json). For
rebuilding frozen pairs use the [M5 instructions](../m5/testing.md).
Keep these outside `dist`; rebuild the working tree last. The rack
runner checks both WASM hashes per pair including the recorded current
build. For the M5.5 baseline, `a331d95` matched the [archived candidate](../m5.5/evidence/payload.json).

```sh
export M45_DIST="$PWD/out/m5/base" M5_DIST="$PWD/out/m55/base"
RESULTS=out/complete-follow just follow-full
# Individual gates if isolating a failure:
RESULTS=out/prepare-full just m55-full
RESULTS=out/quiet just follow-rack
```

`follow-full` runs `m55-full` including the one-thousand-action regression,
then the production comparison, cross-browser, risk, endurance, heap and
serial rack tests, local bundle and evidence checks. Keep other workloads
off the machine during timing. `m55-full` may need toolchain downloads
inside the worker container. A previously built matching `PROFILE_DIST`
can be supplied to `m55-full` alone. The real vendor suite is separate
and opt-in.

### Offline desktop replay

Use the [dedicated Nix shell and AppImage prerequisites](../m5.5/testing.md#optional-real-slicer-integration).
Only `m55-slicers-fetch` can download the pinned releases if absent.
The actual importer sessions have no network, host home or printer
access. The driver sends input only to a disposable Xvfb display.

```sh
RESULTS=out/prepare-inputs just m55-fixtures
nix-shell scripts/slicers55/shell.nix
export HANDOFF="$PWD/out/prepare-inputs"
just m55-slicers-fetch
RESULTS=out/prepare-desktop just follow-desktop
```

`follow-desktop` uses `m55-slicers` and `follow-custom`, then re-reads
vendor saves and compares object minima to native predictions. Look in
`checked/` for the two compact reports. Do not copy entire result trees,
browser profiles, application logs, vendor projects or original private
inputs into source or the handoff. Use the [manual checks](compatibility.md)
if GUI layout or locale differs.

## Live checks on this pass

* `m55-full` passed with a separately built matching allocator distribution:
  project native and CLI, M5 native, project lint/build, worker lint,
  legacy four-way packing, Prepare native and Chromium, strict readers,
  fixtures, timings and 1,000 interactions, `m5-check` and `project-browser`.
  Generator counts were 36 headless and 53 with kernel. The project checks
  included conflict, abort, quota, recovery, assembly and import privacy.
  The frozen M5 browser refused v2 and preserved the row. The original
  354 mm row 3MF matched the M5.5 local baseline byte for byte
  (`3f723394c39a41317ae881c7150eeffb23cb2269deb71f29ca216dc756c9b64b`).
  All eleven handoff inputs matched their original hashes.
* Separate `m55-native`, `m55-browser`, `m55-fixtures`, `follow-tests`,
  `follow-risk`, `follow-cross`, `follow-rack`, `follow-heap`, `follow-bundle`
  and `follow-artifact` runs passed. The 10,000-action campaigns and
  matched control ran together; the longer compaction control ran separately.
  The combined [endurance](soak.md) evidence passed the same verifier.
  The recorded desktop reports reproduced byte for byte from the saved
  projects. Offline `summary`, `project-summary`, `m5-summary`,
  `m55-summary` and `follow-summary` passed.
  See [geometry](evidence/geometry.json), [import evidence](compatibility.md)
  and [production packing](packing.md). Local `actionlint` passed.
* [Firefox 160.0.1 and WebKit 27.2](evidence/cross.txt) passed synthetic
  import, Arrange, driver keyboard arrows, collision, undo, local save,
  browser process restart, restored poses, a real selected download with
  independent world and manifold checks, narrow layout and stale refusal.
  Firefox clamped a requested 390 px window to 500 CSS px; WPE ran at
  390. One simultaneous Xvfb attempt lost a Firefox session. Serial replay
  passed. The Firefox run logged graphics/deprecation and browser URL
  classifier diagnostics. No mobile touch, accessibility or full browser
  matrix qualification.
* `follow-full` and `follow-desktop` were dry-run as wrappers. Their
  constituent checks ran in stages. No remote CI, deployment, old
  milestone-wide `legacy-release`, `configurator`, `project-full` or
  `m5-full` rerun. No upstream code change, public archive or printer work.

## Prepare timings

Chromium release, 20 samples per action. Median / nearest-rank p95 ms.
Editing through last observed workspace mutation; download through anchor
click. Reopen measures entry into Prepare. [Live M5.5](evidence/baseline.json)
and [candidate](evidence/bench.json) were separate runs on a working host;
the candidate full run overlapped other verification. Use these as
observations, without attributing differences to a single change.

|Action|M5.5|Candidate|
|---|---:|---:|
|Arrange|0.60 / 0.70|0.70 / 0.90|
|Validate|0.30 / 0.40|0.40 / 0.60|
|Plate switch|0.45 / 0.60|0.90 / 1.30|
|Turn|0.80 / 0.90|0.80 / 1.00|
|Drag|0.50 / 0.60|0.70 / 0.80|
|Drop|1.05 / 1.20|1.20 / 1.50|
|Selected 3MF|244.45 / 263.10|259.40 / 278.50|
|Worker for selected|243.35 / 259.60|258.10 / 276.70|
|ZIP|249.55 / 284.70|262.30 / 273.70|
|Reopen|9.05 / 9.90|10.10 / 12.70|

[Native](evidence/native.json) plan 0.03464 / 0.04461 ms, manufacturing
measurement 184.51 / 194.69, check and write 39.21 / 40.38.
[Payload](evidence/payload.json) vs M5.5: Studio +15,222 raw / +6,089
gzip bytes, worker −17,200 / −147, CSS unchanged.

## Quiet rack replay

The [historical serial repeat](../m5/measurements.md#serial-repeat)
showed M4.5 → M5 p95 changes of 34.7 → 45.1 ms for swap and
96.3 → 109.9 ms for the coupon. It used an intermediate M5 build.
This replay used the final M5 release. [Six runs](evidence/rack.json)
in forward then reverse order, one Chromium 157.0.8103.78 process per
run, Ryzen 5 5500, RTX 3060, WebGL2 via ANGLE, 742 × 605 at DPR 1.
No overlapping builds, benchmark or desktop campaigns. The host was
still a shared working machine, without CPU isolation.

The [original benchmark](../../scripts/subrack4.mjs) navigates afresh
with HTTP caching disabled on each of 20 iterations per run. It exercises
the whole rack sequence including move before swap, a fit change, fork,
assembly edits, recovery and bay edits before coupon. Time from input
to first submitted matching frame, or download anchor for ZIP. Median /
nearest-rank p95 in ms. Worker time includes solid and mesh phases.
Separate quantiles cannot be added.

|Run in order|Swap|Swap worker|Coupon|Coupon worker|Coupon ZIP|
|---|---:|---:|---:|---:|---:|
|1 M4.5|31.40 / 32.9|19.90 / 21.6|79.70 / 96.0|69.25 / 77.8|90.65 / 97.4|
|1 M5|31.00 / 35.9|20.00 / 22.5|81.10 / 96.1|73.45 / 78.5|90.50 / 96.3|
|1 current|31.20 / 32.8|19.65 / 21.1|80.00 / 81.9|69.45 / 73.9|90.30 / 104.0|
|2 current|31.05 / 34.1|19.10 / 21.4|80.25 / 94.7|70.90 / 75.4|90.25 / 97.4|
|2 M5|31.45 / 47.1|20.25 / 29.6|80.70 / 96.3|73.00 / 78.4|92.00 / 99.1|
|2 M4.5|31.50 / 36.4|20.40 / 25.0|80.20 / 97.2|71.70 / 77.9|92.45 / 97.0|

* **Swap:** eight mesh hits, zero misses, builds or uploads throughout.
  The elevated tail recurred in M5 run 2. Iterations 10 and 11 took
  47.1 and 47.5 ms, including 23.5 and 23.1 in the solid phase. Current
  run 1 also had a 47.8 ms outlier (35.9 worker, 28.7 solid). With 20
  samples, p95 drops the single slowest observation. Current solid p95
  was 15.6 / 16.0 ms across runs. Dispatch p95 was ≤0.5 ms throughout.
* **Coupon:** four builds, four misses and 20 uploads per action on all
  three pairs. M5 solid medians were 47.95 and 47.75 ms versus 44.15
  and 45.35 for M4.5, 45.30 and 45.75 current. Solid p95 across runs
  was 48.1–52.1 ms; the historical 68.4 ms M5 tail did not recur.
  Mesh p95 ranged from 23.1 to 23.8 ms. Current ZIP export worker
  p95 was 102.1 and 95.9 ms, with a slowest first-run ZIP of 110.6 ms
  (107.5 worker).

No consistent current regression on these actions. Keep the timing
controls and avoid a speculative cache change. Two runs per release
cannot distinguish scheduler variation from occasional kernel stalls.
