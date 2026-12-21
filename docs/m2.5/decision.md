# M2.5 decision

**Keep the changes for private development.** Deploy Studio and its
worker together. The design JSON, CLI and manufacturing formats remain
compatible. The browser's internal preview protocol now sends rigid poses
with local meshes. The new reader accepts old scenes. The M2 reader
cannot decode new scenes.

## What earned its place

* **Release settings.** Studio UI WASM fell from 4,480,158 to 2,799,712
  gzip bytes (−37.51%, exceeding the 15% goal). Studio with the worker
  fell from 11,612,480 to 9,275,989 (−20.12%). On the cold compressed
  washer route Studio submitted sooner in 19/20 pairs. Keep size
  optimization and fat LTO scoped to the apps, with speed overrides
  for Studio's preview, BVH and vector math. Drop optional names for
  distribution; use `WASM_NAMES=1` for debugging. This costs link time
  and makes production stack traces harder to interpret.
* **Geometry.** Retain fully compared immutable geometry within each
  device. After warm-up a placement writes just 288 instance bytes per
  viewport plus draw uniforms. M2 wrote 48,816 bytes before uniforms.
  The benefit is reliable avoidance of uploads and allocations. A
  three-view placement still waits for the worker and UI scheduling.
  [Paired latency](benchmarks.md#three-view-placements) was flat on
  hardware WebGL2, modestly better on NVIDIA WebGPU and worse at the
  median on software WebGPU.
  Keep the 16-entry, 16 MiB per-view limit on inactive history and the
  [uncached diagnostic path](rendering.md). Actual GPU memory also
  includes active draws, transient allocations, textures and driver costs.
  [Combined WASM capacity](benchmarks.md#memory-and-uploads) increased
  6.875 MiB and then stayed flat through 160 mixed requests.
* **CAD.** Reuse the exact volumes already checked during the job.
  [Isolated tests](cache.md) matched 55 pairs across qualities and warm
  edits. Keep the existing deep copies, Boolean order, tolerances and
  manufacturing pipeline. [Independent verification](testing.md#results)
  matched seven CLI/worker cases, including the hidden part, excluded
  reference, transformed plate and repeated spacers.
  Browser one-bay p95 was 814.60 ms. All 40 returns to the cached rack
  were faster than M2; shared-clearance p95 was still 1,691.80 ms.
* **Forms.** Keep the composing-key safeguard, corrected optional group
  selector and keyboard-safe preset reset. Keep numeric spelling, parse
  guards, reactive draft assembly, domain-specific presence mapping and
  fractional timing decoding until their [retirement checks](testing.md#form-integration)
  pass. [Eight verified issues](upstream/issues.md) cover the independent
  gaps. No upstream change is required to run this release.

## What stays out

* The [controlled matrix](attribution.md) exercised 39 cases in 20 rounds.
  Runtime validation added 1,521,999 gzip bytes over the held shell.
  The measured kit increment on an already rendered schema was 155,805.
  Keep the validation policies, both UI integrations and both backends.
  The observed code duplication around the validator builder warrants
  investigation, with no established safe replacement.
* [Size experiments](bundle.md) rejected `z` and uniform `s` because
  large-scene decode slowed. The small extra saving from Binaryen at
  `s` did not justify another release tool. Removing `Workload` would
  break four public exports. Deferring the worker would move a required
  download onto the first build and complicate offline use.
* Keep complete scene messages for now. Even with zero geometry uploads
  the worker still sends 49,215 bytes per placement. Message delay includes
  time waiting for the UI, so the timings cannot predict the benefit of a
  delta protocol. Revisit for larger assemblies with measured transfer
  pressure and a tested full recovery path.

## M3 recommendation

Proceed to a **separately scoped M3** for private use. Retain the paired
workload, independent manufacturing checks and per-device upload assertions
as regression tests. Prioritize changed-holder Boolean time when setting
the next performance budget. A shared clearance still rebuilds both
holders. Validate interaction on target physical displays before making
frame-rate claims. No M3 authoring or relationship features were added.

External deployment still requires review of [distribution rights](../m1/distribution.md)
and the [JavaScript evaluation dependency](testing.md#content-security-policy).
Safari/Metal and physical presentation remain open checks. Use the
[visible browser replay](testing.md#physical-display--safari) to collect
CPU submission timings there.
