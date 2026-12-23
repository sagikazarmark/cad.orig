# M6.46 release ledger

> **Archived ledger.** These decisions and recipes refer to the local
> candidate. See [current Studio integration and testing](../viewport.md).

Baseline `f86869914feca6513df22b69e58b09d6ac899c39`, clean main, 2026-12-23 UTC.
Scope C = standalone component, P = crates.io, S = Studio migration, D = public demo.
C holds propagate to P/S/D. All rows start OPEN, severity release blocker for
the named gates. The baseline column gives the reproducer or evidence to
compare. The last column is the owner's required fix and acceptance check.
Until a dated resolution below supplies a verified revision, no fix is certified.

|ID|Origin|Gate / owner|Baseline|Action and verification|
|---|---|---|---|---|
|A01|§1, 4.25 architecture|C/S lead|diff `73feec5..` and pairs|map modules, test both implementations and record exclusions|
|R01|§2|C lead|no independent acceptance|six independent reports, reconcile each finding; fresh code, install and evidence reviews after fixes|
|P01|§3, CONTRIBUTING|P packaging|`just package` patches unpublished three-d|isolate reference; unpatched packages and two demo tours|
|P02|§3, 4.25 conventions|P/D owner|names provisional, URL absent|recheck both spellings, confusion, registry policy and actual repository/control|
|P03|§3, M1 distribution|P/D rights owner|no inherited grant|obtain written Rust/WGSL/asset permission and audit generated code, resolved license texts and notices|
|P04|§3|C/P toolchain|worker-only 1.97 evidence|1.97, pinned and stable fresh locks; native, wasm, all legal features, intentional errors, docs, demo and examples|
|P05|§3/9|P packaging|path consumer only|tracked clean archive, tar/manifest checks, local registry version-only linked and triangle renders, dry-run, rollback/retry|
|S01|§3, 4.25 testing|S Studio|`just disposable-integration`|single scene in UI/worker/native, profile overrides, wire bytes, cache keys, files, picks, exports, recovery|
|S02|4.25 measurements|S performance|width p95 +19.2/+20.1%; variable selection|repeat both orders ≥3 pairs, 20 edits, separate packet/BVH/handoff/upload/submit and three-view selection; investigate >10%|
|C01|§4, M3 viewport|C controls|four presets and axes only|26 named cube directions, keyboard, adaptive planes/grid/scale, snap, reset/fit/projection, linked and extreme DPR tests|
|C02|§4|C/S host|passive markers|dimension anchors, approximate labels, hover/hit rules and edit callbacks; demonstrate Studio analytic edits|
|C03|§4|C/S host|opaque bodies|ghost patterns, isolation and context; test occlusion/hidden/clipped/pick/fit and exclusion from authoritative output|
|C04|§4|C input|single pointer, wheel always consumed|focus, keyboard/IME, contrast, motion, scrolling, wheel, pen and multitouch transitions with browser tests|
|C05|§4, M3 host contract|C lifecycle|`web.rs` gesture paths|test controlled/local, stale scene and frame rejection, one terminal event on all losses and linked host changes|
|C06|6.45 decision §2|C graphics|Classic gamma mismatch|consistent output, compare all five modes, normals, projection, RGB, edges, shadows/bias/fallback across targets|
|C07|6.45 AO deferral|C graphics|no prototype|bounded AO experiment with matched images, cost, memory and API decision|
|C08|§4|C graphics|`Appearance::targets` silent zero case|validate inputs and counts, device resolve/samples, 128–512 MiB shared budget, resize/DPR/reclamation|
|C09|§4|C lifecycle|loss checked on next draw|bounded idle loss, init cancellation, resources, fresh reduced-quality retry; inject and actually lose devices|
|T01|§5|C core|mutable packets, trusted wire|quotas and fallible validation; seeded parser/math/gizmo tests under limits and deliberate failure control|
|T02|§5|C core|linear path shares intersection|independent oracle, near/tied transformed hits, hidden, boundaries, CSS offsets and stale revisions|
|T03|§5|C graphics|Vulkan tests ignored by default|explicit hardware run, cache/eviction/collision/atomicity, uncached images and geometry masks|
|T04|§5|C QA|two demo tours|linked external host, conditional removal, multiple apps, repeated undo/replace/projection/retry journey|
|L01|§6|C QA|six remounts|1k drawn and 1k rapid cancellation cycles with listener/context accounting|
|L02|§6|C QA|short moves|10k mixed gestures, 5k scene churn, 1k resize/quality changes and 100 fault cycles with invariants|
|L03|§6|C QA|no hour trace|60 min alternating, visibility and idle, bounded runners and interrupted checkpoints|
|L04|§6|C performance|700 rays|1–64 instances, shared/unique, 1k–1M triangles, boundaries, cold/warm costs, serialized and memory envelope|
|L05|§6, 6.45 §4|C/S memory|~4% early, ~0.3% late JS growth|0/100/500/1000/1500/5000 checkpoints; shell/static/moving/churn/worker/telemetry controls, repeat with tracing/GC toggled, identify retained owners|
|L06|§6|S Studio|prior worker timeouts|repeat 1500 preview and 1500 assembly cycles with isolated controls|
|L07|Frozen stress, 6C3|D demo owner|`babd612` placement phase grows WASM by 2,293,760 bytes|`cba1b86` reuses the hover callback; compare identical 5,000-operation placement controls, hover and tool toggles, and rerun before promotion|
|B01|§7, view625.mjs|C/S performance|wheel paced ~33 ms|natural vs sustained 30/60/120/irregular/stall; per-view event/submission/coalescing, idle and overhead controls|
|B02|§7|C/S performance|historical gate misses|≥300 active intervals per condition; matched DPR, preset, views, zoom and linked paths, raw traces and both orders|
|H01|§7, 3.5 testing|C platform QA|tty, no DISPLAY or WAYLAND_DISPLAY|Chromium GL/GPU, Firefox GL, actual Safari/Metal, Vulkan and high-DPI physical replay with adapter and refresh verification|
|H02|§7|C accessibility QA|no participant|attended keyboard, touch and assistive tech sign-off; local runner, blank card and checker|
|I01|§8|C/P CI|nested workflow undiscovered in parent|audit triggers, split checks and diagnostics, actionlint, verify hosted runs separately|
|I02|§8|P/D dependencies|4.25 issue ledger|trees, duplicates, advisories, footprints, issue/PR/release checks; report only confirmed new public defects|
|D01|§8/9|D owner|disabled demo dispatch|review licensed production bundle, hosting environment and route; keep disabled|
|F01|§9|C/P lead|no frozen artifact|guides, runbook, changelog, freeze, replay, hash and verify private offline evidence|

