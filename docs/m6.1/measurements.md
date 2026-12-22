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
|Plate|18.396/18.783|26.418/27.113|26.45/37.80|35.55/47.40|
|Width 120|18.478/18.768|26.588/26.897|26.80/29.50|35.65/41.10|
|Ø6|18.499/18.716|26.543/26.836|26.35/30.40|35.60/40.60|
|Bypass|2.055/2.116|4.139/4.230|2.80/4.40|5.90/9.20|
|Restore|18.486/18.831|26.480/26.878|26.95/37.40|36.25/50.20|
|Case 90|3.220/3.304|4.706/4.918|4.80/6.50|7.10/8.80|
|Wall 3|3.108/3.192|4.540/4.674|4.90/6.80|7.10/9.90|
|Bracket Ø6|11.074/11.305|15.022/15.350|16.95/26.60|22.20/32.20|
|Shift Z bore|11.109/11.475|15.066/15.513|17.20/26.40|22.10/33.90|
|32 features|5.489/5.636|6.960/7.168|7.45/11.40|10.05/15.00|
|Empty common|—|0.926/0.989|—|1.85/4.00|
|Recovery|2.789/3.137|3.645/4.157|4.55/7.80|6.00/9.90|

* **Cold, separately:** native 28.21 ms from entry to first result
  including file read, excluding process launch. Worker start to ready
  1471.7 ms including WASM initialization and smoke; first plate reply
  another 879.2 ms. Replacement worker 519.5 ms. One observation each,
  local server, no network estimate.
* **Phases:** Job validation includes schema, typed validation, compilation
  and decoding; solid includes a second compilation, OCCT and checks.
  Mesh is separate tessellation; packet includes scene preparation and
  manifest construction. Encoding times scene serialization. Native elapsed
  includes raw preflight and manifest serialization; browser round trip
  includes scheduling, transfer and metadata parsing. No renderer or
  click-to-paint measurement. At width 120, native validation 0.403/0.412,
  mesh 7.285/7.454, packet 0.168/0.181, encode 0.008/0.009; worker
  0.600/0.700, 7.500/8.500, 0.300/0.400 and 0.100/0.200 respectively.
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
  memory grew from 9961472 bytes for the first job to 13697024 bytes,
  then held there for all 20 equal checkpoints. These are capacity
  and whole-process observations. They cannot establish a leak bound,
  count underlying OCCT allocations or cover long browser sessions.
