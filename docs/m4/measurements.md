# M4 measurement method and results

## Release results

[Raw samples](evidence/bench.json), 21 December 2026 10:29:04–10:30:11
UTC. Each row has 20 observations. The last column counts new solid
builds, mesh hits and immutable geometry uploads per action; the counts
were identical in every repetition. Export rows cover download latency.

|Action|Median ms|p95 ms|Builds / hits / uploads|
|---|---:|---:|---:|
|Navigate and load|1,141.60|1,250.60|8 / 0 / 40|
|Preview slot 6 locally|11.60|12.50|No worker request or upload|
|Move 5 mm|31.75|34.80|0 / 8 / 0|
|Swap and repack|31.20|32.90|0 / 8 / 0|
|Change channel, nut and bore|429.15|461.40|4 / 4 / 20|
|Switch frame|32.45|35.00|2 / 6 / 10|
|Undo frame change|30.50|31.90|0 / 8 / 0|
|Open editable assembly|30.45|45.70|0 / 8 / 0|
|Download assembly STEP|69.30|73.20|—|
|Move A in fork|30.80|41.10|0 / 8 / 0|
|Restore source|34.20|36.20|0 / 8 / 0|
|Add repeated bay|32.40|35.90|0 / 8 / 0|
|Change width|48.00|53.70|1 / 8 / 5|
|Change device|33.85|45.30|1 / 9 / 5|
|Remove bay|31.10|33.40|0 / 8 / 0|
|Switch to coupon|80.15|95.90|4 / 0 / 20|
|Download coupon ZIP|91.00|98.20|—|
|Restore field|32.10|35.70|0 / 8 / 0|

All 20 cold navigations exceeded a second; none of the 340 subsequent
actions did. The slowest edit was 462.8 ms. The combined fit edit changes
the 84-hole rail, guide and both decks. Its median worker round trip was
416.35 ms, with 203.00 ms solid and 203.85 ms mesh medians. A warm move
still spent 21.15 ms in the round trip, including 13.35 ms in the solid
phase. Use the local preview during entry. A committed update's 34.8 ms
p95 does not imply continuous 30 fps interaction.

## What the times cover

[Runner](../../scripts/subrack4.mjs) · [offline checks](../../scripts/summary4.py)
· [release digests](evidence/assets.sha256). Linux x86-64, Ryzen 5 5500,
Chromium 157.0.8103.78 headless, Playwright, Node 24.22.3. Single
1280 × 800 page, DPR 1, 742 × 605 canvas. WebGL2 via ANGLE Vulkan on
NVIDIA RTX 3060. `--enable-precise-memory-info`, `?debug`, WebGPU hidden
on the test page. The product still tries WebGPU first.

The latency run uses release WASM, a loopback server and 20 navigations
in one process with the HTTP cache disabled. Each creates a new worker
and geometry caches. The OS cache, driver and browser process can be warm.
Actions run sequentially after the preceding revision has rendered and
become exportable. No discarded warmups or trimmed outliers. Medians use
the mean of the middle two samples; p95 is rank 19 of 20. These are
repeat measurements on one shared machine, without a baseline speedup
claim. The historical NUC one-bay workload is different.

- Load starts at navigation time origin. For accepted changes the clock
  starts at the initiating button event in document capture. Editing text
  and selecting options before Apply are excluded. The end is the first
  recorded frame submission for that accepted revision. Each operation
  must dispatch one build. The separate local draft starts on `input`
  and ends at an updated submission with the same revision and no build.
- Dispatch ends at the scheduler's build start, before serialization.
  `worker` includes serialization, posting, execution and transfer until
  browser receipt. `solid` and `mesh` are nested generator phases.
  Even a complete hit copies cached solids. UI decoding, scene updates and
  frame submission add to elapsed time. The page observes submit timestamps;
  neither scanout nor GPU completion is measured.
- Exports end when the app clicks the blob download link. The runner
  also waits for a browser download event. Disk write time is excluded.
  It requests the entire fork's STEP and the four-body prototype ZIP.
  File correctness is checked in a separate [tour](testing.md).
- The measured sequence moves B one slot, repacks B before A, changes
  all three fit values to C29-N61-D38, selects Printed4U, undoes the
  frame change, forks, downloads STEP, moves the A guide from 30 to 35
  offset, returns to source, adds a copy of the 25 mm bay, widens it
  to 35 mm, changes its device from 20 to 12, removes it, switches to
  the coupon, downloads the ZIP and restores the field.

## Live allocations

[Allocator samples](evidence/soak.json) · [cancellation controls](evidence/cancel.json).
Separate `profile-memory` build of Studio with the release worker.
The [M3.5 allocator](../m3.5/memory.md) counts live Rust allocations
in the UI. The test alternates the B movement buttons 1,000 times by
DOM click in one session, checking device X=45/40. Every 20th move
includes a partial `5.` entry, Escape, undo and redo. All 1,100 commits
used warm geometry. Every 100th checkpoint waits two frames and requests
V8 garbage collection. The selected ID, position, undo depth 64 and
empty redo stack match. The [plan](plan.md) compares edits 200–1,000.

|Counter|200|1,000|
|---|---:|---:|
|UI live bytes|2,143,499|2,143,407|
|UI live blocks|15,711|15,711|
|UI linear memory bytes|7,995,392|7,995,392|
|Worker linear memory bytes|40,632,320|40,632,320|
|Geometry uploads / bytes, cumulative|40 / 698,512|40 / 698,512|
|V8 used bytes|4,191,380|4,370,312|
|DOM nodes / listeners|1,147 / 58|1,187 / 58|
|User Timing marks / measures|0 / 0|0 / 0|

Live bytes ranged from 2,143,407 to 2,143,589 after warmup. No recurring
positive slope, new immutable geometry uploads or timing accumulation.
The page heap was higher at the end; the profile does not count browser,
GPU or OCCT live allocations. Constant WASM capacity alone cannot establish
a retention bound.

The [full replay repeat](evidence/soak-repeat.json) gained 44 live
bytes and zero blocks from 200 to 1,000. UI capacity grew from 7,667,712
to 8,388,608 bytes by edit 300 and held there. Worker capacity, upload
counts, history and timing results matched the first run.

An early driver retained alert element handles. Switching to locator
waits reduced the increase from 35 to five nodes per 100 edits, one per
browser fill. In separate sessions, [plain input and Studio](../../scripts/cancel4.mjs)
each gained about one node per fill through 1,000, then held at 1,011 and
2,112 respectively through 1,300. Studio with synthetic `input` plus
Escape settled at 1,112. This is consistent with bounded browser editing
history. It does not identify a browser bug. The allocation result applies
to the measured sequence; mixed long-running sessions still warrant checks.

## Legacy motion

The clean [SwiftShader three-view run](evidence/legacy-gestures.json)
missed the 33 ms p95 target: worst view 56.7 ms translating and 36.7 ms
rotating. There were 120 gestures, zero builds during drag, zero new
geometry uploads and no observed drift. The release gate overlapped
other functional checks. These figures are diagnostic. Keep the
[M3.5 hardware caveat](../m3.5/decision.md) and repeat its physical
presentation test before revisiting renderer defaults.