Predeclared: 60 Hz sustained per-surface nearest-rank p95 ≤33 ms; physical
refresh-relative checks per M3.5. Investigate >10% paired regressions and
>1% sustained comparable retention, smaller recurring leaks and any
accumulating resource. Zero stale picks, late commits, leaked mounts or
geometry uploads on camera-only frames. Inverse rigid pose error ≤1e-5
per matrix entry and ≤1e-4 mm translation. Keep every slow sample.

## Reconciliation · 2026-12-23 UTC

The private evidence includes full reports with paths, reproduction commands,
severity, negative results and limitations. A/R/G/W/P/M below mean the
architecture, renderer, geometry, Web, packaging and measurement reviews
of `f868699`, respectively. Numbers follow each report's finding order.
The owner and affected gates are those in the row referenced above.
“Fixed” applies to the reported defect; unverified portions of each gate
remain open. No incoming review constitutes release approval.

|Review IDs|Ledger|Disposition and reproduction|
|---|---|---|
|A1 R1 R2 G3|T02 T03|Fixed `fe75b98`: strict solid depth, first body wins; `just test-platform` overlap and order readback. Cosmetic edges retain separate bias.|
|R3 G4|T01|`0a68490` and `20831c4`: reject spacing above 1% of the diagonal including a flat translated axis. `winding_and_precision`, `stl_normals_and_lengths`.|
|R4 R5|C06|`fe75b98`: encode Classic on unorm, draw simulated floor as backdrop. Vulkan pixels and paired Compare captures. Additional physical image checks open.|
|A2 W2|C05|`0b66c91`: suppress stale controlled hit locally. Parent must change revision on replacement. Dedicated filtered linked-view tour open.|
|A3 R6 G5 W1|C05 C09|`0b66c91`, `20831c4`: publish geometry after draw, cancel pending frame and input on failure; idle and active real loss and fresh retry in `tests/browser.mjs`. Further failure stages open.|
|A4 R7 G7|C08|`fe75b98`, `20831c4`: `invalid_and_thin_reservations`, explicit alert, hidden target release. Count remains the host's responsibility; driver memory open.|
|A5 G1 G2 G8|T01|`0a68490`: f64 validation and normal reconstruction, fallible streams, bounded diagnostic copies, wrapping synthetic IDs. Baseline negative control and five regression tests. Wire remains trusted; encoded size does not bound decoded allocations.|
|A6 R9 G6|T02|`0a68490`, `20831c4`: shared near-inclusive, far-exclusive rule; `fixed_camera_clips_packet_rays` and seeded plane oracle.|
|R8|T03 L04|`b9f8a44`: bucket on lengths and sample IDs, always compare content, preflight missed payloads. Collision and eviction tests pass. Same-bucket adversarial comparisons and allocator overhead remain open.|
|R10 M1|C08|`fe75b98`: retain pending counters over pipeline recreation; verify sample transitions and cumulative counts on more devices.|
|W3 W5 W6|C04 C05|`0b66c91`: slop, modifier checks, unlocked wheel handling and current callback lookup. Right/Shift clicks and keys in browser tour; delegated listener behavior and exhaustive callback swaps open.|
|W4|C01 C04 H02|`0b66c91`, `6b05961`: focusable canvas, keys and names, selector and numeric alternatives. Keyboard parity, assistive tech, non-color cues and attended evidence remain open.|
|A7 P1|P01 P05|`12cefd5`, `69d2364`, `cb68254`: remove reference from release manifests, no package patches. `just package`, `just rehearse`; `demo/reference` and three-d stay unpublished.|
|P2|P03|Blocked: matching source notices alone cannot grant inherited rights. `just notices` collects direct evidence for manual review.|
|P3 P5|P04|`cffa7e9`: copy toolchain into path client, independent powerset checks and default docs. Hosted docs.rs and unconstrained fresh resolution on every compiler still open.|
|P4 P6|I01 C08|Pixel ceiling corrected. CI version checks and local actionlint are partial: verify actual runner tool selection, Binaryen 133 and hosted logs.|
|M2 M4|B01|`0b66c91`: reset on new gesture after idle, isolate selection samples before orbit, even median and raw values. Interactive idle boundary open.|
|M3 M5 M6 M7 M8|B01 B02 L01–06|Open. `cffa7e9`, `f3137b8`, `cb68254` add demand streams, workload controls, shared/unique probe and replay checks. Preserve prior baselines. Do not equate synthetic demand, CPU submissions, presentation, or JS heap and WASM live allocations.|

