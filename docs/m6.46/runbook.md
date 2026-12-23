# Reproducing M6.46 locally

> **Archived replay.** Run the extraction and parity recipes in a
> [historical checkout](../viewport.md#historical-checkouts) at the indicated
> revision. For Studio's registry build use [the current checks](../viewport.md#checking-an-update).

The original candidate is `babd612654e7a486003a76d2c54c92f617941ca1`.
The isolated project tree is `5926162519a9563a9a977fe3e86e67739e2ed58d`.
Use an empty directory on a machine with ample space, offline caches, no
registry, hosting or account credentials and no personal browser profile.
Keep results private. Use only synthetic fixtures. A fresh target **and**
a fresh Cargo home prevent Cargo from silently reusing unpacked local
registry sources from a different build of the same version.

## Independent installation

Start at the matching parent revision. Use the pinned shell or the tools in
`projects/dioxus-viewport/CONTRIBUTING.md`. Supply an
absolute `run` outside the checkout. Use separate compiler targets and
record actual `cargo -V`, `rustc -Vv` and `rustup show active-toolchain`.

```sh
rev=babd612654e7a486003a76d2c54c92f617941ca1
parent=$PWD
mkdir "$run/viewport"
git archive "$rev:projects/dioxus-viewport" | tar -xf - -C "$run/viewport"
just viewport-parity viewport-workflows
just external-consumer
cd "$run/viewport"
just check
just rehearse
python3 "$parent/scripts/dry646.py"
just notices "$run/notices"
just test-platform
WEBGPU=1 node tests/browser.mjs
DPR=2 node tests/browser.mjs
```

`dry646.py` requires a populated sparse cache and Cargo's local package
index. It maps crates.io resolution to a read-only mirror of locked
records, including the three staged packages. The second loopback index
simulates an existing release. Expect three dry-run aborts. The separate
registry rehearsal begins with **none** of those packages, interrupts after
the renderer, proves recovery with the earlier lock, then adds the facade.
Its `triangle.lock`, `tree.txt` and `consumer/Cargo.lock` are in the printed
stage. Preserve these and the three `.crate` archives with their SHA-256s.
The snapshot constrains third-party versions. Repeat on a complete,
independently refreshed index before deciding publication.

Follow `projects/dioxus-viewport/RELEASE.md` for the other
compilers, local serving and attended protocol. Confirm the adapter from
diagnostics. Software flags alone are inconclusive. The manual record
hashes an all-file checksum manifest; the automated trace hashes sorted
relative paths followed by HTML, JS, CSS and WASM bytes. The two hashes
have different definitions. Preserve both. Review observations manually
even if the integrity checker accepts a card.

## Serial qualification

Finish all builds before timing. Use the release viewer and reference
bundles left by `just check`, no inherited performance flags or competing
load. Set `CARGO_TARGET_DIR` to the same absolute target used to build
the examples. `sequence646.sh` never builds a demo.

```sh
export CARGO_TARGET_DIR="$run/viewport/target"
cargo build --locked --release -p dioxus-viewport-core --examples --features wire
bash "$parent/scripts/sequence646.sh" "$PWD" "$rev" "$run/sequence"
python3 "$parent/scripts/results646.py" standalone "$run/sequence"
```

Keep the directory even on failure. Review `runs` and all `.err` files;
18 steps must have terminal statuses. Preserve timeouts, partial JSONL,
denominators and every slow sample. Independently compare `identity` to
the Git tree and built assets. Review actual service gaps, idle draws,
context creation and per-phase resource trends. `trace.py` can flag
inconclusive results. Never discard an outlier or substitute an earlier
trace for a missing phase. A fresh remount creates new GL resources;
unchanged upload counters through that phase invalidate the probe.

The measured wheel events are synthetic. Fit setup is outside the timed
window. Only the main view should respond. A gap in input is the stall
control. The instrumented GL microtask measures CPU submission; record
physical presentation separately. For growth, compare settled states
with the same controls visible. Cross-check DOM/listener counts, JS,
embedder and backing storage, WASM capacity, worker count, active jobs
and geometry. Isolate any trend using idle shell, application without
the viewer, static viewer, moving camera, placement churn and worker-only
controls, with instrumentation disabled and GC policy varied. Retain the
raw samples and allocation owners before clearing a growth flag.

## Follow-up viewer

Export `cba1b863525e80f40c913f7a6f8de36d5f2938a7:projects/dioxus-viewport`
to a fresh `$run/followup`. Its `crates` and lock files must equal the
frozen files. Only `demo/src/main.rs` and `tests/browser.mjs` differ.
Repeat the browsers and registry rehearsal there, keeping the prior
package archives, locks and logs available for comparison. Run the new
browser test against the old viewer as a negative control. Check which
assertion failed. Use the full revision in `REVISION` on each trace.

Copy `scripts/{hover,retention}646.mjs` beside `browser05.mjs` in the
disposable Studio tree. From there run the same driver against each
viewer on an otherwise idle machine:

```sh
for build in viewport followup; do
    site="$run/$build/demo/dist/public"
    node scripts/retention646.mjs "$site" "$run/$build-placement.jsonl" placement
    node scripts/hover646.mjs "$site"
done
```

Keep both exit statuses even if a test fails. The placement control warms
100 changes and alternates 5,000 moves and undos, checking the pivot. It
samples WASM capacity without the draw probe. The hover control uses a
settled solid pixel and bounded retries to acquire a hit. It sends no
pointer events between hit and keyboard observation. It uses button
activation without pointer movement, requires fresh hover after reopening
the tools, and compares a stationary label with a new pick after resize.
These synthetic checks do not replace physical input tests.

For `b0baae7` copy `scripts/linked646.mjs` into the same disposable
scripts directory. Invoke it with the viewer's public directory. It
acquires hover on each secondary camera, changes Orbit alone, and checks
invalidation after source camera, perspective and isolation changes.
The final probes hold animation frame delivery across one background
move, then change DPR while keeping CSS geometry fixed. Review the
results as synthetic diagnostics; the DPR probe requires Chromium CDP.

The updated viewer replay uses `b0baae7937c722e91625839884aa8311f0ce238d`
(viewport tree `41ab76716c1626b1161055230e46f762bf22c10f`). Export this
revision separately. Its shipping crates match the earlier revisions.
Repeat the serial commands with the matching revision and fresh paths.
Use its `just test-traces` and `RELEASE.md` instructions. The parent
sequence pins fresh navigation. Run the reload control separately with
`QUALIFY_RELOAD=1 FORCE_GC=0`, retaining those flags for verification.
To repeat the older collector and test behavior use the older revision
of each driver (see `collectors6/` in the evidence).

`2447700393f23d9d612ba36ab9bcfc72c739c91e` (project tree
`fb6d6574156e003c73873347f02f0644989928ab`) changes five files: the
release guide, two Python packaging checks and two Python trace checks.
Run its checker against the earlier traces with **their original**
`REVISION`, `BUNDLE`, `QUALIFY`, `FORCE_GC` and `QUALIFY_RELOAD`.
Preserve the previous checks too. For the repeat registry install, point
`VIEWPORT_ARCHIVES` at the retained archive directory and `CARGO_TARGET_DIR`
at its matching package target. Verify both locks, selected Rust versions
and printed SHA-256 values against those archives.

## Revised facade

Repeat the clean export, packaging and serial work in new directories
with revision `1bd0a963286da67bb9b18b9eebfc40f5e483b0e6`. Use fresh
package targets. Keep the new archives separate even though the version
number is still 0.1.0. Compare with the original client locks: the
facade checksum must change. The two other archives should be identical.
Run `DPR=1.75 node tests/browser.mjs` in addition to the earlier tours.
Run the new browser test and the linked control against `b0baae7` too.
Record expected failures separately from any setup failure.

The preset assertions are for 1280×840 CSS pixels at DPR 1, 1.75 and
2 on an adapter with 4× colour/depth resolve and sufficient texture
dimensions. The comparison checks the full request. At higher densities
(for example, DPR 2.25) High may correctly reduce its backing to the
80 MiB share. For a constrained target compare `Frame.targets` with
`Appearance::targets` using the actual CSS rectangle, DPR, device limit
and resolve capability. Record the limit and actual samples. Keep such
a trial separate from the full-quality comparison.

For the emulated high-density control, run `node scripts/density646.mjs
"$run/viewport/demo/dist/public"` beside `browser05.mjs` in the
disposable host with its locked npm installation. Compare requested
and actual pixels for High, Fast, Scale only, AA only and High again
at 2.25 and 3. Check that the selected target area fits the per-view
cap, that both High observations match and that the browser reports
the expected sample count and MiB. A missing 4× resolve remains a
separate capability gap.

Keep the CDP session through the tour. In Chromium 157 a DPR override
alone can leave `matchMedia` listeners silent. The driver toggles the
screen media override, verifies the browser's trusted transition and
compares CSS and backing dimensions. The fractional crop check preserves
canvas sizes and moves the second panel by adjusting the gap. It assumes
quarter-step DPRs. Retain the original failed `ab961aa` tour separately
from its replay on the same WASM. Use `logs/r14-replay.mjs` with the
`measure.mjs` and `qualification.mjs` from `followup26/tests/` for the
installed viewer. `logs/r14-final-replay.mjs` adds the crop correction.

The earlier follow-up `074da690c9e785d9c25e63605d22b9a1ba446392` has the
same runtime and package source as `ab961aa`. Only those two revisions
can share that build. Run `just test-traces`, repeat `tests/registry.py`
with `VIEWPORT_ARCHIVES` and the matching target, and recheck all six
traces, leaving the measured viewer's identity in place.

Use the parent scripts at `1bd0a96` or later. Run the callback fixture
from the parent checkout before timings:

```sh
rev=1bd0a963286da67bb9b18b9eebfc40f5e483b0e6
bash scripts/reentry646.sh "$rev" "$run/reentry"
```

This builds a separate two-view host in a **new** directory with an
independent target. Capture the build log, all site hashes and exit code.
For controls set `REENTRY_MODE` to `selection` on `737cc35`, `frames`,
`begin` or `move` on `5cc5be3`, `restart` or `failure` on `5fd64c4`,
`dimension` on `2e7d443`, `identity`, `markers` or `pinch` on `05d349e`
then `resize` on `ac82c0d` and `limits`, `gain` or `collapse` on
`4908db3`. Use `rotation` on `ac64bc6`. Require four limit, four
rotation, two gain and two collapse outcomes on the complete candidate
run. Use a separate directory per build. Rerun a
mode on an existing site with `REENTRY_MODE=missing timeout 95 node
"$run/reentry/reentry646.mjs" "$run/reentry/site"` and repeat with
`duplicate`. Those two perturb recorded observations and should fail at
step six. Require the specific failure in each control. A build error,
timeout or unrelated assertion invalidates the comparison.

With the `1bd0a96` host, run `REENTRY_MODE=blur-hover` first against
`9b1f739` in a fresh directory. Require the captured hit and Cancel
followed by a missing hover clear. On `1bd0a96`, the full test must
observe the clear before mouse-up. `REENTRY_MODE=retire` must cancel
the queued callback after both unmount, preserve the camera across
remount and submit one fresh report per view on renewed input.

The original `5cc5be3` through `a8fb34c` scheduler fails E0503. First
preserve the compiler failure. For the seven behavioral controls from
`5cc5be3` through `ac64bc6`, use the reviewed `logs/r26-historical.sh`
from the private evidence in place of `scripts/reentry646.sh`. It
checks the original scheduler digest in the temporary export and applies
only the signal copy from `9b1f739`. Record both hashes. Always use
the ordinary script for `737cc35` and for the release candidate.

Unset `HEADED`, `DPR`, `CHROME_ARGS`, `WEBGPU`, `QUALIFY` and `TRACE`
before the headless orbit runs. Run the reference first, then wgpu, with
`timeout 180 node tests/browser.mjs demo/target/three-d/public three-d measure`
and `timeout 180 node tests/browser.mjs demo/dist/public wgpu measure`.
Save both streams in `logs/r27-reverse-{reference,wgpu}` and start/end
receipts in `logs/r27-runs` using the `sequence646.sh` format with stages
`r27-reverse-reference` and `r27-reverse-wgpu`. Use `timed27/` for the
forward sequence. From the parent checkout run:

```sh
python3 -B scripts/orbit646.py "$run" 27
python3 -B scripts/orbit_test646.py "$run" 27
```

The first exit code includes timing holds. The second command checks
rejection of modified copies in memory. Report raw input rate, active
interval count, p95 and full worst gap per backend and order. The
54–66 Hz comparison population is separate from headed high-refresh
trials. Run those with `HEADED=1` and retain the actual display, device,
browser and adapter. Playwright emulates focus. Neither a positive page
focus sample nor a virtual display verifies foreground OS focus.

For the separate virtual display replay, set `HEADED=1` and
`CHROME_ARGS='--enable-unsafe-swiftshader --use-angle=swiftshader --force-device-scale-factor=1'`.
Run each measurement under `xvfb-run -a -s '-screen 0 1600x1000x24 -dpi 96 -nolisten tcp'`.
Keep the original default-Xvfb results, including the exact DPR failure.
Use the same unmodified export. To check Firefox beyond initial mount,
run `python3 -B "$parent/scripts/firefox646.py" "$run/firefox-tour.py"`
from the exported viewer. Use that new file in place of `tests/attended.py`
for `firefox` only. Require three ArrowRight/Home cycles with fresh draws,
changed axes, exact restoration, unchanged secondary axes and no alerts.
Preserve the console stream through shutdown.

Run `node scripts/resources646.mjs "$site" "$run/resources.jsonl"`
beside the other browser probes outside the timed workloads. With a
fresh process per case it counts creation and deletion of WebGL objects
across idle, edge toggles, visible resize, full restore and single-view
restore. It keeps only weak references. A call to delete an object
does not establish the time that the driver released its storage.

On the same viewer and viewport size run
`node scripts/restore646.mjs "$site" "$run/logs/r27-wrappers.jsonl"`.
This compares resizing plain GL canvases, replacing GL textures and
framebuffers, keeping the viewer idle and hiding/restoring all views.
Each trial ends with a remount. The probe keeps a weak reference per
creation, so its JS heap size includes instrumentation. Compare how
many explicitly deleted wrappers remain reachable after collection,
including after the old contexts have been lost. The controls omit
the renderer's other attachments and draw commands. Neither a positive
count nor its disappearance proves a driver leak.

Store the resource, owner and visibility JSONL files as
`logs/r27-{resources,owners,visibility}.jsonl` under the run directory.
After the standalone checker, run `python3 -B scripts/memory646.py "$run" 27`.
This compares restore, motion and churn observations against the preceding
phase and compares idle samples with the same preceding activity. It
flags recurring increases, retained counts and differences in outstanding
GL calls. Check the printed digests, measured adapters and browser
versions. Class counts alone cannot establish what retains an object.
Use version 10 for the earlier schema 5 data without GL counters or
wrapper observations.

For browser layout history, run `node scripts/layout646.mjs "$site"
"$run/logs/r27-layout.jsonl"` beside `browser05.mjs`. Four fresh processes
alternate the ordinary and reserved-space cases in both orders. Each
cycle must shrink the three canvases to 1×1, restore their backing
dimensions and issue new GL draws. The spacer holds the footer in place
while the views are hidden. Check footer movement, live and buffered
layout-shift counts and sources, collected embedder bytes and adapter.
Compare 5→60 and 100→200, preserving the initial observations. Run the
same probe on the earlier bundle separately under `r10-layout.jsonl`.
Performance observers are confined to this diagnostic. Their presence
can affect memory, so compare against the separate heap censuses.

For the extra WebGL context after remount, use
`node scripts/contexts646.mjs "$site" "$run/logs/r27-contexts.jsonl"`.
Compare the idle viewer, plain replacement canvases, ordinary viewer
remount and a remount with three pending adapters cancelled. Each has
three active contexts. Compare the initial class paths with those after
1, 2, 20 and 40 steps and another 60 frames without interaction. Count
an initial or previous snapshot ID match only if the idle control
preserves identities. The probe discards snapshots and identifiers,
keeping class names along one shortest path per native context.
An empty path means no route was found after excluding weak edges
and shortcuts. Alternative paths, object ID reuse and driver storage
remain outside this check.

Save `10 0` and `27 0` on separate lines only for successful exits in
`logs/r27-layout-runs` and `logs/r27-contexts-runs`, recording actual
nonzero statuses on failure. `python3 -B scripts/history646.py "$run" 27`
checks trial order, adapters, draws, recoveries, displacement and the
idle identity control before reporting class paths. Preserve failed
attempts separately if a probe needs to be corrected.

To check the interpreter's own node table, run `node scripts/slots646.mjs
"$site" "$run/logs/r27-slots.jsonl"` next to `browser05.mjs`, then repeat
on the earlier bundle with a different output path. This exploratory
test adds a weak reference to the interpreter in the loopback JavaScript
response. It logs the original and modified response hashes. Keep it
outside timed and unmodified runs. The script checks old context loss
before recording a canvas in a weak map. A retired age of zero means
the most recent replacement. Distinguish those canvases from pending
mounts that never drew. Never clear a framework node slot from host code.

Run `python3 -B scripts/memory_test646.py` before assembling the evidence.
It exercises missing samples, unmatched GL deletions, wrapper and class
growth, changed controls and inconsistent archive receipts using synthetic
rows in memory. The release archive verifier repeats the analysis on the
collected rows. It accepts a recorded memory HOLD only when it reproduces
the alert and the corresponding exit status.

For a longer study of the timing classes, from the parent create a new
driver beside a staged `browser05.mjs` with Playwright available. Run
outside timed measurements:

```sh
python3 -B scripts/timing646.py generate "$stage/scripts/timing646.mjs"
node "$stage/scripts/timing646.mjs" "$site" "$run/logs/r27-timing.jsonl"
python3 -B scripts/timing646.py check "$run/logs/r27-timing.jsonl"
```

This reuses the hashed `owners646.mjs` workload, takes one buffered
observation per timing type at each checkpoint and disconnects before
collection. Compare idle, completed remount and cancellation through
1,200 cycles and 60 drain frames. Inspect counts, shallow sizes and
heap deltas independently. Never subtract snapshot sizes from the
unmodified stress results.

For 27E-03/05, generate a separate driver with
`python3 -B scripts/endurance646.py generate "$viewer" "$stage/extended"`.
Use an empty destination beside the installed Playwright dependencies.
Keep both immutable sites and original receipts. From the frozen viewer
run the following sequentially on an idle host:

```sh
export REVISION=1bd0a963286da67bb9b18b9eebfc40f5e483b0e6
HEADED=1 xvfb-run -a node "$stage/extended/browser.mjs" demo/dist/public wgpu measure
for reserve in 0 1; do
  FORCE_GC=1 RESERVE=$reserve QUALIFY=hour TRACE="$run/logs/r27-extended-$reserve.jsonl" \
    node "$stage/extended/browser.mjs" demo/dist/public wgpu
done
```

The diagnostic changes only the test harness. It bounds DPR rounding
error below 0.000001 and fractional crop alignment error below 0.001
device pixel. It retains trusted event, backing, hover and pixel checks.
Each layout run uses 100 cycles of four 15-second windows, a spacer in
both layouts, buffered shift counts, footer movement and camera draw
increments between scheduled actions. In the parent run `python3 -B
scripts/endurance646.py check "$run/logs/r27-extended-0.jsonl"
"$run/logs/r27-extended-1.jsonl"`. Inspect per-window deltas as well as
the first 60, all 100 and final 25 cycles. A plateau after warmup does
not remove an earlier growth flag.

## Disposable Studio comparison

Use the parent source and its offline worker SDK, without credentials,
with a verified existing OCCT cache. `scripts/integrate425.py` requires
the candidate as HEAD, even when called from a later documentation
revision. Stage into fresh directories. Never change the parent lock or
the real Studio dependency paths.

```sh
cd "$parent"
python3 scripts/integrate425.py "$run/base" base
python3 scripts/integrate425.py "$run/candidate" candidate
```

In each disposable copy install locked npm tools with scripts disabled,
then run `sh scripts/ui.sh studio`, `sh scripts/worker.sh`, and
`RESULTS=out/quick node scripts/worker4.mjs dist` after creating `out/quick`.
Use matching worker caches with `CARGO_NET_OFFLINE=true` and independent
build targets. Copy the parent's `scripts/budget646.mjs` beside each
copy's `scripts/browser05.mjs` and run `node scripts/budget646.mjs` from
each root. The test uses an ephemeral profile and the synthetic washer
preview, discards the unsaved layout and checks the target estimates
through entry, perspective and return to Design. The estimates cover the
render targets and a resize reserve; driver allocations require separate
measurement. Require each Design panel to start above the next share,
draw again on entry and exit, fit the new share and return to the
original allocation. For Prepare, the two-panel trial checks observed
bytes only: the 4,000,000-pixel limit at eight bytes per pixel fits
within one 32 MiB share. The four-panel trial exercises redistribution.
In each copy run `sh scripts/ui.sh webgl webgpu auto`
and `SOFTWARE=1 RESULTS=out/quick/lab node scripts/test05.mjs` for Lab.
Keep the observed adapter and the `browser.json` results per copy.
Copy `scripts/home646.mjs` from the parent alongside `browser05.mjs`.
Run `node scripts/home646.mjs` in each copy after timings. It checks
the 111,616-triangle benchmark's zero camera pose on load and after
Home, Enter and Space. Keep the two JSON results and script digest.
In the candidate copy also run:

```sh
sh scripts/profile35.sh counted dist
RESULTS=out/quick node scripts/cancel4.mjs dist
for part in carrier ear rail; do
  TOUR=1 node scripts/editor62.mjs "out/$part" rack "$part"
done
node "$parent/scripts/dimensions646.mjs"
```

For the last command, copy the test beside `scripts/browser05.mjs` in
the disposable copy if the parent lacks installed npm dependencies.
Copy `scripts/touch646.mjs` there as well and run `node scripts/touch646.mjs
"$run/viewport/demo/dist/public"`. This is a Chromium contact-routing
test. The earlier driver reduced the move list and left two contacts down.
The revised driver sends a synthetic DOM pointerup, checks the remaining
pointer ID and verifies that the axes rotate when it moves. Cancellation
uses the browser protocol. Verify native individual finger lifts and
survivor orbit during the attended trial.
After the viewer run and builds finish, from the parent:

```sh
bash scripts/hosts646.sh "$run/base" "$run/candidate" "$run/pairs" \
  "$run/candidate/out/rail/shared.json" --stages
python3 scripts/results646.py studio "$run/pairs"
python3 -B scripts/motion646.py "$run/pairs"
python3 -B scripts/paired646.py "$run/pairs" "$run/base" "$run/candidate" \
  "$run/candidate/out/rail/shared.json"
```

Copy `scripts/{worker,retention}646.mjs` into the candidate's `scripts`
directory and, from that tree, run separately after timings:

```sh
node scripts/worker646.mjs "$run/base/dist" dist "$run/worker.jsonl"
node scripts/retention646.mjs "$run/viewport/demo/dist/public" "$run/controls.jsonl"
node scripts/visibility646.mjs "$run/viewport/demo/dist/public" "$run/visibility.jsonl"
node scripts/owners646.mjs "$run/viewport/demo/dist/public" "$run/owners.jsonl"
```

Copy `scripts/visibility646.mjs` and `scripts/owners646.mjs` as well.
The visibility driver compares
60 checkpoints after five warmups for the idle viewer, keyboard motion,
plain canvas resize, plain GL resize, viewer hide/restore and edge toggles.
Use collected `embedderHeapUsedSize` differences between successive rows
in the same case. This accelerated control has different timing and no
per-draw hooks. Its purpose is to separate the actions in the hour trace.
The owner diagnostic uses a separate fresh browser per case and aggregates
heap snapshot classes by count, shallow size and detached status, discarding
the raw snapshots. It compares 0/20/100/200 cycles of idle, a single reload
followed by idle, opening and closing tools, restoration, remounting and
adapter cancellation followed by a fresh mount. Snapshotting changes GC
and memory behavior. A growing class alone cannot identify its retaining
path. Run both controls outside all timed measurements.

Worker checks compare the transferred bytes at matched revisions. The
five retention cases run in new Chromium processes without the GL probes.
The unavailable case loads the demo with context creation denied. Each
checkpoint records values before and after forced collection. Even the
before samples are affected by earlier collections; use the natural run
for an uninterrupted GC policy. Review first-idle and post-churn changes
against start and check churn on each of the three surfaces. The parent
`results646.py` adds these checks to the independent viewer's trace checks.

The base is the same revision with its original package paths. Historical
M4.25 and M6.45 measurements remain separate. Compare each pair before
pooling. Record selection, width and other edit timings, cache and upload
invariants. Missing substage measurements need a new instrumented pair.
For the first two pairs the collector makes a temporary copy of the
gesture runner with 40 rounds instead of 30. Each of translation and
rotation has 80 gestures and up to 320 within-gesture intervals per
surface. Confirm the actual counts and timing in each `summary.json`
and retain `gestures.json` for the event series. The original script is
untouched. Record whether the cache counters, inverse drift and cancelled
trials agree with the baseline.
`motion646.py` recomputes within-gesture intervals from the raw view
submissions. It matches input event indices across all three views before
calculating movement latency. Its last column marks insufficient samples,
33 ms misses and paired regressions over 10%. An assertion means the
evidence is incomplete or inconsistent; inspect the retained failure
before interpreting any partial summary.
`paired646.py` checks order, assets, device, pick identities, cache counts
and 20 samples of each edit. It reports the actual p95 trial's dispatch,
worker and remaining time, per-pair flags and differences by order. The
remaining time includes unmeasured stages and scheduling. The script also
checks the 16 checkpoints in each 1,500-cycle control. A review flag makes
the command exit nonzero independently of the original producer status.
For the updated hosts use a new pair directory and append `--stages`
to `hosts646.sh`. This adds two temporary collector variants. Each
accepted edit retains the dispatch, receive and first submission times,
packet size, encoding, return transfer, decode, upload and submission
durations. Encoding and transfer are inside the worker round trip.
Decode includes the copy to WASM, validation and index construction.
Subtract decode, upload and submission only once from the time after
receipt. Keep the remaining interval separate; it includes scheduling
and UI work. Each completed gesture also records all three accepted
frame timestamps and revisions for release-latency verification.
Run full `just disposable-integration` separately for the historical
crossovers, native tests, export, recovery and soak suite. Restore by
discarding only the new staged trees. Recheck parent metadata and lock,
and keep all earlier reference and release evidence unchanged.

If the exact offline worker SDK is unavailable, the supplemental runner
`bash scripts/compat646.sh "$run" "$run/compat27"` requires the `orig27`,
`host27`, `viewer27` and `paired27` results plus the matching source and
staging receipts in `logs/`. It compares staged sources and the distribution
hashes against the first pair before reuse. Record the provenance and
limitations of any reused worker. Set absolute `CHROME`, `OCCT_CACHE`
and `PYTHON` (OCP and lib3mf), put PrusaSlicer on PATH for `--info` only,
and set `CARGO_NET_OFFLINE=true`. Use a new directory outside the
checkout. Keep both native logs, geometry reports, worker hashes, Studio
recovery results, per-stage exit codes, both orders and the four UI/worker
crossovers. This check uses distinct compilation targets. It cannot certify
a new SDK build.
Run `python3 -B scripts/crossover646.py "$run/compat27"` to check the
worker transfer samples, four symlink targets, device identity, hit and
cache invariants, and edit stages. Each crossover ran once. Treat the
timing deltas as diagnostic and keep both orders of the six primary pairs.

## Demo review on loopback

Copy `scripts/public646.mjs` beside the staged browser tools. With
`CHROME` set, run `node scripts/public646.mjs "$previous" "$site"` using
the untouched `b0baae7` and `1bd0a96` public directories. The previous
build is a rollback test fixture only. The server binds to loopback,
serves both generations of hashed assets, switches the HTML, and checks
a deep link and a missing asset. The proposed headers allow WASM and
inline styles. Record the actual network transfers, keyboard operations,
accessibility tree, retry focus and emulated media settings. Review
document language, contrast and focus with a participant. The hosting
provider has no role in this simulation.

From `viewer27/demo` use `cargo tree --locked -p demo --features web
--target wasm32-unknown-unknown --prefix none --format '{p}' -e EDGES`
with `normal,no-proc-macro`, `normal` and `normal,build`. Store those as
`logs/r27-demo-{runtime,normal,build}.tree` in that order. Check actual
versions and licenses against both lockfiles. The private evidence includes
`logs/r27-rights.json` with the repository, commit, file, Git blob ID and
SHA-256 of each supplemental text. For an independent check, compare
the locked `.crate` checksum and `.cargo_vcs_info.json` with that record.
Inspect the repository root at the recorded commit, including any dirty
flag. Verify candidate files against `notices/supplement/<sha256>`.
`rights646.audit` runs offline during archive verification. It checks
input coverage and evidence integrity; license applicability requires review.

## Private evidence

The `babd612` revision identifies the viewer and the two host trees.
Use the later parent checkout for the collectors and this document.
`scripts/bundle646.py` accepts a manually reviewed, private directory
and a **new** ZIP filename. Include the `SOURCE.txt` commit and tree,
run notes, docs, packages, individual Cargo index records, license
inventory, checked source hashes, both generated client locks, checks,
timing and collector inputs. Exclude credentials, executable outputs,
personal profiles and project data. Replace private paths in logs before
packing. Keep browser JSONL unchanged and check the recorded hashes.

```sh
python3 -B scripts/bundle646.py "$run/reviewed" "$run/evidence.zip"
python3 -B scripts/bundle646.py "$run/evidence.zip"
```

Verification checks every ZIP member in a fresh temporary directory.
The ZIP digest is outside the ZIP. A successful integrity check certifies
only the bytes and named cross-checks. Read every nonzero stage and every
independent review before making a decision.
