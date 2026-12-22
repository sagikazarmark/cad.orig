# Prepare retention and recovery

**Keep the strict IndexedDB bridge.** Both 10,000-action campaigns
restored the exact project and poses on every checkpoint. The short study's
disk growth also occurred in isolation, and longer storage-only replay
showed repeated reclamation. JS heap rose within a browser process.
These results do not establish an indefinite memory or disk ceiling.

## What ran

Chromium 157.0.8103.78, loopback with a new persistent profile and origin
per campaign, WebGL2 fallback. The instrumented Studio SHA-256 was
`6e1aff39e7f7257e73f72180f9dce317a6c7e87e24a37109d5041f998c3a58d5`.
It used `profile-memory` with the [matching release worker](evidence/payload.json).
Storage and UI allocation instrumentation are absent from release timing
runs. See [driver](../../scripts/prepare55.mjs) and [replay](testing.md).

* Start with the loose five-object PS1 design. Arrange, add an empty
  second plate, select copy 4, save. Each ten-action cycle turns, undoes,
  duplicates, undoes, locks, undoes, switches to plate 2 and back,
  removes and undoes. Each action yields an animation frame.
* Every 100 actions also rotate, save, undo and save. Every 500 also
  confirm **Delete saved plan**, verify the v1 project and the preceding
  v2 body, undo and save, return to Design and re-enter Prepare. Those
  probes are extra. Require one project, the original v2 body byte for
  byte, a different previous body, the same rendered poses and the exact
  revision after all 12 changed writes. The project revision here is the
  storage transaction counter. The design revision stays fixed.
* After two frames and forced CDP GC, record live Rust bytes/blocks,
  viewport/cache counters, worker capacity, JS heap used, DOM counts and
  IndexedDB origin usage. [Continuous](evidence/sequential.json) ends
  with five seconds idle, GC and a full browser relaunch with the same
  profile. [Periodic](evidence/periodic.json) does that every 2,500.
  The separate [1,000-action regression](evidence/soak.json) also tests
  pointer capture and pose writes.
* [Control](evidence/control.json): fresh empty page imports the packaged
  `Library` only. Same 241 [body lengths](evidence/lengths.json), synthetic
  strings, alternating content and the same two-store strict transactions.
  No CAD or Studio UI. `i` maps to the corresponding workload checkpoint;
  use `writes` for the actual control operations. Check the same current
  and previous lengths and storage revision. Neither this control nor
  the extended one tries to replicate real user timing.

## Observations

|Campaign|Post-GC heap, 500 → 10,000 B|IndexedDB, 500 → 10,000 B|After last restart, heap / IndexedDB B|
|---|---:|---:|---:|
|Continuous|4,072,204 → 4,418,712|136,883 → 2,642,026|3,979,924 / 2,642,126|
|Periodic|4,072,144 → 4,449,976|136,883 → 2,638,484|3,979,960 / 2,638,541|
|Isolated transactions|754,668 → 762,888|136,490 → 2,640,481|711,816 / 2,640,936|

Current and previous bodies remained 2,435 and 965 ASCII characters at
every checkpoint. Storage revision progressed from 1 to 241. No lost
undo, silent eviction or additional project appeared. One viewport,
20 geometry uploads, four entries, 416,704 resident bytes, three observed
requests and 35,782,656 bytes worker capacity throughout the UI readings.
These counters describe the application and its buffers; they do not
measure total GPU memory or the worker's live allocation count.

Continuous live allocation was exactly 1,716,503 bytes in 16,938 blocks
through 10,000 actions. Nodes settled from 1,551 to 1,546 by action
1,000; three documents and 82 listeners. **There is a restart step.**
The first launch starts with `?model=gridfinity-layout`; later launches
restore the project directly. The saved design, plan and poses match,
but the surrounding UI allocations differ. At the four periodic restarts
the process had 20,070 blocks, 1,684 nodes and 91 listeners. After the
first 500 actions in each restored process it held 20,070 blocks, 2,016
nodes and 91 listeners. Live bytes in those three segments were 1,945,359,
1,945,231 and 1,945,122, constant within each. This is a fixed additional
cost on the tested path, with no repeated increment across relaunches.

Continuous JS heap grew 346,508 bytes between the first and last samples.
The final five seconds idle did not reduce it. The three restored 2,500
action segments ended within 128 bytes of each other and dropped back to
about 3.98 MB on relaunch. The isolated control's much smaller increase
means the bridge alone does not explain the UI heap change.

### What grew on the JS heap?

An additional [10,000-action diagnostic](evidence/heap.json) used
`scheduler.yield()` between edits for a faster independent replay. It
captured page heap snapshots in memory after GC at 500, 5,000 and 10,000.
Only type counts and shallow byte totals were retained. Different timing
and snapshot overhead make this a diagnostic, separate from the primary
frame-paced measurements.

|Page observation|500|5,000|10,000|
|---|---:|---:|---:|
|Heap used, bytes|4,074,912|4,330,756|4,420,008|
|V8 `code`, shallow bytes|1,060,460|1,305,756|1,388,308|
|JS `object`, shallow bytes|47,524|47,236|47,812|
|Closures|6,566|6,566|6,566|
|`native`, shallow bytes|23,849,342|24,567,314|24,568,056|

`code` rose by 327,848 bytes alongside the 345,096-byte rise in used
heap. Counts and shallow sizes of all watched classes, including IDB
requests, transactions, promises, buffers and listeners, stayed constant.
This points to code growth as the largest observed JS contributor.
Shallow sizes cannot establish ownership, and the snapshot's native
category includes memory outside the JS heap. Neither the late increase
in code nor the early increase in native memory is fully explained.

### Disk interpretation

The three 240-write profiles retained similar LevelDB log files. Five
seconds idle and a normal restart did little to reclaim space. An
[extended isolated control](evidence/compaction.json) repeated the 240
writes twelve times, sampling every 60 writes. Usage dropped from
3,300,421 to 1,157,562 bytes between writes 300 and 360, then fell
repeatedly. Highest sampled usage was 5,620,635 bytes at write 1,020;
after 2,880 writes and restart, 1,578,530 bytes. The disposable profile
now contained both log and table files. This is consistent with browser
log rotation and compaction. No forced database repair or storage API
change. Chromium's quota accounting and idle behavior are implementation
details. The test profiles lived on tmpfs; no power-loss or storage-device
durability claim. Keep a separate private backup and wait for **Saved
locally**.
