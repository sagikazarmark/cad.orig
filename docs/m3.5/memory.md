# Sustained editing

## What grew

The M3 high-water mark was a real warning. On M3 the live UI count rose
by **27,196 allocations per 100 attached edits**, even after the 64-entry
history filled. Replacing the assembly released only part of that memory.
The [5,000-edit repeat](evidence/memory/before-5000.json) ended at
58,249,585 live bytes, 1,405,945 allocations and 72,482,816 bytes of
linear memory; after another 100 cancellations and document replacement
it still held 53,989,965 bytes. Worker capacity was 9,240,576 throughout.

The [predeclared test](plan.md) compares 200 and 1,000 at the same pose,
history depth and selected occurrence. Absolute net change must be at
most 65,536 bytes and 256 allocations with no repeatable positive linear
trend. The offline checker also bounds every subsequent checkpoint
including the cancellation block. The slope below is the signed endpoint
difference divided by eight. Inspect the full [series](evidence/memory)
for steps or recurring trends; two endpoints alone cannot prove stability.

| M3, 1,000 releases each | Live bytes/100 | Blocks/100 | End live | UI capacity | Worker capacity | Δ live for 100 cancels |
|---|---:|---:|---:|---:|---:|---:|
| Plate, attached pair and clearance ring | +1,151,763 | +27,196 | 14,103,766 | 19,529,728 | 9,240,576 | +990,978 |
| Same plus two copies of drilled STEP | +1,562,276 | +37,180 | 24,715,174 | 32,768,000 | 13,434,880 | +1,219,720 |
| Plate and attached pair alone | +944,060 | +22,199 | 11,836,727 | 16,842,752 | 9,175,040 | +896,529 |

## Discriminating tests and fixes

1. A short stack run tracked allocations made in one gesture still live
   after three more. Repeated sites included standalone NativeSelect
   fallbacks, Checkbox's independent internal conversion, explicit
   ReadSignal creation and converted toggle props. The page held a stable
   58 listeners. Reusing the signal sources and select bindings and using
   controlled native visibility inputs with daisyUI classes flattened
   committed-edit counts. The [first candidate](evidence/memory/interim-attached.json)
   still retained 163,586 bytes on 100 cancellations. Without a commit
   the keyed placement form stays mounted. A 500-cancel probe added
   5,000 blocks per 100 after the first hundred. Surviving stacks led
   to `PlacementForm` and attachment choices. Keeping conversions in
   hooks while refreshing validation metadata fixed this path. See
   [standalone repros and removal tests](upstream/issues.md).
2. The 77,561-byte ASCII fixture occupied 4,963,904 bytes in a full M3
   history, **64 copies**. This plateau is separate from the continuing
   slope. `Session::capture` now moves equal source strings into shared
   immutable `Rc<String>` values across undo and redo. It compares all
   bytes, so two sources cannot alias just because their declared
   digests agree. Indices refer to the private snapshot's own definitions.
   `restore` puts the original bytes back before any design is exposed.
   Branch, eviction, replacement or unmount drops the corresponding
   owners. No global pool. The active design, validation, engine and
   export can still need additional copies. Sixty-four different files
   can still occupy sixty-four history slots. This saves retained text,
   not the transient cost of capturing a document.
3. Flat Rust counters still missed a browser issue. At 200 and 2,000
   commits on `53897bf`, the [heap census](evidence/memory/prelogger-2000.json)
   showed 72,001 → 162,623 native nodes, 27,558,928 → 40,031,056
   reported bytes. JS closures stayed at 6,565. An isolated attached
   run showed **5,081 → 15,137 each** of `PerformanceMark` and
   `PerformanceMeasure` between 200 and 600. [Direct page counters on
   the plain document](evidence/memory/prelogger-timings.json) independently
   matched both counts and rose by 600 more pairs on 100 cancels.
   Sample labels included
   `new_maybe_sync` and `recompute` from Dioxus signals. The automatic
   tracing subscriber records signal spans in User Timing, which persists
   across GC. Studio now starts `dioxus::web::launch::launch_cfg` with
   default configuration. This skips automatic tracing console output
   and timing recording in Studio. The panic hook, worker diagnostics
   and explicit timing probes remain. No clearing other libraries'
   timings. The separate forms and renderer demos retain their launchers.