Architecture follow-ups: facade re-exports `Targets` (`3356631`).
Native styling extensions and stable literal construction policy remain
open before stabilization. A facade-only change cannot preserve Rust type
identity. The disposable substitution must change core, renderer and
facade together. `just viewport-parity` checks six identical source modules
and ten reviewed diffs. The core has extra constructors and codec feature
guards; Studio retains its fixture test. Core render owns shared stream
preparation, style and counters in the copy; Studio keeps these private to
view-wgpu. Backend checks, imports, prelude, test paths and historical
comments account for remaining module differences. The reference renderer
and demo are independent additions. See `module.diff` in private evidence.

## First freeze `eae2cd1`

Independent code review requested changes. Independent installation passed
the clean sibling wasm check and registry resolution; distribution held.
The stress reviewer reproduced all five heap alerts and held qualification.

|ID|Owner / gate|Action and status|
|---|---|---|
|FC1,7|Core T01/T02|`20831c4`: propagate failed single-scene construction in Lab and packet replacement, check packet precision, exclusive far. Regressions include far-translated STL and fixed-frustum boundary.|
|FC2|Web C04|`20831c4`: compute pinch centroid/span from a common starting pose. Actual device and reversed-order replay outstanding.|
|FC3,6|Web C09|`20831c4`: drop hidden depth, MSAA and shadow targets; reduce surface to 1×1. Refuse unmonitorable WebGPU contexts explicitly. Hide/reveal and masked configuration cases in `cb68254`.|
|FC4,5|Host C02/C05|`20831c4`: preserve undo when poses match. Stack distinct dimension targets and leaders; verify focus on current applied root box. Studio attended replay open.|
|FI1,3|Rights P02/P03|Hold. Package README now includes both dependencies; verified canonical links and permission still missing.|
|FI2,4,5|Packaging P04/P05|`cb68254` separates the default-only triangle lock from the linked app with STL and glam. Preserve independent byte comparison and fresh unconstrained sibling check.|
|FE1,2,3|QA L01–05|`cb68254` bounds the otherwise growing benchmark timestamp array and records its length. Earlier traces remain diagnostic. JS attribution and controls still open.|
|FE4,5,6,7|QA B01/B02 L01–06|`cb68254` adds trace identity, schema, watchdog, total and phase validation, canvas visibility transitions and rate checks. Presentation, terminal event identity, full workload matrix and negative controls remain gates.|

## Subsequent independent reviews · 23 December 2026

`2` = `5cf4ce8`, `3` = `962e35d`, `4` = `f5f7d8c`, `5` = `d8110d4`,
`6` = `babd612`. C, I and E here identify the code, clean installation
and stress/evidence reports respectively. For example `3C1` means finding
1 in `reviews/code-962e35d.md`. The reports retain their original severities,
scope and reproduction details. Each review used separate scratch space.
The code and stress reviewers reviewed collection and synthetic controls
before the final timed runs. Their holds remain in force.

|IDs|Owner / gate|Disposition and verification|
|---|---|---|
|2C1,2|Input C04, host C02|`fc0c616`: floor both pinch spans at one CSS pixel. Separate wheel scrolling from canvas zoom and remove leaders when the list overflows. `dimensions646.mjs` waits for the submitted size (`a93e3bf`); the initial synchronous CSS assertion raced rendering.|
|2C3,4; 2E3–6|QA B01/L01–05|`962e35d`: demand baselines and cumulative counters, ten batches of loss, elapsed hour and idle comparisons. Replaced the development smoke identity. Subsequent synthetic controls found additional holes below.|
|2C5,6|Web C05/C09|`fc0c616`: document connected WebGPU monitoring requirements, exercise locked Begin. Physical loss and callback replacement during capture remain open.|
|2I2–5; 3I2–4|Packaging P04/P05|Offline installs passed. `962e35d` checks archive bytes and consumer checksums; `31f56f0` requires Cargo to name the absent facade exactly. Source cache, environment and registry freshness limitations remain.|
|3C1|Web C05|High. `31f56f0` cancels a placement if the canvas origin changes. Reproduce in the browser tour by shifting the captured Z handle's parent 30 CSS px before release. Pivot must remain unchanged.|
|3C2; 4C3|Input C04|`31f56f0`, `f5f7d8c`: second contacts on SVG handles use the canvas capture path. `touch646.mjs` covers canvas, translation and rotation handles, independent finger motion and cancellation. Two contacts still reported after reducing the move list; physical lift order remains OPEN.|
|3C3; 3E3|QA B01|High. `31f56f0` preserves child failures in aggregate exit and hashes the reference and native examples. Stub timeout 124 produces exit 1 even with a valid trace.|
|3C4; 3E4,5; 4C2; 4E4,5|QA B01/L05|`31f56f0`, `d8110d4`: bound first response and stall schedule, reconcile context and upload deltas and check backing, embedder and terminal growth. `babd612` verifies initial uploads, strictly increasing timestamps and terminal draws. See `logs/r6-negatives` and `synthetic/results.txt`.|
|4C1; 5C1|Web C05/T02|`d8110d4` requires the same rendered camera and canvas origin on release. `babd612` rejects selection if the live press size differs from the frame. Browser regressions translate after pressing and restore scale after a scaled press. Separate callback-count and camera-change controls remain open.|
|4I1–3; 5I; 6I1–3|Packaging P05|PASS for local archive inspection and fresh-lock wasm type checks. Final reviewer matched 35 originals, 41 total members, no extra experimental dependency. Reviewer used local patches for a supplementary unpacked client. Our separate `just rehearse` exercised actual version-only resolution and renders without patches.|
|5C2; 5E3,4,6|QA B01/L01–05|`babd612`: schema 4 checks sentinels, activity, types, first-batch and completion changes, terminal idle, 27 initial buffer calls, per-wheel setup/submission bounds. Holds include possible warmup.|
|5C3; 6C3|Demo C02/D01|`babd612` removes the idle hover callback when tools are closed. **OPEN low:** with tools open hover a face, keep the pointer still and Shift+Arrow away. A previous hover may remain until pointer motion. Clear or recompute on camera change, add stationary-pointer and reopen checks before demo approval. Studio has no hover subscriber.|
|6C1,2; 6E3,4|QA B01/L03/L05|High retention risk. `c54e3e5` adds mandatory parent checks for all three churn views, first idle, first churn, whole-run growth, spikes, activity fraction and implausible batches. `logs/r6-supplement` reproduces both clean cases and flags all eleven mutations, including 1/60 secondary responses. The isolated checker alone still accepts these; integrate checks and rerun before independent qualification. Moving windows include restoration submissions.|
|2E1,2,7; 3E1,2,6; 4E1–3,6,7; 5E1,2,5,7; 6E1,2,5|QA R01/B02/H01|Supervised collection only. Preserve revision, SHA-256, ordered statuses, actual adapter and sample counts. Compiler, runtime and manual checks complement reviewer scope. Browser flags do not prove a software adapter. Physical presentation and retained object ownership cannot be inferred.|

