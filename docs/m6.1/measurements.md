# Measured cost and retained resources

Linux release on one host. The [native rows](evidence/native.json),
[worker rows](evidence/worker.json), [CLI traces](evidence/replay.json)
and [independent readings](evidence/geometry.json) are synthetic.
`just solid-summary` checks counts, codes, geometry and replay and prints
the complete phase table. Times below are milliseconds, median / nearest
rank p95 (`ceil(0.95 n)`); 40 native and 20 Chromium worker observations
per state. These are repeated fresh jobs with edited inputs. The
measurements include concurrent host activity; do not infer relative
kernel throughput or UI frame rate.

|State|Native solid|Native elapsed|Worker solid|Worker round trip|
|---|---:|---:|---:|---:|
|Plate|18.396/18.783|26.418/27.113|24.65/33.40|33.10/44.60|
|Width 120|18.478/18.768|26.588/26.897|24.70/28.40|33.15/37.40|
|Ø6|18.499/18.716|26.543/26.836|24.50/27.20|32.90/36.50|
|Bypass|2.055/2.116|4.139/4.230|2.60/3.00|5.30/6.60|
|Restore|18.486/18.831|26.480/26.878|24.20/28.80|32.70/41.70|
|Case 90|3.220/3.304|4.706/4.918|4.50/5.20|6.40/7.50|
|Wall 3|3.108/3.192|4.540/4.674|4.35/5.10|6.30/7.90|
|Bracket Ø6|11.074/11.305|15.022/15.350|15.30/18.30|19.80/23.10|
|Shift Z bore|11.109/11.475|15.066/15.513|15.25/19.00|19.90/24.10|
|32 features|5.489/5.636|6.960/7.168|7.00/7.50|9.20/14.40|
|Empty common|—|0.926/0.989|—|1.60/1.90|
|Recovery|2.789/3.137|3.645/4.157|4.15/4.70|5.30/6.00|

* **Cold, separately:** native 28.21 ms from entry to first result
  including file read, excluding process launch. Worker start to ready
  307.4 ms including WASM initialization and smoke; first plate reply
  another 177.1 ms. Replacement worker 295.0 ms. One observation each,
  local server, no network estimate.
* **Phases:** Job validation includes schema, typed validation, compilation
  and decoding; solid includes a second compilation, OCCT and checks.
  Mesh is separate tessellation; packet includes scene preparation and
  manifest construction. Encoding times scene serialization. Native elapsed
  includes raw preflight and manifest serialization; browser round trip
  includes scheduling, transfer and metadata parsing. No renderer or
  click-to-paint measurement. At width 120, native validation 0.403/0.412,
  mesh 7.285/7.454, packet 0.168/0.181, encode 0.008/0.009; worker
  0.500/0.600, 7.100/7.700, 0.200/0.400 and 0.100/0.100 respectively.
  Below browser timer resolution some samples read zero.
* **Growth:** input bytes / preview bytes: common 1723 / 1248, after
  29 more translations 11563 / 1248; plate 6157 / 41184, bypass
  6156 / 9728, renamed 6165 / 41184. The plate's live sequence records
  19, 19, 9, 19, 0, 0, 0, 0 calls. The last four are display reorder,
  label change, undo and redo. Full jobs intentionally still replay.
* **Resources:** after each failure and recovery, native RSS 28888 KiB
  initially and finally (maximum checkpoint 28996 KiB). An earlier 20-cycle run grew from
  28980 to 29424 KiB while retaining all sample JSON. Streaming the
  results and doubling the run eliminated that trend. Worker linear
  memory grew from 9961472 bytes for the first job to 13631488 bytes,
  then held there for all 20 equal checkpoints. These are capacity
  and whole-process observations. They cannot establish a leak bound,
  count underlying OCCT allocations or cover long browser sessions.
