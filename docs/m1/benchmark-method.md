# M1-14 · Studio browser benchmark

[Runner](../../scripts/bench1.mjs) · [Markdown summary](../../scripts/summary1.py) ·
[shared browser harness](../../scripts/browser05.mjs)

## Reproduce

Run from the repository root in the project development shell. Use matching
release builds of Studio and the CAD worker. For a fresh build, install the
locked Node dependencies with `npm ci`, build the worker with
`sh scripts/worker.sh` (set `ENGINE=podman` for Podman) and the UI with
`sh scripts/ui.sh studio`. The runner reads `dist/studio` and `dist/cad`.
Keep other builds and benchmarks off the machine during measurement.

```sh
export CHROME="$(command -v chromium)"
RESULTS=out/bench1 node scripts/bench1.mjs
python3 scripts/summary1.py out/bench1/results.json > out/bench1/summary.md
```

For a quick check with all workloads and fewer samples:

```sh
ROUNDS=1 EDITS=1 COMPLEX_EDITS=1 PICKS=1 SWITCHES=1 ORBIT_MS=400 \
  RESULTS=out/bench1-check node scripts/bench1.mjs
```

The runner serves uncompressed files over ephemeral loopback. `RESULTS`
defaults to `out/bench1` and replaces that directory's `results.json`.
Use separate directories for different adapters and browser settings.
Record power mode, display server, driver overrides and other load with
the results. `HEADED=1` shows Chromium; `NO_GPU=1` hides `navigator.gpu`
to exercise the WebGL fallback. `SOFTWARE=1` requests SwiftShader with
unsafe flags in the test profile; `CHROME_ARGS` accepts additional
space-separated flags. See the [M0.5 host examples](../m0.5/benchmarks.md).
Check the recorded backend, requested device or WebGL renderer and actual
framebuffer size before interpreting a run. A software flag or an exposed
API alone cannot identify the device.

## Workloads

* `ROUNDS=3`: fresh Chromium processes, 1280 × 800 CSS pixels. Navigate to
  `/studio/?model=nuc-gauge&debug` with HTTP cache disabled via CDP, enable
  caching, prime once and navigate again for the warm sample. OS, driver
  and shader caches may survive. The final warm page runs the rest of the
  sequence in one session, retaining allocation history.
* After one separately labelled warm-up at 0.4 mm, `EDITS=6` alternates
  gauge clearance between 0.15 and 0.6 mm. Switch to the default paired
  rack, import a NUC7 tray, then import dual NUC8 bays with one spacer
  definition placed four times. Switch to the complete enclosure with
  both base and lid. `COMPLEX_EDITS=2` per scene alternates side clearance
  0.25/0.2 mm for the tray, 0.3/0.2 mm for the repeated assembly, and
  width 104/96 mm for the enclosure. Each edit waits for the matching
  accepted revision and submitted frame. Switches, imports and normal
  field edits have separate rows.
* On each edited scene, `PICKS=3` successful surface selections alternate
  with verified background clears. Search the actual canvas screenshot
  for contiguous patches differing from the modal top-strip RGB, excluding
  margins and the axis cue. Try several coordinates if necessary. Only
  non-null hits with a primary pick timing count. Keep the candidate
  pixels, misses, hits and submission delays in JSON.
* `ORBIT_MS=1500`: Playwright sends a horizontal sinusoidal mouse drag
  through Chromium, ending at the starting point. Observe the primary
  frame reports during motion, allow two animation callbacks to settle,
  then check 500 ms idle. Record all observed submission times and CPU
  draw costs, move count and elapsed time. The WebGPU queue wait is a
  single residual `onSubmittedWorkDone` measurement after the drag.
* `DOWNLOADS=1` sequence per scene: STEP, STL, GLB, 3MF, manifest and ZIP,
  all for the full assembly. Require a completed download, matching
  revision, format, scope and nonzero byte count. Check the manufacturing
  manifest against the active configuration and sum fine triangles over
  placements. These checks cover delivery; geometry and file validity
  require independent readers.
* Time the three-view toggle through the latest reported submission and
  record the geometry bytes on the two additional canvases.
  Repeat picking in three live enclosure views, requiring identical
  instance, part and face identity. Select base and lid from the part
  list, return to one view and toggle edges. Check cumulative geometry
  upload bytes across selection, orbit, downloads and style changes.
  `SWITCHES=2` then cycles through gauge, washer and
  enclosure. Reject a 1 mm width, correct it to 102 mm in the same worker,
  and inject one `error` event in place of the next worker build for
  108 mm. Both failures must retain the previous preview and disable
  downloads. Restart must create a new worker and epoch, build the
  pending width and pass another pick test. This simulates a transport
  fault; it does not exercise a real kernel trap or watchdog timeout.

All count and duration overrides are positive integers. A failed trial
sets a nonzero exit status. Inspect `failure`, `last` and `errors` in the
raw file. Tables include completed samples from partial trials, and mark
incomplete trials. A completed trial means the functional checks passed;
performance misses remain visible in the summary.

## Measurement boundaries

* Start is the page performance origin for navigation, the capture-phase
  `input` event for a numeric edit, `change` for models and file imports,
  or `click` for restart. End is CPU submission on the first frame report
  for that revision. The observer retains this frame before a resize can
  replace it. The separate pixel check uses Node time from before navigation
  through Playwright screenshot, PNG decoding and patch search. It includes
  automation overhead. Neither measurement establishes display scanout.
* Worker ready includes startup and the smoke coupon. Start → build
  dispatch includes UI handling and the 150 ms debounce on ordinary edits.
  Dispatch → receipt includes validation, solid construction, tessellation,
  packet and manifest preparation, encoding, messaging and scheduling.
  `timings_ms` splits validation, solid, mesh and packet. Their sum must
  match the job total in each sample. Phase medians can come from
  [different samples](workload-timing.md). Transfer uses
  worker send and UI receive times with aligned time origins. Decode
  includes the copy into UI WASM and scene reconstruction. Receipt → submit
  includes decode, UI updates, frame scheduling, geometry upload and draw.
  These intervals overlap; adding their medians double-counts work.
* `uploaded` counts geometry bytes for one submission, `totalBytes`
  accumulates bytes per viewport. Upload and draw durations cover CPU
  calls that prepare and submit GPU work. Interaction latency starts at `pointerup`
  and ends at the latest linked submission. The primary query is timed
  separately. Input pacing, coalescing, observer overhead and scheduling
  affect orbit cadence. Compare with the M0.5 **browser-driven** drag.
* Worker export time covers the retained job's export call. Download time
  runs from the Playwright click request through local file availability,
  including automation. Files are discarded when the browser closes.
  Preview and manufacturing tessellation settings are in each manifest.
* UI and worker memory are WASM linear capacities. Heap is Chromium's
  `usedJSHeapSize` estimate. Maxima are sampled after operations; these
  data cannot establish peak allocations, leaks, process RSS or VRAM.
  Payload sums HTML, JS and WASM files on disk and gzip level 9 per file.
* Report median and nearest-rank p95 separately by observed device and
  framebuffer. With fewer than 20 samples p95 is the maximum. Repeated
  frames are correlated and single downloads are descriptive. Compare
  unrounded p95 to strict targets of 3 s startup, 500 ms gauge edits,
  1 s complex edits and 33 ms orbit intervals.
