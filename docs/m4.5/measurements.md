# Local persistence measurements

Linux x86-64, Ryzen 5 5500, Chromium 157.0.8103.78 headless, WebGL2
ANGLE Vulkan 1.4.329 on RTX 3060, DPR 1, 1440 × 960 window. Rust 1.100.1,
wasm-bindgen 0.2.130, Node 24.22.3, release `studio`, one viewport.
The [driver](../../scripts/projects45.mjs) hides WebGPU for this test.
No physical presentation measurement. The timing runs are separate from
allocator instrumentation. [Replay](testing.md) · [Raw samples](evidence/)

## What was timed

Two subrack inputs; the heavy case adds four inactive assemblies each
containing the 77,561-byte M3.5 synthetic drilled STEP. Twenty repetitions
per case. Change the bay label on alternating racks, Apply, wait for
matching geometry and automatic save, switch, back up, read the record
independently, recover previous into a session and reopen current.
Each recovery must match the preceding logical snapshot. These are warm
rack switches with a large project payload. They do not measure rebuilding
four imported solids. The script checks two build requests per edit/switch
pair and zero new solids on the switch.

Median / nearest-rank p95 (19th sorted value), ms except where indicated.

|Observation|Two racks|With references|
|---|---:|---:|
|Apply → ready matching frame|40.95 / 48.70|40.35 / 49.60|
|Apply → Saved locally|196.80 / 219.80|238.85 / 307.50|
|Click → active button changes|8.10 / 11.00|8.55 / 12.80|
|Active change → ready matching frame|36.45 / 44.80|31.80 / 43.60|
|Previous save → recovered session|15.65 / 20.60|27.30 / 33.00|
|Downloaded bytes|1,098.5 / 1,102|323,250.5 / 323,254|
|Record bytes|2,612 / 2,619|664,036 / 664,043|
|CDP IndexedDB usage, bytes|135,937 / 243,755|259,060.5 / 304,101|

Save includes the 180 ms coalescing interval and strict transaction
completion. DOM MutationObservers mark UI state changes. Recovery
includes the automated confirmation and Rust validation, ending before
waiting for the matching viewport. Record size is UTF-8 of a JSON
representation of the browser record including both body strings and
revision. It excludes index rows. CDP measures origin storage including
browser overhead, possible compression and delayed reclamation. It can
be smaller than serialized size.

These are from the complete post-fix run. The configurator and release
checks shared the machine. The slowest acknowledgements were **292.3**
and **1,049.3 ms** respectively. With 20 samples p95 excludes the slowest
observation. Closing on a timer risks losing work; wait for the status.

The [starting distribution](evidence/baseline.json) had no automatic
acknowledgement, save slots, project switch or rollback. The same rack
label Apply to ready frame measured 41.45 / 49.80 ms standalone. Save
JSON click to anchor invocation was 0.20 / 0.20 ms for a rack and
0.80 / 1.30 ms for one reference assembly. The anchor was intercepted
before browser download handling; no disk durability can be inferred.
The project path includes validation and UI work. Timing differences
alone cannot isolate their individual costs.

## Isolated repeat

After both release gates finished, I repeated baseline and candidate
in fresh profiles with the same browser, driver, worker and GPU.
[Twenty new samples per case](evidence/quiet/), median / p95 in ms:

|Observation|Two racks|With references|
|---|---:|---:|
|Apply → ready matching frame|35.80 / 41.10|31.35 / 40.70|
|Apply → Saved locally|192.10 / 196.50|232.25 / 468.60|
|Click → active button changes|5.90 / 6.70|6.60 / 8.40|
|Active change → ready matching frame|27.55 / 36.20|27.85 / 32.40|
|Previous save → recovered session|10.00 / 12.00|19.05 / 21.30|

The same standalone Apply measured 29.80 / 39.50 ms. The two local
save maxima were 198.3 and 502 ms. The reference-heavy save still had
a long tail, even though its median changed by less than 7 ms between
runs. Other builds cannot fully explain the variation. Both runs
checked each stored body and recovery copy. No save latency guarantee.

## Equal-state editing

The [profile replay](evidence/soak.json) applies the
[M3.5 counter definitions](../m3.5/memory.md). In every ten actions,
move B by +5/−5 twice in each document, switching after each four moves.
Save now after each action. At each hundred the same two designs and
first document are active with history reset; only revision counters
advance. No extra build requests, cold solids or additional geometry
uploads after warmup. The same viewport is reused. Its upload counter
stayed at 40, with one observed frame stream throughout.

|After actions|Live Rust bytes|Blocks|Serialized record|CDP IndexedDB|Post-GC JS heap|
|---:|---:|---:|---:|---:|---:|
|200|2,021,120|13,086|2,762|1,291,998|4,070,980|
|500|2,021,055|13,086|2,766|3,216,636|4,117,376|
|600|2,021,083|13,086|2,766|944,578|4,130,748|
|1,000|2,021,049|13,086|2,767|3,511,530|4,135,380|

From 200 to 1,000: **−71 live bytes, zero additional blocks**. All intermediate
samples were within 121 bytes of the starting count. DOM: 1,308 nodes
and 60 listeners. JS heap rose 64,400 bytes, including 4,632 in the final
400. Worker capacity was 40,632,320 bytes. Neither capacity nor CDP
heap is a live OCCT or GPU allocation count.

The IDB increase warranted a second look. It also occurred on the first
candidate with a similar drop at 600. The independent logical record grew
by five bytes as counters gained digits. The browser reclaimed about
2.3 MB between 500 and 600 while edits continued. Across
[three more browser starts](evidence/restart.json), usage was
3,511,929 / 3,511,821 / 3,511,840 bytes. Content matched each time.
Trashing one document kept it recoverable. Removing the project then
removed the row and its rollback slot; the next launch was standalone.
The evidence supports bounded logical retention. It cannot guarantee
when the browser will return disk space, bound a collection of newly
created projects or demonstrate secure deletion.
