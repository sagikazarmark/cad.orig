# Interactive costs · one Linux workstation

Release Studio, actual SDK worker, 1280×800 software Chromium on loopback.
`just editor-summary` recomputes median / nearest-rank p95 in ms from
[raw observations](evidence/bench.json). Two warm-up pairs then 20
measured pairs in each series. DOM events drive rendered controls here;
the separate creation runs use Playwright input. All timings include
concurrent host activity. Budgets were [set in advance](plan.md).

|Observation|Plate 100 → 120|Undo to 100|32 features, shift 5 → 6|Undo to 5|
|---|---:|---:|---:|---:|
|Input through Apply appearing|35.30 / 51.00|—|20.65 / 29.10|—|
|Click through scheduler dispatch|2.60 / 6.80|2.30 / 3.70|4.70 / 9.40|4.90 / 7.50|
|Worker round trip|79.90 / 104.10|80.80 / 109.60|24.70 / 30.50|19.95 / 35.80|
|Solid phase within worker|60.15 / 79.60|62.60 / 83.40|17.20 / 22.50|14.80 / 25.00|
|Mesh phase within worker|14.60 / 22.60|14.00 / 18.20|1.20 / 1.50|1.20 / 3.20|
|Receipt through frame observation|52.90 / 76.00|58.75 / 80.90|25.55 / 43.80|28.80 / 33.90|
|Click through matching frame|134.60 / 180.50|144.30 / 172.10|57.55 / 76.50|51.50 / 80.30|
|Click through both frame and Saved locally|208.05 / 220.70|206.35 / 224.30|198.65 / 209.50|200.00 / 216.50|

* **Cold**, one observation: navigation through initial export eligibility
  for the catalog solid 1820.1 ms, including 629.8 ms worker start. First
  32-feature build after import 73.9 ms round trip. No network estimate.
* **Meaning of “frame”**: first animation-frame observation of a current
  exportable job and matching viewport revision. The input proxy waits
  for the Apply control. Neither measures physical display latency. Save
  timing includes the debounce and any wait for a frame; it is an upper
  bound on the observed transaction acknowledgement. Individual medians
  are independent. Validation, packet, encoding and decode are in the
  raw rows. Browser clock rounding can give zero for short phases.
* **Verdict**: all measured p95s within 100 / 500 / 750 ms for input,
  frame and save. No builds during typing, one per timed Apply or Undo.
  Ten rapid changes issued ten builds in this run. Final W=110 and
  32613.241156 mm³. Single flight permits intermediate jobs to finish;
  no guaranteed reduction in job count. The 33rd operation was rejected
  without advancing the session. Long history here is a simple common
  with 29 translations. Boolean-heavy histories may behave differently.

## Comparability and payload

The initial M6.1 direct worker plate round trip was **33.05 / 34.70**;
the first rebuilt-worker run under load was **69.15 / 86.80**. Investigated
with consecutive `scripts/solid61.mjs` runs, using identical serialized
inputs in fresh Chromium processes. Each ran 50 cases and 240 warm jobs.
The [four series](evidence/baseline.json) include both the original and
paired samples. Paired results:

|Case|M6.1 solid|M6.2 solid|M6.1 round trip|M6.2 round trip|
|---|---:|---:|---:|---:|
|Plate|39.45 / 62.40|36.95 / 44.20|52.50 / 79.40|49.70 / 58.10|
|Wide|38.70 / 50.00|39.20 / 48.40|52.95 / 64.50|52.10 / 62.40|
|Common|7.00 / 9.80|6.15 / 9.80|9.40 / 13.30|8.00 / 12.40|
|32 features|11.95 / 14.80|10.95 / 13.90|15.45 / 23.00|14.35 / 18.00|

The original slowdown did not repeat in the paired comparison. Order
and other work on the host remain confounders. No throughput improvement
claim. Worker input / scene bytes 6157 / 41184 for plate and 11563 / 1248
for 32 features. No new geometry cache.

|Asset|M6.1 bytes / gzip -9n|M6.2 bytes / gzip -9n|
|---|---:|---:|
|Studio WASM|9226325 / 3142861|9416864 / 3209652|
|Worker WASM|23360741 / 6776894|23337440 / 6778255|
|CSS|280621 / 43896|283115 / 44301|

## Retention protocol

Profile-memory UI with matching release worker. No forced JS collection.
Each checkpoint follows two animation frames. `live_bytes` and `live_count`
measure outstanding UI Rust allocations. Worker `capacity` is WASM linear
memory high water. `entries`, `resident` and `inactive` cover the viewport
cache. Chromium `usedJSHeapSize` is a noisy heap observation. None of these
measures process-wide live OCCT or GPU memory.

1. [Switch and repair](evidence/soak.json): two session-only documents.
   Warm ten cycles, then 1,000 cycles of failed intersection, repair,
   Undo into failure, Undo into success and two document switches.
   Six jobs per cycle. Sample after return with no active request and
   empty undo/redo. An earlier editor build completed the same run with
   18,000 live allocations throughout and a 41-byte endpoint increase.
   The final run issued 6,000 measured builds (6,064 including setup).
   Live bytes went from 1,083,494 to 1,083,323. Cycle 800 had 1,097,445
   bytes and 18,136 allocations; the count returned to 18,077 by cycle
   900 and held through 1,000. The spike was transient; its origin is
   unknown. Worker capacity was 8,716,288 bytes throughout. One viewport
   entry stayed resident at 1,104 bytes with none inactive. JS heap rose
   from 4,473,255 to 4,988,125 bytes, below its cycle-200 peak of 5,002,633.
2. [One mounted session](evidence/history.json): alternate 6 and 5 mm.
   Fill the 64-snapshot history first, then 1,000 more accepted edits
   with one matching frame and volume check per edit. Compare every
   hundred edits at the same geometry. No mount reset in this test.
   The allocator stayed at 19,487 allocations with live bytes between
   1,128,583 and 1,128,754 (+60 endpoint). Undo/redo stayed at 64/0.
   The viewport kept two entries, 2,208 resident bytes, half inactive.
   Worker capacity remained 8,716,288 bytes. JS heap ended at 4,923,696
   bytes, below its initial 5,151,805.

Neither run showed sustained retention in the sampled UI allocator or
viewport. For repeat runs the summary flags a change in worker capacity or
cache size and a rise of more than 1% in the median live count or bytes
across the final three checkpoints versus the first three. This regression
check was added after the runs. Inspect the series for smaller trends as
well. Neither loop exercises durable writes or a steady stream of new IDs.