Six baseline reports plus six successive sets of three are retained. The
final three independently inspected the frozen revision. `cba1b86` is a
separate post-freeze demo and browser test change. It retains all three
shipping packages unchanged. It does not inherit viewer qualification.
Changing the component invalidates the current freeze and requires new
installation, code and evidence reviews.

## Post-freeze demo follow-up

`7` = `cba1b86`, project tree `1f3de3db9bc61648650c62e4cd3380ee4bf89f93`.
Use `reviews/{code,install}-cba1b86.md` for the two independent inspections.

|IDs|Owner / gate|Disposition and verification|
|---|---|---|
|7C1,2|Demo L07/C02|Static callback change accepted. The one-shot synthetic move can race a frame, and the empty-label assertion after toggling cannot prove that the callback still works. Parent `hover646.mjs` requires fresh hits after toggling and placement/undo, with retries only for setup. Run on both viewers.|
|7C3|Demo C02|OPEN low. A stationary label can outlive a change of canvas size. Resize and repick control in `hover646.mjs`. Check real pointer hit targets and rendered state before demo clearance.|
|7I1|Integration P05|Medium. The old linked executable lacks the hover change. Rebuild the version-only consumer with the follow-up demo source and run the new browser test, comparing both regenerated locks.|
|7I2–4|Packaging P05|PASS for reuse of archive bytes. Independent inspection matched all 35 original files and normalized metadata, 379 registry records per consumer and all embedded locks. Both demo source and test driver stay outside the crates. The reviewer did not rebuild the consumers.|

## Independent serial evidence review

`Q` = `reviews/serial-babd612.md`. The reviewer replayed the frozen
checker in memory and independently examined the real serial traces.

|IDs|Owner / gate|Disposition and verification|
|---|---|---|
|Q1|Demo L07|High. Both GC policies show the same 27 placement increases, first at 600. Compare the follow-up with and without draw instrumentation and check a repeated plateau.|
|Q2,3|QA L01/L02/L05|High. Forced growth flags remain. Natural collection fails at the initial document count. Independent reconciliation confirmed all batch totals. Separate fresh navigation, reload and document detachments. Instrument live owners and tool visibility before clearing either result.|
|Q4|Lifecycle L03/L05|High. Full duration and measured activity, embedder +6.099%. `visibility646.mjs` separates the restore and keyboard actions. Repeat at matching cadence and compare retained owners.|
|Q5|QA L03|Medium. Reproduced 6E4 on real timestamps with 59 of 60 front submissions removed per churn window. Require both the frozen and parent checks; bring per-view checks into the independent suite at next freeze.|
|Q6|Performance B01/B02|Medium. 60 Hz main-surface wheel CPU proxy passes. Camera delivery acknowledgments, physical presentation and long large-grid samples remain open.|
|Q7|Release F01|Verified serial evidence: 81 tracked files, 12 assets, 18 terminal statuses, 660 rows, five digests and three native runs each for scale and occlusion. Accept the measured outcomes, including the three failed checks.|

## Standalone regression fixes

`8` = `c86917e`. Three static reviews preceded runtime tests. The queued
build and replay for that revision were cancelled before startup (143)
to include the second round of fixes in `9` = `6f57a9c`. No measurements
are attributed to the intermediate viewer. The Python rechecks in both
rounds use the historical `babd612` data.