## Final candidate · `7d27c97`

All three runs passed the 200 → 1,000 bound. The source-bearing history
retained **77,561 bytes**, saving 4,886,343 bytes against M3. Every
sample had zero User Timing marks and measures. Capacities were constant
from 200 through replacement, as were immutable geometry counters through
cancellation. Each scenario retained 58 listeners during editing.

| 1,000 releases each | Live bytes/100 | Blocks/100 | End live | UI capacity | Worker capacity | Δ live for 100 cancels | Live after replacement |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Attached](evidence/memory/after-attached.json) | +21.4 | 0 | 2,119,876 | 5,111,808 | 9,240,576 | +580 | 1,558,431 |
| [Embedded](evidence/memory/after-embedded.json) | −2,483.25 | −4.75 | 3,665,323 | 8,585,216 | 13,434,880 | +602 | 2,339,041 |
| [Plain](evidence/memory/after-plain.json) | +2,523.8 | +4.75 | 1,986,032 | 4,849,664 | 9,175,040 | −19,316 | 1,558,041 |

Two recurring levels about 20 kB and 38 blocks apart explain the signs
in the last two rows. For example, plain had 32,178 blocks through 500,
32,216 at 600, fell back at 700 and 800 and rose again at 900. The
corresponding attached counts were 35,154 and 35,192. The exact source
of this short-lived difference is unverified. Worker caches held 6/7/5
definitions and 175,392/378,032/147,872 mesh bytes respectively. Device
geometry held 48,672/160,496/48,672 bytes. Replacing the document frees
history, but the warm caches can still hold prior resources. Closing
the tab ends the session; replacement is not a secure purge.

`before-*` is M3, `interim-*` is `9cd1d7e`, `prelogger-*`, `tracing`
and `replacement` are `53897bf`, `after-*` is the final application.
At 200 → 1,000 commits the final post-GC page heap still rose by
114,148 / 115,412 / 115,796 bytes. This warranted longer controls.

### Extended attached run

The [independent repeat](evidence/memory/after-5000.json) ended at
**2,119,875 live bytes and 35,154 blocks**. From 200 to 5,000 the net
change was +119 bytes and zero blocks (+2.5 bytes/100). From 1,000 to
5,000 live bytes fell by 48. The post-warm-up UI added one 64 KiB page
by edit 500 and stayed at 5,111,808 bytes. Worker capacity was 9,240,576.
There was no repeated linear rise. The 1,000 subsequent Escape
cancellations added 595 bytes and 21 blocks in total; from cancel 100
to cancel 1,000 the difference was 11 bytes and zero blocks.
After replacement the UI held 1,558,432 live bytes, within one byte of
the independent 1,000-edit attached run's replacement state.

The page heap measured 4,421,604 / 4,536,956 / 4,544,380 / 4,610,472 /
4,614,268 bytes at 200 / 1,000 / 2,000 / 4,000 / 5,000. V8 code bytes
increased 171,988 from 200 to 5,000 while native node count went from
61,759 to 61,303. The late heap increase of 3,796 bytes per 1,000
commits is small compared with the first 800. No evidence of the prior
timing-entry slope remained. These results bound the observed session;
they cannot prove that all browser memory eventually stops growing.

### Replacement and selection

The [100-round test](evidence/memory/after-replacement.json) ended
190 live bytes above round 1 with the same 23,846 allocations. Page
heap grew 203,328 bytes, so a separate [500-round census](evidence/memory/after-replacement-500.json)
alternated between the two documents 1,000 more times. Across the
checkpoints the UI held 2,337,796–2,379,018 live bytes, 23,838–23,931
allocations and 7,340,032 bytes of capacity. The worker stayed at
13,434,880 bytes. Each census had 1,308 DOM nodes, 58 listeners and
6,557 JS closures. History, marks and measures were empty.