|IDs|Owner / gate|Disposition and verification|
|---|---|---|
|8C1,4|Demo C02|`0fc5094` reserves fixed space for hover text and asserts stable canvas position. Reacquire from the smaller canvas image before restoring full width.|
|8C2|Input C04|Separate the two synthetic DOM `pointerup` orders from CDP cancellation. Check IDs and axis direction changes. Native individual finger lifts still require physical testing.|
|8C3,5|Demo C05/L07|`0fc5094` moves the pivot before a resize or device loss. Require rollback, unlock and preserved undo. The 5,000-operation test covers placement alternation. End-of-run callback liveness on every view remains unproven.|
|8I1–3|Packaging P05|All 82 exported files inspected and package contents unchanged. Refresh the linked client, both browser tours and the new single-navigation smoke on revision 9.|
|8E1|QA L05|High. `4aa1d67` separates restore samples and the two idle cohorts. `test_comparable_growth` checks isolated +20,000-byte restore steps, >1% post-churn drift and sub-1% recurring growth.|
|8E2|QA L03|High. `4aa1d67` requires 60 cycles, caps credited time, records maximum timer gap, final action and drain, and flags camera deficits. `test_cadence` rejects the stretched 122-window fixture, a delayed drain and missing camera submissions.|
|8E3|Performance B01/B02|`4aa1d67` counts only active intervals, excludes deliberate delay and drain, checks capture and unrounded orbit p95. `test_pauses_and_drain_are_not_active` exercises 299/300 boundaries.|
|8E4,5|QA L01/L03|`174742c` catches deficient linked views and continues after document alerts. `4aa1d67` binds navigation to `QUALIFY_RELOAD` when specified. Run both fresh and reload natural controls and keep both outcomes.|

### Later independent reviews and follow-up checks

`9` = `6f57a9c` (three reviews, static and simulated). Its build, browser,
touch and timing jobs were removed from the queue before startup (143).
`10` = `b0baae7` (viewer tree `41ab76716c1626b1161055230e46f762bf22c10f`).
`11` = `2447700` (tree `fb6d6574156e003c73873347f02f0644989928ab`).
Only the release guide and Python test files differ between 10 and 11.
Package and lock identities remain unchanged. The reports in `reviews/`
are named by subject and abbreviated revision.

|IDs|Owner / gate|Disposition and verification|
|---|---|---|
|9C1–3|Demo C02/C04|`b0baae7` scopes camera, resize, leave and loss invalidation by view. The tour compares an initial pick to hover, changes the two secondary cameras, checks Home against the original axes, loses Orbit with a stationary hit and reacquires after retry and global remount.|
|9E1|QA L05|High. `9adeeb8` checks first-sample steps and monotone staircase growth. The 2M → 3M step and +300 every second sample now hold. See 10E4 for nonmonotone cases.|
|9E2–4|QA B01/L03|`9adeeb8` requires both endpoints inside each stall segment, records every linked increment and checks possible action counts. The 299/300 interval control, compensating 0/2 toggles and impossible 300-action summary now fail as appropriate.|
|9I1,2|Packaging P04/P05|`f6c2813` copies the toolchain pin, compares verbose compiler and Cargo versions across directories, requires complete source lists and matches each sibling checksum. All 41 archive entries passed. Removing the triangle example or changing the core checksum in a disposable facade archive was rejected.|
|10C1,2|Input C02/C04|Low, open. A move over background while a draw is pending can skip a callback. A DPR-only resize can slightly change the rounded backing aspect with no CSS change. Test each with a stationary pointer; clear or recompute any stale hit.|
|10C3|QA T04|Low, open. Acquire on Top and Front too. Verify survival through another view's leave, resize, loss, retry and Home; require invalidation on the source view.|
|10E1,2|QA B01|High. `a7a9a01` rejects non-increasing input timestamps and checks service on each side of the stall. `test_stall_service` covers duplicate event times and 160 ms missing service before and after the gap.|
|10E3,4|QA L03/L05|`a7a9a01` cross-checks the final action against count and maximum gap. Ordered-pair trends and two-sample rebound checks flag the noisy +300 staircase with an 8-byte dip and the 2M → 1M → 1.5M control in all three cohorts. Diagnostic flags require attribution.|
|10I1–3|Packaging P04/P05|`2447700` checks the intended Rust version, retained archives and staged index. Optimized Python now exits before checks. Direct Nix Rust 1.100.1 with a 1.97.0 rustup override failed the new version check. Always bind the archive directory and exact target when repeating an install.|
|10 hour|QA L03/L05|The `b0baae7` hour fixed the missing linked updates: all 3,600 increments were `[1,1,1]`, with no idle draw. Memory HOLD: 57/59 post-churn idle increases; all 59 measured restore boundaries increased. Compare aggregate owners, GL calls and weak wrapper counts.|
|10 reload|QA L01/L02/L05|19,100 operations after reload, matching submission and buffer totals. Extra documents occurred early on both navigation paths. `logs/r25-r10-recheck-*` retains the six rechecks with original revision and bundle. Keep natural and forced memory alerts open.|
|10 owners|Memory L05|Both 24-row censuses complete. Restore layout history matched the 912-byte median and plateaued at 68,400 shallow bytes. Verify with stationary text, inspect the fourth context after remount and preserve the separate JS and driver gates.|
|10 linked|Input C02/C04|`ab1da71` reproduced stale hover during a pending draw; the DPR stage timed out waiting for a new width. Preserve this failure separately from the later linked probes.|
|11 replay|Packaging P04/P05|`2447700` passed offline install and interruption controls against retained `babd612` packages. Both clients' locks matched. See `logs/r11-verified-clients`; repeat on current packages.|
|S02a|Studio performance|`a1d03a7` checks six alternating pairs. No width p95 crossed +10%. Three device-edit p95s and four device residual p95s crossed +10%; see decision. Open: instrument handoff and submission separately. Gesture checks passed both orders.|
|L06a|Studio memory|Both 1,500-cycle runs completed, 16 checkpoints each. Worker/allocator counts and geometry stable. Keep preview embedder +3.49% and both recurring JS trends on HOLD pending attribution.|
|7I1,7C1–3 repeat|Packaging and demo|`cba1b86` clean triangle and linked WebGL2 tours passed with both earlier locks and exact staged archives. Separate controls in `logs/r6-hover` and `logs/r7-hover` confirm the keyboard and move change and reproduce stale hover on resize, addressed in `7bcebe2`.|

### Hover, retention and Studio review follow-ups

`12` = `ff6bd4a` (checker only). `13` = `2d4eef3` (source review only;
queued runners stopped before starting, status 143). `14` = `ab961aa`
(project `b604c82e2c2862961f68cb628d6199a5b7efddab`). `15` = `074da69`
(project `a3cd387629296d93d3f791a1d57aeba19a4a4f70`). Both 14 and 15
use crate tree `3c2a66d4e59aac9b9a0a2070fd1e6083eedaa827`.
Only `tests/trace.py` and `tests/trace_test.py` changed between them.

|IDs|Owner / gate|Disposition and verification|
|---|---|---|
|Paired 1|Studio S02/L06|Independent recomputation confirmed all six pairs and both retention controls. `6dc8141` rejects changed bounds, geometry, release, missing Front frame, traffic, producer exit, control receipt, source, assets and display count. Original summaries reproduced byte-for-byte; see `r6-pair-negatives`.|
|Paired 2|QA S02|`0f3bf6f` adds optional accepted revision and timestamp capture and retains transfer, decode, upload and submission fields. Historical gestures stored the derived release interval only. Preserve that limitation.|
|10C1–3, 11C1,2,4|Input C02/C04|`2d4eef3` clears a skipped pick and reports scale changes. `ab961aa` exercises pending solid and background moves with draw checks. Verify the old viewer fails the new checks and require independent secondary sources.|
|11C3, 11E1,2|QA L05/B01|`ff6bd4a` detects warm-up drops followed by growth and late noisy staircases. Negative row clocks fail. `8298546` rejects boolean and nonfinite clocks. See terminal reset cases below.|
|11C5|QA F01|Reviewer confirmed 10 → 11 runtime equivalence. Carry the original revision on traces. No reuse across 10 → 14.|
|13C01, CK-01–04|QA L05|High. `8298546` preserves the median check when the last collection erases a 58-step rise. Tested restore, idle after churn, stress motion, a noisy final window and invalid clocks. Historical rechecks retained the five pass/hold outcomes.|
|13C02|Packaging P05|`062e6ba` separates release14 archives and index from the original; require exact contents, source hashes and sibling checksums, and both new locks. Earlier ZIPs verified again.|
|13C03–05|Input C04|`ab961aa` adds held moves at a known solid, distinct fractional scale when starting at 1.75, and clears on successful capture. See the one-pixel test and per-view `linked646.mjs` probes.|
|14 HOV-01,02|QA T04|Static review accepted the implementation. `82c3051` adds immediate capture and release selection checks, isolated Top/Front loss and resize, and same-view reacquisition. Emulated Chromium only; WebGPU and physical display changes need their own evidence.|
|14 checker|QA L05|`074da69` checks the interval before a final drop as well. Ten-batch staircase, warm-up drop, noisy rank, flat and single-step controls exercised on cancellation, loss, mount and resize. All 18 tests passed.|

### Camera scheduling and callback delivery

`16` = `737cc35`, `17` = `5cc5be3`, `18` = `5fd64c4`, `19` = `2e7d443`,
`20` = `05d349e`, `21` = `ac82c0d`, `22` = `4908db3`, `23` = `ac64bc6`,
`24` = `7892d1d`, `25` = `a8fb34c`. Revisions 16–24 change the
shipping facade. Revision 25 retains the same project and changes only
Lab and its browser test among the ten audited host files. Superseded waiting
jobs were stopped before execution (143). Keep 14 for build and install,
15 for the checker, and 16–23 for focused controls. Revision 25 failed
the Web build. Revision 26 (`9b1f739`) fixed compilation and reproduced
stale hover after nested cancellation. Use revision 27 (`1bd0a96`)
packages, serial measurements and disposable Studio hosts for decisions.
No earlier hour, installation or pair qualifies this build.