| Round | Page heap | V8 code bytes | Native nodes |
|---|---:|---:|---:|
| 1 | 4,216,484 | 1,057,532 | 52,163 |
| 100 | 4,419,032 | 1,253,832 | 57,343 |
| 200 | 4,475,932 | 1,303,344 | 55,937 |
| 300 | 4,518,764 | 1,342,348 | 56,718 |
| 400 | 4,523,508 | 1,345,444 | 56,238 |
| 500 | 4,534,472 | 1,355,316 | 56,247 |

Growth slowed to +15,708 heap bytes over the last 200 cycles. The
increase broadly tracks V8 code size, consistent with warm-up. These
are separate measurements and cannot identify the owner of every byte.

## Method and replay

Use the [testing setup](testing.md). The [meter](../../crates/studio/src/memory.rs)
forwards to `System`, counting successful requested bytes and outstanding
blocks including reallocations. It runs only in the Studio profile build.
Rust live sizes exclude allocator metadata and spare pages. WASM buffer
sizes are capacities, page JS heap is CDP `usedSize` after forced GC,
DOM counters come from CDP, and renderer metrics are app counters.
Heap snapshots are a separate V8 census whose native nodes include browser
objects. Do not add these columns. There is no live allocation counter
inside OCCT/the worker, driver memory measurement, or process RSS claim.
The CAD cache evidence is entry counts, mesh bytes, hits, misses,
evictions and worker capacity. Profiles are excluded from release latency.

`soak35.mjs` uses real captured Playwright mouse input, one viewport,
one snapped move per gesture and complete inverse cycles (Z +15°, X
+5 mm, Z −15°, X −5 mm). Each release advances exactly once, with
no dispatch while held, no new geometry, no cold solid or mesh and
independently checked spacer positions. Every hundred includes selection,
detach/undo/redo/undo, a Top/Isometric round trip, Escape and a new branch.
Every cycle restores the initial configuration and checks redo invalidation.
Sampling follows settling and page GC. The cancellation block verifies
zero dispatch and unchanged design. Replacing with the chain resets undo,
redo and retained history source. `REPLACE=1` repeats the embedded/chain
round trip 100 times with two selection changes per round. It samples
after returning to the chain.

```sh
run=$(mktemp -d "$PWD/out/profile-run.XXXXXXXX")
sh scripts/profile35-base.sh "$run/old" "$BASE_DIST"
sh scripts/profile35.sh "$run/new" "$DIST"
for d in before after repeat replace; do "$PYTHON" scripts/fixture35.py "$run/$d"; done
BASELINE=1 NO_GPU=1 RESULTS="$run/before" node scripts/soak35.mjs "$run/old"
NO_GPU=1 HEAP_CLASSES=1 RESULTS="$run/after" node scripts/soak35.mjs "$run/new"
NO_GPU=1 STEPS=5000 CANCELS=1000 HEAP_CLASSES=1 RESULTS="$run/repeat" node scripts/soak35.mjs "$run/new" attached
NO_GPU=1 STEPS=8 REPLACE=1 RESULTS="$run/replace" node scripts/soak35.mjs "$run/new" embedded
```

For the extended replacement census set `REPLACEMENTS=500 HEAP_CLASSES=1`
on the last command, in a fresh directory with the same fixture.
For baseline extension use `BASELINE=1 STEPS=5000`, default 100 cancels.
`profile35-base.sh` adds the same allocator and history counters to an
archive of `973d760`; the baseline counts every owned string. Its earlier
driver did not include dates, entry counts or heap snapshots. The same
pointer path, document, warm checks and live counter are used on both
sides. `HEAP_CLASSES=1` retains only type totals, `LOCAL_TYPES=1` prints
the largest native classes locally. For short diagnostic stacks use
`PROFILE=profile-stacks` at build time and `STEPS=8 STACKS=1` or
`STACKS=cancel` for the attached run. Use `BASELINE=1` on older builds.
Keep stack captures local. The driver requires a fresh output directory
containing `drilled.step` for the embedded case. Recompute the public
tables with `sh scripts/check35.sh summary`.