|IDs|Owner / gate|Disposition and verification|
|---|---|---|
|15 code|QA L05|Independent checker signoff only. Both 82-file inventories verified, 48 new catches and 96 preserved synthetic controls. Interior drops can evade the heuristic. Inspect raw traces.|
|10 orbit|Performance B01|All four 720-move trials held at 33.5–33.7 ms. `737cc35` reserves a callback in the input handler. Check both orders, raw demand and actual camera response.|
|16 VP-01|Scheduling C04|Medium. Producer between linked draws. `5cc5be3` batches by camera. Alternate leaders in Compare and require both projected yaws before each next input.|
|16 VP-02|Input C04|Medium. `5cc5be3` drops the drag guard and capture before reporting selection. Trigger blur synchronously in `onselect`, then drag outside the canvas.|
|16 VP-03, QA-01; 17 CHK-01,02; 18 QA-02|QA T04|Check projected yaw on each of 12 three-move bursts and during drain. `5fd64c4` restores the screenshot check. The separate host records both `Frame.pose` sequences and indexed GL counts. Inject a missing draw count and duplicate report at step six.|
|16 QA-02,03; 17 CHK-03–05; 18 QA-01|Performance B01|`5cc5be3` records final capture, losses, upload delta, adapter, DPR and page focus. Pin headless serial runs, separate Xvfb from physical focus/presentation, verify a trusted move outside in a separate control. Synthetic direct dispatch samples capture only.|
|16 QA-04; 18 QA-03|QA L05|18 synthetic tests passed. Preserve all growth alerts including reversible tool transitions; separate within-phase and before/after comparisons.|
|17 CQ-01|Scheduling C04|Medium. `5fd64c4` drains all linked jobs before host reports. Dispatch a sibling key from the leader's first report; verify two submissions per view over two ticks.|
|17 CQ-02|Input C04|Medium. `5fd64c4` serializes nested cancellation. Blur inside Begin or Move must release immediately, send exactly one Cancel after return and suppress End.|
|18 CODE-646-01|Rendering C05|Medium. `2e7d443` invalidates before reports. With invalid scale on B, release B from A's report. Both orders must suppress selection, cancel a handle once and report error. The review file was retained after the reviewer session ended in error; no signoff attributed.|
|18 CODE-646-02|Input C04|Medium. `2e7d443` guards starts across linked mounts during delivery. Try both handles and both canvases after a nested blur; verify fresh input afterward.|
|19 VP-UI-01|Controls C02|Low. Static review accepted the other interaction paths. `05d349e` checks the submitted screen at click time. Click the old dimension button in a loss callback and require suppression until a successful retry.|
|19 QA-01–05|QA T04|`9fa1bbf` hashes files under `snippets/`, counts empty and positive selections through physical release, covers sibling presses, captures blur boundaries and checks both GL counters at the first report. Require successful runner startup and mode-specific negative failures.|
|20 UI-01|Overlay C02|Medium. `450bb9d` keys by stable ID. Hold Width, remove it, release over Depth. Require no edit, then click Depth afresh and require ID 18.|
|20 UI-02|Input C04|Medium. `450bb9d` rebases a pinch on linked pose changes. Orbit then Home from the sibling between two-contact moves. Verify angles and incremental zoom.|
|20 UI-03|Overlay C02|Medium. `450bb9d` suppresses both passive markers below the section cut, retains transform handles and restores the markers on clearing the clip.|
|20 UI-04|Studio C05|Medium. `ac82c0d` reserves a share of the configured target budget for Prepare. Use `budget646.mjs` with 128 MiB in both layouts and check the covered, perspective and restored states.|
|20 UI-05|Demo and Studio C02|Low. `450bb9d` and `ac82c0d` supply unique accessible labels. Check Compare across presets and Studio in one and three views with and without Prepare.|
|21 VP646-AC82-01|Input C04|Low. Scoped static pass with follow-up. `4908db3` rebases on canvas dimensions too. Pan with two contacts, reduce height, then move one contact horizontally. Require unchanged vertical pan and increasing zoom.|
|22 QA-01,02|Studio QA T04|Medium coverage gap. `88a9a6f` enlarges all Design panels, requires measured pressure, compares fresh draw counts on both transitions and checks the restored allocations. Reentry source accepted.|
|22 VP646-C01|Input C04|Medium, held revision 22. `f4c7890` retains the original span at both zoom limits. Round-trip a 100 px separation through each clamp at zoom ±2.8 with and without a resize.|
|22 VP646-C02|Input C04|Medium. `f4c7890` computes zoom before pan. Double the separation and move both contacts 20 px. Require a 20 px displacement with and without a width change.|
|22 VP646-C03|Input C04|Low. `f4c7890` rejects zero width and height and drops both captures. Collapse one axis at a time and send movement before the next refresh. Check both poses and capture.|
|22 VP646-C04|Lab integration C04|Low. `ac64bc6` checks the three controlled selections against the current scene. Pick, change spacing and restore it. Require empty highlights and readout. Repeat while an independent panel's signal is unused.|
|23 code 1|Input C04|Medium. `c5914a5` keeps the original span across rotation and pan. Send a sibling orbit key at both zoom limits, with and without a resize. Require the new yaw and original zoom after returning to the starting separation.|
|23 code 2,3|Lab integration C04|Medium, low. `7892d1d` validates gauge hits even with an unmounted panel. Test invalid input, valid replacement, restart and repeated gauges. Compare Front and Top Home and Reset against initial poses.|
|23 QA-01,02|Input QA T04|Medium. `c5914a5` checks both contacts and doubled zoom before collapsing, then a fresh restored frame. `7892d1d` exercises an unmounted Top with a selection across two spacing changes.|
|23 QA-03,04|Studio QA T04|Low. The one-panel case verifies observed bytes only for Prepare; its single-sample ceiling precludes proving a two-way split from allocation size. The four-panel case exercises the cap. `c5914a5` checks clean harness files and records the separate parent revision and hashes.|
|24 VP-7892-01|Lab integration C04|Low. Scoped static pass. `a8fb34c` restores the legacy benchmark camera when the canvas handles Home. Orbit before each of Home and Reset and compare both poses with the original frame on `?bench&gauges`.|
|25 LAB-TEST-01|Lab QA C04|Low. Independent static review passed. `scripts/home646.mjs` requires zero yaw, pitch, pan and zoom independently of the observed starting pose. Operate Home on the canvas and Enter and Space on the focused Reset button in both disposable hosts. Runtime evidence pending.|
|14 DPR-01|Browser QA C02/C04|High. `ab961aa` and its registry client timed out after Chromium CDP changed DPR without notifying resolution queries. `7a9f001` requires a trusted transition at the same CSS size. Fresh GL and linked probes and the same installed viewer passed. Keep original failures; verify physical displays separately.|
|14 DPR-02|Rendering QA C06|Medium. At 1.75 the Legacy PNGs differed despite equal backing sizes. `6428f15` keeps the CDP session and aligns device pixel origins in the comparison test. At both 1.75 and 2, Legacy was byte-identical and six alternative conditions differed.|
|25 BUILD-01|Scheduler P04/C05|Blocker. `a8fb34c` fixture, Clippy and demo failed E0503, also reproduced building seven earlier controls. `9b1f739` copies the signal before borrowing. An initial two-view fixture passed. Repeat with clean targets and identify patched historical controls explicitly.|
|26 C9-01|Facade input C02|Low. Reproduced a missing hover clear on `9b1f739`: retain a hit and blur inside handle Begin. `85f8675` returns successful capture even if Cancel already detached the handle. With the same host the corrected callback sequence ended in an empty hit before pointer release.|
|26 C9-02|Scheduler QA C05|Low. Issue was missing coverage. `1bd0a96` intercepts the reserved RAF and removes both owners. On both builds the one reservation was cancelled, no reports followed and the new pair drew once per view on the next key.|
|26 C9-03|Rendering QA C06|Low. `167dcb6` waits for a submission after each preset change, checks pixels, samples and estimated target MiB and compares every right crop with earlier presets. Exact Legacy equality still required. Visual approval remains attended.|
|27 VP646-C01|Rendering QA C06|Low. Scoped static pass. At DPR 2.25 High can hit its 80 MiB share. The test assumes a full request and 4× resolve and can flag a valid constrained allocation. Limit this automated comparison to the documented test conditions; inspect actual target limits separately for constrained platforms.|
|27 BUILD-01, C9-01–03|Facade, browser QA P04/C02/C05/C06|Closed for the tested configurations on `1bd0a96`. Clean WebAssembly, linked callback host and Compare tours passed. Both deliberate callback corruptions failed at step six. Four older-viewer controls reproduced the expected pose or capture failures. Keep physical displays open.|
|27 P05|Packaging|Clean export, pinned compiler, dry runs and local registry passed. 83 source files, three package archives and two 380-entry locks verified. A separate clean-client review and distribution gates still apply.|
|27 P04|Toolchain|Both pinned and minimum Rust passed the same locked 32-case feature matrix, tests, docs and Web builds. Keep fresh locks and hosted evidence separate.|
|27 VP646-C01 control|Rendering QA C06/C08|Closed for the emulated constrained fixture. `density646.mjs` checked backing dimensions, reports and repeated High at 2.25 and 3. Both kept 4× resolve below 80 MiB. Keep physical visual review open.|
|27 HEAD-01|Browser QA C02/B01|Medium. Xvfb reported 1.750000037252903 instead of 1.75 after the wgpu orbit. Preserve tour exit 1. Recheck with the exact frozen driver at 96 dpi and explicit device scale 1.|
|27 FX-01|Browser QA C04|Firefox smoke exited zero with a script timeout warning. Check actual draw and axes changes over repeated ArrowRight/Home input before browser shutdown.|
|27 HISTORY-01|Memory L05|Both versions reproduced buffered layout shifts capped at 150. Holding the footer fixed removed the shifts. A fourth native WebGL context survived the drain after replacement; its identity changed across checkpoints. Investigate disconnected canvases and driver storage separately.|
|27 ORBIT-01|Rendering QA B01|Closed for headless submission pacing. `orbit646.py` verified both orders, 717 active intervals each, p95 16.8–16.9 ms, 18 rejected mutations. Physical presentation remains open.|
|27 STRESS-01|Memory L05|Forced and natural producers completed 19,100 operations each. Both checks held. Investigate cancellation and mount growth, motion backing, recurring smaller increases and six natural checkpoints with extra documents. Keep isolated collector results separate.|
|27 NOTICE-01|Rights P03|`rights646.py` links 54 missing records to scope and provenance. 27 have a repository text, 15 only a dirty package's base revision and 12 no text. Review the [breakdown](decision.md#distribution-review), grants and final artifacts.|
|27 STRESS-02|Memory L05|The third 19,100-operation control completed with the same draw and upload counts. The reload checker held five additional-document samples and motion growth. Preserve natural and collected results independently.|
|27 HOUR-01|Memory L05, QA B01|All 60 restores, 27,079 camera updates, 3,600 linked changes and 120 idle windows met draw expectations. Embedder growth 6.105–6.273% remains on hold. Check restore deltas against independent layout, wrapper and driver evidence.|
|27E-01|Memory L01/L02/L05|High. Independent review confirmed all four memory holds. Compare nonzero five-sample medians as well as the three-sample summaries. Track detached nodes, timing classes, code, JS and backing after collection past 200 mount/cancel cycles.|
|27E-02|Memory L01/L05|High. Four native contexts survive the drain. Identify disconnected node slots, replacement age, context loss and teardown. Keep driver reclamation separate.|
|27E-03|Memory L03/L05|High. Restore boundaries rose 59/59 times. `endurance646.py` generates separate 100-cycle ordinary and reserved-space controls to test for saturation after 75 cycles. Preserve the unchanged 60-cycle outcome.|
|27E-04|QA T04|Medium. Adding 10,000 front draws at motion setup or doubling the first motion batch could evade the frozen checker. `14405ea` enforces exact counters at setup, each batch and completion in the parent evidence verifier. Both smoke runs and all five longer traces reconciled; 14 mutations rejected. The frozen standalone checker alone remains insufficient. Individual resize follow-up attribution stays open.|
|27E-05|Browser QA B01/B02|Medium. 60 Hz headless cadence passed. First orbit offset 33.5–34.2 ms, 208 gaps above 40 ms at 30 Hz, and 450 groups for 900 inputs at 120 Hz require separate service and presentation review. Keep HEAD-01 and physical display tests distinct.|
|27E-06|Evidence F01|Medium. The original `1bd0a96` parent verifier stopped at r26. Later parent checks cover r27; `14405ea` pins the serial receipt, including reload, both orbit orders, statuses, collectors, inputs and controls. Seven receipt mutations changed the digest. Require final archive verification after Studio and independent installation.|
