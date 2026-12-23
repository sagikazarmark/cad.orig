# M6.46 · Dioxus Viewport · 23 December 2026

> **Archived evaluation.** The decisions below concern the local candidate.
> See [Studio's published dependencies and measurements](../viewport.md) for
> the later migration. Reproduce the original tests in a [historical checkout](../viewport.md#historical-checkouts).

|Decision|Verdict|What changes it|
|---|---|---|
|Independent component|**HOLD qualification**. Local evaluation with synthetic data is supported.|Resolve input and retention findings, finish the workload and physical matrix, rerun against one unchanged tree and obtain independent acceptance.|
|Registry publication|**HOLD**|Clear component, rights, notices, review of locked and fresh dependencies, names, account controls, canonical URLs, CI and documentation. Require separate authority to publish.|
|Studio migration|**HOLD**|Keep existing dependency paths. Clear component and host performance, retention, recovery, native export and compatibility gates. Review and approve a separate migration.|
|Public demo|**HOLD**|Clear component and distribution rights, hover correctness, accessibility, actual platform and production artifact review. Confirm environment, route, rollback and separate deployment approval.|

Original candidate `babd612654e7a486003a76d2c54c92f617941ca1`, project tree
`5926162519a9563a9a977fe3e86e67739e2ed58d`. Baseline `f868699`.
See [post-freeze work](#post-freeze-fixes-and-matched-controls) for the
viewer and checker revisions. Current candidate:
`1bd0a963286da67bb9b18b9eebfc40f5e483b0e6`, project tree
`aaa7e75499ac0125dc935e4a1b60276c300f1c2e`, crate tree
`ddeb08b67f8f90af8bf71b887ce14a6784961bfd`. The private packages are
in `out/m6.46-1bd0a96/`. The results below retain their original scope.
The [ledger](ledger.md) records owners, reproducible findings and remaining
gates. The [runbook](runbook.md) distinguishes collection from acceptance.
The [manual acceptance checklist](acceptance.md) separates physical
observations and owner decisions from local automation.
The consumer README and release rehearsal (`RELEASE.md`) lived in
`projects/dioxus-viewport`. All work was local. No extraction, upstream filing,
publication, tag, deployment, or change of Studio's dependency paths.

## Separate repository feasibility

The 83-file standalone tree is technically suitable for an owner-approved
private evaluation in a separate repository. The tests used isolated
source exports and local registry clients. No repository was created and
there is no verified Git dependency URL or release tag. Keep access within
the authorized group; a private repository does not establish redistribution
rights. Preserve the parent and its current dependency paths.

The retained packages declare `0.1.0`. A Cargo prerelease such as
`0.1.0-rc.1` requires updating the workspace version, sibling requirements
and affected locks and fixtures, then regenerating and rechecking the
packages and clients. The present checksums apply only to the existing
bytes. For a future Git consumer, use the new repository's full commit ID,
confirm one source for the three crates and repeat the clean-client tests.

## Corrected candidate · `1bd0a96`

The clean build and install ran from 06:56:37 to 07:09:23 UTC.
All 19 positive stages passed. Six controls failed at the intended
condition: missing and duplicate callbacks at step six, two earlier
backends with the wrong yaw, a split linked camera on step one and
hover retained at capture. This explains the overall nonzero status.
The checkout disk filled while the terminal was saving output. The
separate run receipts, all stage logs and binaries were on the RAM
filesystem. Source and asset checks passed again after installation.

* Rust 1.100.1 passed formatting, Clippy, native tests, docs, all 32
  feature/target combinations including expected diagnostics, examples,
  builds and dependency boundaries. The checker passed 18 tests. Two
  explicit Vulkan tests passed on NVIDIA RTX 3060, driver 595.112.07.
  At overlap the front selection produced 16,748 orange pixels and
  the rear selection zero.
* Chromium 157.0.8103.78 passed WebGL2 on NVIDIA via ANGLE, software
  WebGPU on Google SwiftShader, the experimental three-d tour, DPR 1.75
  and 2, all nine touch-routing cases, linked controls, hover and smoke.
  The full two-view test passed both leader orders, synchronous blur
  and final-owner cancellation. The seven Compare presets met the
  submission, target and crop checks in these tours. A blank attended
  card was rejected. Physical presentation remains unverified.
* Release WASM: 2,566,659 bytes, 970,670 gzip, SHA-256
  `51dbfbb98d68e82048f3c661bc06538d9e2102d562ac8c3f849921dcb37c779c`.
  Automated bundle identity:
  `aa70fabb35be0ac4227c1c5ca4f72c30a18447b2f1617b668e7a50ccf93fb45b`.
  Attended manifest:
  `558fd97e8f921a457e16cf1f0377e8786cf91c8c1617cb95c1bd59707f6ee184`.
* The private facade `dioxus-viewport-0.1.0.crate` is 52,005 bytes,
  SHA-256 `ec5adb7d38c22cdb29a146f92b31cf6d748094e136de919a02acf143cf269af6`.
  Core and wgpu are byte-identical to the two originals listed below.
  All three dry runs aborted before upload. The local-registry rehearsal
  rejected the missing facade, rechecked the old lock, then resolved,
  built, rendered and reloaded the default triangle and linked viewer
  from version-only dependencies. Both 380-entry locks matched the
  originals after changing only the facade checksum. The archive, staged
  index and retained bytes matched. Verify with `sha256sum -c packages.sha256`
  from the private output directory. Public publication remains blocked.

Rust 1.97.0 also passed `just test-features test doc build-wasm`.
The 32 invocations and the test counts matched the pinned run. They
include three required missing-backend diagnostics on WebAssembly:
renderer without a backend, bare facade, and facade with STL alone.
All four compiler and standard library downloads matched the pinned
distribution manifest. See `logs/r27-{msrv-tools,97,compiler-comparison}`.

### Distribution review

The locked release demo contains HTML, generated JS and WASM. The script
and WASM references are root-relative. Serving under a path prefix requires
separate routing review. The local Cargo trees for `wasm32-unknown-unknown`
matched with and without the explicit `web` feature. The 153 normal and
build package/version pairs had no matches in the retained 17-alert
snapshot. This check covers neither current advisory updates nor npm, CI
and other tooling. The tree is an input inventory; linking and generated
code require artifact review.

|Subset of 392 locked records|Records|Missing top-level text|Repository root text|Dirty package, base text only|No root text located|
|---|---:|---:|---:|---:|---:|
|Normal, excluding procedural macros|112|28|14|9|5|
|Additional normal dependencies|37|7|3|2|2|
|Additional build dependencies|4|1|1|0|0|
|Outside demo build|239|18|9|4|5|

Read-only inspection of 21 public repository revisions found 22 candidate
files (13 distinct, three additional to the 233 existing texts). The private
supplement ties them to locked crate hashes and Git blob IDs. Fifteen
Dioxus records flag uncommitted changes in the published crate metadata;
the base revision alone cannot identify the changes. No license grant is
inferred from finding a file. Of 12 records without a located root text,
seven occur in the demo build: local `demo`, `hexf-parse`, both
`sledgehammer_bindgen` crates, `sledgehammer_utils`, `warnings` and
`warnings-macro`. The others are `reference-host`, `content_disposition`,
`malloc_buf` and two `r-efi` versions. Review declarations, applicable
copyright notices, generated code and redistribution obligations separately.
See `logs/r27-rights.json` and `notices/supplement/` in private evidence.

### Sustained interaction and stress

On `1bd0a96`, both headless WebGL orders passed. The earlier `b0baae7`
result (360 submissions for 720 moves, active p95 33.5–33.7 ms) remains
in the historical record. Each new tour had 720 moves, 719 submissions,
717 active intervals and 718 gaps with one input. All four had capture,
focus, visibility, the same adapter, zero losses and zero geometry uploads
during motion. The orbit audit rejected 18 altered records. These are GL
submission intervals. A hardware presentation trace is still required.

|Order|wgpu active p95 / max (ms)|three-d active p95 / max (ms)|
|---|---:|---:|
|three-d then wgpu|16.9 / 18.4|16.8 / 20.5|
|wgpu then three-d|16.8 / 17.6|16.8 / 17.4|

Wheel input at 30, 60, 120 Hz, irregular cadence and with an injected
stall produced 498/497/448/468/495 active intervals, p95
50.0/17.2/16.8/28.8/17.3 ms. At 120 Hz, 900 inputs yielded 450
submissions. The deliberate gap was 266.6 ms and excluded from active
quantiles. The 60 Hz case met the 33 ms limit.

The two fresh-page stress producers completed 19,100 operations each,
198 rows each. Forced/natural durations were 447.275/447.423 seconds.
Both recorded 17,122/7,022/7,022 submissions, 3,133 context creations
and 28,197 buffer calls. WASM capacity grew from 2,162,688 to 2,490,368
bytes during cancellation setup and then held. **Both memory checks
returned HOLD.** Comparing the first three nonzero checkpoints to the
last three within each phase (medians):

|Phase|Forced JS|Forced embedder|Natural JS|Natural embedder|
|---|---:|---:|---:|---:|
|Cancel|+1.222%|+28.353%|−34.452%|−92.467%|
|Loss|+0.746%|+0.005%|+0.670%|+4.833%|
|Mount|+1.939%|−0.292%|+1.321%|+117.770%|
|Resize|+0.055%|−0.055%|−4.370%|−37.865%|
|Placement|+0.318%|0%|−6.889%|−42.787%|
|Motion|+0.547%|−0.395%|−5.106%|−35.545%|

Forced motion backing storage increased 1.025%. Natural collection had
four documents through cancellation 400 (six checkpoints), then one.
Nodes/listeners peaked at 13,626/13,390 and ended at 629/58. Forced
collection ended at 602/58. Natural collection timing varies; retain
the intermediate peaks and recurring small increases for owner review.
In the separate 5,000-operation placement control, collected WASM stayed
at 2,228,224 bytes, 597 nodes and 57 listeners. JS grew from 3,277,868
to 3,358,152 bytes (+2.45%); from operation 500 it grew by 3,912 bytes.

The natural reload control completed another 19,100 operations in
447.449 seconds, with identical draw, creation and upload totals. Five
checkpoints through cancellation 300 reported six documents, the
following 193 one. The final row had 681 nodes and 45 listeners.
Motion medians rose 13.847% for JS, 115.709% for embedder memory and
198.419% for backing storage. The fresh natural run decreased across
the same phase. The reload checker returned **HOLD**. Keep the two
navigation policies separate; the figures include uncollected allocations.

The hour run completed 60 cycles in 3,614.271 seconds (99.605% scheduled
window coverage, 242 rows). All 60 restores and 3,600 edge toggles
produced one submission per surface. All 27,079 camera changes drew
on the main surface only. No submissions occurred in the 120 idle windows.
The three views finished at 30,741/3,662/3,662 submissions. There were
three contexts, 27 buffer calls, one document and 58 listeners at the end.
WASM capacity rose once, from 2,162,688 to 2,228,224 bytes in window 3.

|First vs last five medians|JS|Embedder|Backing|
|---|---:|---:|---:|
|After restore|−0.501%|+6.105%|−0.066%|
|Idle after motion|−0.559%|+6.273%|−0.103%|
|Idle after toggles|−0.559%|+6.185%|−0.068%|

Embedder memory rose at all 59 measured restore boundaries, median
+2,256 bytes. Motion then changed it by a median −1,344 bytes. Of 120
idle windows, 119 had no change and one decreased. The median change
between successive post-toggle idle samples was +912 bytes. The separate
layout probe below supports a browser-history contribution. The hour
series alone does not establish a plateau. **Memory remains on HOLD.**
Fifteen of the 18 serial stages passed; only the forced, natural and hour
memory checks returned 1. The reload control ran separately. All five
serial trace hashes, 12 input hashes and eight collector hashes matched.

The independent review `reviews/serial-1bd0a96.md` reproduced all four
retention holds and verified the source, bundle and timing records. With
**five** nonzero samples per end, forced cancel embedder rose 26.751%,
mount JS 1.282% and motion backing 1.025%. The corresponding natural
reload motion JS/embedded/backing changes were +4.132/+31.768/+53.693%.
These use a wider window than the three-sample figures above. Neither
comparison establishes unbounded retention.

The reviewer found that the frozen checker allowed extra draws between
phases and within motion batches. The mandatory parent `account646.py`
supplement verified exact draw, context and buffer counts at every
checkpoint, including the additional group per view in each resize batch.
It rejected 14 alterations. These records distinguish aggregate counts;
they cannot prove which pose was displayed for each input. Two inputs
preceded each orbit's first submission (33.5–34.2 ms). At 30 Hz, 208
submission intervals exceeded 40 ms. At 120 Hz, 100/250/99 gaps contained
one/two/three inputs. Check startup and individual service on physical devices.

### Display and restore controls

The separate 60-cycle restore control added 53,240 embedder bytes;
29/30 two-cycle deltas were positive, median +1,824 bytes. Idle,
canvas and GL deltas were zero overall. Keys and edges ended 472 and
56 bytes lower respectively. The 200-cycle GL probe had no unmatched
deletions or growth in outstanding resource calls. The heap census
showed 3→4 native WebGL contexts and 40→87 detached entries at remount
and cancellation, stable from 20 through 200 cycles. The restore layout
classes measured 0/18,240/68,400/68,400 shallow bytes at cycles
0/20/100/200. Driver storage and retained-object ownership remain open.

The separate high-density comparison recorded five observations per emulated
scale on Chromium 157 and the NVIDIA adapter. Both High samples at each
scale used 4× resolve and the same reduced dimensions:

|DPR|High request|Actual|Target bytes of 83,886,080|
|---:|---:|---:|---:|
|2.25|1675×1506|1609×1447|83,816,028|
|3|2234×2008|1610×1447|83,868,120|

Fast stayed at the requested size in both trials. At 3, Scale only
reached the separate four-million-pixel limit at 2109×1896. AA only
fell to 1609×1447. These estimates cover configured render targets.
The controls cannot measure driver storage or physical monitor quality.

The first Xvfb wgpu orbit had 720 inputs, 719 submissions and 717 active
intervals with p95 17.5 ms. The full tour **failed** after measurement.
The trusted resolution event delivered 1.750000037252903 for a requested
1.75, failing the exact equality assertion. Initial DPR was
0.9999999767169356. The three-d tour completed (same counts, p95
17.3 ms). Firefox 160.0.1 reported three llvmpipe WebGL2 views and no
alerts. The original smoke only dispatched the key. It emitted a script
timeout warning in generated callback glue, also seen on an earlier
build. Retain the warning and check the response before closing Firefox.

In the separate layout control, both `b0baae7` and `1bd0a96` completed
four 200-cycle trials. Each restore required three new draws at the
original dimensions after all backing sizes reached 1×1. In the two
ordinary trials on `1bd0a96` the footer moved 564.78125 CSS px. Both
recorded 400 live layout shifts and 150 buffered entries, reaching the
buffered count by cycle 75. Holding space for the hidden viewer reduced
the displacement and both counts to zero. The earlier viewer showed
the same pattern.

|`1bd0a96` trial order|Collected embedder bytes, change 5→60|100→200|
|---|---:|---:|
|Ordinary|+55,880|−472|
|Reserved|+4,184|−536|
|Reserved|+4,120|+1,512|
|Ordinary|+54,856|−472|

The early difference is consistent with the earlier census of 912
shallow bytes per cycle (50,160 over 55 cycles). It supports bounded
browser layout history as a contributor. The observations come from
separate processes. Do not subtract these values from hour measurements
or clear other growth alerts on this basis.

On both viewers the three idle WebGL context identities remained stable
through 40 steps and 60 further frames. Plain replacement kept three
contexts. Remount and cancellation each showed four after one step,
and still four after 40 steps and the drain. One context matched the
initial set after the first step; none did after step two. At steps
20 and 40 none matched the previous checkpoint. For `1bd0a96` the
previously seen context at step two had a path through an object of
class `j`, an array and a canvas. The generated Dioxus interpreter has
that class name. A single shortest path in a heap snapshot does not
identify every retaining reference or show when driver memory is freed.

## What was verified on the original candidate

* **A01, R01.** Six baseline reviews and six rounds of three independent
  reviews. The frozen install review passed; code and evidence reviews
  held qualification. Generic fixes reached the original and copied trees.
  Parity checks six identical modules and ten explicit deltas. The parent
  lock SHA-256 is `bb6cb0e221c513898f458a0825507ac7abfed33c5707299de53c44784268096b`;
  locked parent metadata compared byte-for-byte before and after staging.
* **P01, P04, P05.** The baseline release graph depended on unpublished
  three-d. The comparison host now uses a separate unpublished manifest.
  There are three shipping crates. Verified the 81 exported project files,
  35 originals inside the three archives, their generated locks and normalized
  manifests. No path patch was used in the registry rehearsal. The
  interruption before the facade failed for the expected name. The old
  lock worked, then both freshly resolved clients built and rendered
  offline on Chromium. A separate path consumer rendered too. All three
  loopback `cargo publish --dry-run` calls aborted before upload. This
  exercises a limited dependency snapshot. Live availability, propagation,
  docs.rs, yanks and real registry permissions are untested.
* Tested Rust 1.97.0 and pinned 1.100.1, which also matched the stable
  distribution manifest at review. Both ran 32 isolated package/target
  feature combinations including three intentional missing-backend
  diagnostics on wasm, examples, default and all-feature docs, both demo
  checks, and native tests. Pinned checks also included formatting, Clippy,
  native and wasm builds, browser tours and packaging. Current stable was
  represented by the same version; repeat fresh resolution under each
  actual hosted toolchain and retain the generated locks. The independent
  clean client resolved 381 packages, with different transitive versions
  from the release lock. The default wasm graph has 145 distinct names.
  Duplicate families were hashbrown, rustc-hash and syn. The default core
  graph excludes Dioxus, GPU bindings and bincode. No three-d in either
  the default or all-feature shipping facade.

|Private `0.1.0` archive|Bytes|SHA-256|
|---|---:|---|
|dioxus-viewport-core|32,938|`6632b88ee4d4fa7527a946023c2de329cc7652c1ce8bcd8cda1612e03c6508d8`|
|dioxus-viewport-wgpu|33,813|`84782e29cc47a16c95bb7e7c08be1a5f7a5df7332fa391164c4a663e4135bf00`|
|dioxus-viewport|48,630|`7ce6ba6529dc4f8ba482a1e40d398bd932316d9b5da5a434316fea86f5d19540`|

## Correctness, rendering and interaction

* **T01–03.** A clean baseline failed winding, reconstructed STL normals
  and frustum clipping. The five-test regression suite passed after fixes,
  including a seeded independent plane oracle. The parent geometry suite
  passed 14 cases. Keep the 128 MiB wire format restricted to trusted
  peers. Encoded length alone cannot cap expanded allocations. Recheck
  hostile size distributions, near ties, clipping, mutable packet inputs
  and allocator failure before widening the trust boundary.
* **C06–09.** The explicit Vulkan run on NVIDIA RTX 3060, driver 595.112.07,
  passed both normally ignored tests. Coincident solids follow first-hit
  order. The 101,568-triangle control updated a 192-byte uniform instead
  of rewriting 7,312,896 shaded bytes. No performance inference from that
  concurrent test. The five cache tests exercise content equality,
  interleaving, eviction, retry and late size failure. Staging and target
  reservations are estimates. Check aggregate view counts, real GPU
  lifetime, MSAA renegotiation, collision-heavy workloads and device
  limits on each supported adapter.
* Matched 596 × 537 Chromium GL and WebGPU crops for seven Compare
  settings were byte-identical to their respective earlier corrected
  captures. Across backends the Legacy mean absolute RGB error was
  0.26744 levels (historical 60.166). Right-hand crops ranged from
  0.15969 to 0.37617. Local maximum differences reached 160. Preserve
  edge, gamma, floor, shadow and geometry-mask reviews on physical devices.
  The bounded CPU depth filter remains an experiment; it adds no renderer
  API, GPU pass or default AO.
* **C01–05, T04.** The linked viewer has 26 orientation directions, adaptive
  grid and scale, camera controls, snap, mesh dimensions, undo, isolation
  and bounded dashed context. Up to 4,096 context edges are projected
  separately from the isolated solids. The context does not enter solid
  picking, fit or export. Studio annotations focus the existing applied
  root-box inputs. The test read 10.0 mm on each axis and scrolled the
  compact list without a camera submission or revision change. An earlier
  test checked leaders before the resized frame and failed; waiting for
  the submitted size fixed the test. This covers focus and scrolling.
  Complete a real edit, invalid input, restore and undo tour with users.
* Chromium 157.0.8103.78 passed WebGL2 (ANGLE Vulkan NVIDIA), DPR 2,
  WebGPU (Google SwiftShader), and experimental three-d tours. The
  injected loss and retry checks include real browser context/device loss.
  The separate nine-case touch control covers SVG contacts and cancellation;
  its reduced move list kept two contacts active. Individual lift order,
  pen, IME, focus, reduced motion, accessibility and linked callback swaps
  remain open. Check the stale demo hover in 6C3 and the full host
  lifecycle matrix before sign-off.
* **H01/H02.** Firefox 160.0.1 on Xvfb mounted three llvmpipe WebGL2
  views and was sent an orbit key. The server logged a favicon 404 and
  Firefox warned about renderer diagnostics. This is a virtual smoke test.
  No attended participant, physical monitor, real high-DPI transition,
  hardware WebGPU presentation or Safari/Metal evidence. Use `just attended`,
  the blank card and trace checker on each device. The blank control was
  rejected. Manual review must verify focus and assistive feedback, display
  rate, missed frames, contrast and recovery, with participant consent.

## Integration boundary

**S01.** Disposable trees staged from the same commit replaced core,
renderer and facade together, including the Studio and counted-build
optimization override. The UI, worker and native dependency trees agree on
one scene type. The staged workspace reports an unused bincode dependency;
reconcile the workspace manifest during any later migration. The two
worker builds were reused after comparing worker source dependencies,
script, profile, lock and generated bytes to the matching staging trees.
Across 1,500 warm placement changes per worker, all 17 paired checkpoints
matched transferred scene SHA-256s at equal revisions. Each sampled packet
was 700,113 bytes, worker capacity 41,025,536 bytes. No warm solid rebuild
or mesh miss. Separate worker tests reject invalid fields and oversized
prototype export. The substituted Lab passed 12 configurations plus
protocol mismatch, malformed response, trap, timeout and real context
loss recovery. Native dependency inspection does not certify kernel tests,
file round trips, complete export equality or every crossover. Run the
full disposable suite before migration and discard the staged substitution
to roll back.

The separate 1,300-cancellation controls recorded 14 checkpoints per case.
At 100 → 1,000 → 1,300, plain input nodes were 111 → 1,011 → 1,011,
Studio `fill` nodes 1,415 → 2,315 → 2,315, and synthetic Studio input
nodes 1,321 → 1,315 → 1,321. Listener counts were flat at 14, 54 and 54
respectively after checkpoint 100. From 500 to 1,300 the collected JS
heaps grew 1.10%, 0.94% and 1.08% respectively. The plain input
reproduces the rising node count and plateau. This supports a browser
edit-history contribution. It does not identify every heap owner.

### Six paired Studio comparisons

The original and substituted hosts used matching Chromium 157 WebGL2
settings on the NVIDIA adapter. Each row represents 20 trials per host
per action. AB runs the original first; BA runs the substitution first.
Values are nearest-rank p95 in ms, original → substitution. The scripts
verified all 12 sets of assets, identical pick identities and build,
mesh and upload counters. Each width and device edit built one solid,
missed one mesh and made five geometry uploads.

|Pair|Width|Device|Pick release to all three submissions|
|---|---:|---:|---:|
|1 AB|58.2 → 64.0|34.6 → 37.3|14.7 → 7.6|
|2 BA|55.1 → 54.0|35.6 → 46.6|10.9 → 7.9|
|3 AB|63.9 → 67.0|37.7 → 43.9|8.2 → 8.2|
|4 BA|53.8 → 54.8|36.0 → 37.0|13.1 → 7.6|
|5 AB|61.8 → 55.2|38.7 → 46.8|11.2 → 8.4|
|6 BA|63.2 → 62.8|40.5 → 40.9|16.2 → 8.7|

**S02 remains on HOLD.** Width p95 stayed within the 10% regression
limit in every pair. The largest increase was +9.97% in pair 1.
Width worker p95 rose by 10.2% and 14.7% in pairs 1 and 3. Across the
six pairs, the median of the device p95s rose from 36.85 to 42.40 ms.
In pairs 2, 3 and 5, device p95 rose by 11.0, 6.2 and 8.1 ms. The
corresponding observations spent 6.4, 0 and 0.8 ms more on the worker;
the residual after dispatch and worker time rose by 4.6, 6.2 and
7.3 ms. In four pairs the residual's own p95 rose over 10%. Separate
packet transfer, decode, acceleration structure, upload, submission and
frame scheduling costs before assigning cause. Preserve isolated flags
for draft, move, swap, frame, fork, fork move, recover and coupon edits.
Selection median regressed in pair 6 (5.75 → 7.50 ms). Tiny per-view
submit changes also crossed 10%, including 0.3 → 0.4 ms in three
main-view p95 comparisons. Keep the 0.1 ms timer increments visible.

On pairs 1 and 2, each host recorded 80 translations and 80 rotations
per pair. All 640 gestures reported five indexed inputs and matching
bounds across the three views, with the last submissions before release.
Each surface yielded 320 within-gesture intervals per condition.
Substituted main/top/front translation p95s were 17.3/17.1/17.2 and
17.1/17.0/17.0 ms; rotation 17.0/17.0/16.9 and 17.0/16.9/17.0 ms.
Movement-to-all p95 was 5.0/4.9 ms for translation and 4.2/4.3 ms for
rotation. Release-to-acceptance p95 ranged from 41.8 to 42.2 ms.
No paired gesture flag, geometry upload during motion, warm solid build
or mesh miss. These are short held-gesture intervals; physical
presentation and sustained continuous gestures remain separate gates.

### Studio retention controls

The counted Studio build completed 20 warmups and 1,500 measured
cycles per workload. Preview took 145 s and assembly 178 s including browser setup.
The 16 checkpoints per mode show two created and live workers, zero
in-flight displays and no active job. Each run added 600 build jobs.
Preview added 1,900 display requests and assembly added 1,500. All
30 Studio stages finished with status 0. Asset and fixture digests
verified. The separate paired audit returned 1 for timing and memory
review.

|Metric|Preview|Assembly|
|---|---:|---:|
|Live UI bytes, 0 → 1,500|1,195,576 → 1,195,577|2,806,437 → 2,806,469|
|Live allocations|19,269|39,810|
|Worker / display capacity, bytes|8,781,824 / 8,781,824|13,303,808 / 12,976,128|
|Geometry entries / resident bytes|3 / 3,312|5 / 119,504|
|Documents / nodes / listeners|3 / 1,364 / 63|3 / 1,700 / 65|
|Collected JS bytes, 0 → 500 → 1,500|3,868,624 → 4,027,096 → 4,039,984|4,003,580 → 4,155,088 → 4,166,648|
|Embedder heap, median 500–700 → 1,300–1,500|4,522,256 → 4,679,944|3,833,488 → 3,773,312|

**L05/L06:** The workloads and restore checks completed. JS grew
4.43% and 4.07% from cycle zero, 0.32% and 0.28% from cycle 500.
It rose in nine and eight of the last ten intervals respectively.
Preview embedder medians rose 3.49%, peaking at 5,431,872 bytes in
cycle 1,400; assembly medians fell 1.57%. These figures require owner
analysis despite the stable live allocation counts and worker capacities.

### Frozen payloads

|Wasm payload|Raw bytes|gzip-9 bytes|
|---|---:|---:|
|Standalone viewer|2,539,896|960,673|
|Experimental reference|644,356|263,981|
|Studio original → substitution|9,807,670 → 9,808,724|3,318,622 → 3,319,941|
|Worker original → substitution|23,483,183 → 23,482,921|6,798,975 → 6,799,660|

Viewer WASM SHA-256 `c7d5ba6a2d5553416ffe045a453162054504a57a0bd9dc5b63c544d1923d6f48`.
Qualification bundle `ef10b91189eb9fb972efa39e063950373319b5d997f12bb13580db1fa1c5f6af`;
attended manifest `58a6641032970ebdd12d37cb5259048fa0718065973bb10a7288be36861640fa`.
See the runbook for both hash definitions.

## Serial results on the frozen viewer

The three **L04** native scale runs each emitted 80 ray comparisons.
At one million displayed triangles and 64 instances, shared geometry
required 218,408 index bytes and 449,237 wire bytes. Unique geometry
required 13,510,328 and 28,451,414 respectively. Median scene build
times across runs were 1.149 and 75.815 ms, median decode 1.353 and
103.387 ms, median reposition 14 and 17 µs. A single million-triangle
packet took 103.996 ms to index and 125.403 ms to decode in the shared
case. Indexed and exhaustive results agreed on the sampled rays. Index
bytes exclude temporary allocations and resident meshes.

The **C07** 320 × 320 depth experiment changed 10,994 pixels in each
paired image. Depth alone required 409,600 bytes. Median raster time
was 15.913 ms and filtering plus RGB output took 0.965 ms. Keep this
out of the shipping pipeline until matched GPU cost and halo, edge,
thin-wall and temporal stability tests support a change.

**B01/B02.** Headless Chromium WebGL2 on the NVIDIA adapter, DPR 1,
three views. Synthetic wheel input on the main surface, recorded intervals
in ms, nearest-rank p95, all samples retained. Secondary views recorded
zero submissions in these windows. The gap control delays input by 250 ms.

|Demand|Events|Submission intervals|Input p95|Submission median / p95 / max|
|---|---:|---:|---:|---:|
|30 Hz|500|499|34.2|33.3 / 50.1 / 53.0|
|60 Hz|500|498|17.3|16.7 / 17.1 / 18.8|
|120 Hz|900|449|9.9|16.7 / 16.8 / 16.9|
|Irregular|500|467|31.2|17.9 / 29.0 / 36.7|
|Gap control|500|498|17.3|16.6 / 17.2 / 267.1|

The 60 Hz CPU proxy passed the 33 ms threshold. At 120 Hz there were
450 fewer submissions than inputs. Coalescing could explain that difference;
the trace does not acknowledge individual poses. The separate large-grid comparison recorded only 44 orbit
intervals per backend. Its wgpu / reference p95 values were 33.4 / 33.5 ms;
both exceed 33 ms and are too short for sustained qualification. Selection
p95 was 14.1 / 15.3 ms (20 samples) and startup median was 123.6 / 80.6 ms
(five starts). Full HTML + JS + WASM sizes were 2,632,000 / 698,002 bytes,
gzip 984,598 / 278,435. The reference omits production features. Retain the
[historical 4.25 results](../m4.25/measurements.md) and
[6.45 holds](../m6.45/decision.md) separately.

Recomputing with both endpoints inside active demand, excluding the gap
and trailing drain, leaves 498/497/448/466/495 submission intervals in
the five rows respectively. Active p95s were 50.1/17.1/16.8/29.0/17.2 ms.

**L01/L02/L05: HOLD.** The forced-GC stress producer finished 19,100
operations in 614.296 s (198 rows). Its checker returned 1. Setup and
terminal counters were preserved; no late draws were reported.

|Phase|Operations|Submissions main / top / front|New GL contexts|Geometry buffer calls|Collected JS change¹|
|---|---:|---|---:|---:|---:|
|Delayed initialization cancellation|1,000|10 / 10 / 10|30|270|+1.62%|
|Context loss and retry|100|100 / 0 / 0|100|900|+1.02%|
|Remount|1,000|1,000 / 1,000 / 1,000|3,000|27,000|+1.91%|
|Resize and lighting|1,000|1,010 / 1,010 / 1,010|0|0|+0.58%|
|Placement and undo|5,000|5,000 / 5,000 / 5,000|0|0|+0.41%|
|Camera|10,000|10,000 / 0 / 0|0|0|+0.73%|

¹ Last three checkpoints versus first three after each phase baseline.
Cancellation settles three real contexts after each 100-operation batch.
Each resize batch added one extra submission per view. The probe does not
identify the cause. Camera backing storage rose 1.03% and cancellation
embedder heap rose 21.18% on the same median comparison. Counted JS
listeners rose from 42 to 44, then returned to 42 at the placement
baseline. Nodes rose from 382 to 598 when tools opened and ended at 600.
The driver clicks close but does not record visibility or detached nodes.

**L07 · demo owner · high.** During placement WASM capacity increased
from 2,490,368 to 4,784,128 bytes, then stayed constant during the camera
phase. Earlier diagnostic runs stayed at 2,490,368 bytes throughout.
In `babd612` the demo constructs an `EventHandler::new` for each linked
view on every render with tools open. Dioxus 0.7.10 `events.rs:484–496`
documents that these allocations live until the owner unmounts. The
follow-up `cba1b86` reuses a hook and clears stale hover on navigation.
It changes the demo and browser regression only. Both revisions have
the identical crate tree `a9769d0557fdc029200d8b95cce0b05dc5e378a0`.
Keep follow-up results separate from the frozen build. A change in WASM
capacity alone cannot identify retained live bytes.

**Natural collection.** The second 19,100-operation run finished in
614.666 s. The checker stopped at its single-document assertion. Chromium
reported six documents at start and through cancellation 200, two at
300 and one from 400 through completion (193 of 198 rows). No samples
were discarded. Counts peaked at 9,619 nodes and 6,157 listeners and
ended at 663 and 42. A natural-GC sample can include unreachable objects.
The early excess needs separate investigation from sustained retention.
Both GC policies ended at 17,122 / 7,022 / 7,022 submissions, 3,133
created GL contexts and 28,197 buffer calls. Both reproduced the exact
same placement-related WASM capacity increase. Retain the failed checker
status and repeat with a fresh navigation and document-lifetime tracing.

**L03/L05: duration met, retention HOLD.** The hour produced 242 rows
over 3,614.326 s. Recorded activity windows covered 99.78% of elapsed
time, including the planned idle periods. In 60 cycles there were 27,116
camera inputs and 3,600 edge toggles. Each combined restore/motion window
added one draw per surface plus one per camera command on the main surface.
Each toggle window added 60 draws per surface. All 120 idle intervals had
zero submissions. No new contexts or geometry buffer calls; three
contexts, 27 calls, 42 listeners and 2,162,688 WASM bytes at completion.
The hide test sets CSS `display:none` and checks 1 × 1 canvas backing;
the browser document remained visible.

|Idle metric|First ten median|Last ten median|Max|
|---|---:|---:|---:|
|JS heap bytes|2,698,058|2,723,660|2,735,180|
|Embedder heap bytes|769,508|816,444|818,192|
|Backing storage bytes|96,704.5|95,352.5|101,352|
|DOM nodes|329|330|330|

JS rose 0.949% between these windows, embedder heap 6.099%. The initial
embedder sample was higher (1,025,776); start-to-end alone would miss
the trend. After the first drop, all 59 remaining restore-plus-motion
intervals increased embedder usage. Median change over all 60 was +912
bytes; 119 of 120 idle deltas were zero. Isolate resizing, motion and
instrumentation before attributing these bytes. Browser heap counters
cannot establish driver residency. All 18 serial stages have terminal
statuses, all five JSONL digests and 12 asset hashes verified, and the
overall result is exit 1: forced stress, natural stress and hour **checks**
failed even though each producer completed.

The independent serial reviewer verified all 660 rows and reproduced
the recorded checks and metrics. In a separate negative control the
viewer checker missed 3,540 removed front-view submissions. The parent
supplement catches that failure. No such drop appeared in the real trace.

## Post-freeze fixes and matched controls

Through `ff6bd4a` the three package trees remain unchanged. Each viewer has separate
evidence. `cba1b86` reuses the callback and invalidates
hover on camera or scene changes. The Chromium WebGL2, DPR 2, WebGPU,
three-d and smoke checks passed on that build. Running its keyboard
test against `babd612` timed out with the old hover still visible.
The `cba1b86` clean registry reinstall passed both reload tours; the
two 380-entry locks matched the frozen clients, including all three
staged package checksums. The linked WASM SHA-256 was
`abf7763059bacdfef7bb910ff244e5cfa2efc7bcd8469e56900618460123bee8`.
The separate hover probe reproduced stale copy 1, face 1 after both pan
and move in `babd612`. In `cba1b86` it cleared after pan, move and undo,
and reacquired after reopening. The probe then failed on resize: the
stationary label remained on copy 1, face 1 while a new pick hit nothing.

The separate placement control ran without the draw probe, warmed 100
changes, then verified the pivot after each of 5,000 moves and undos.
The first build grew at each checkpoint. The callback fix held WASM
capacity constant in this test. Both runs retained 595 DOM nodes and
54 listeners at all six collected checkpoints.

|WASM bytes|0|100|500|1,000|1,500|5,000|
|---|---:|---:|---:|---:|---:|---:|
|`babd612`|2,293,760|2,359,296|2,555,904|2,818,048|3,080,192|4,784,128|
|`cba1b86`|2,228,224|2,228,224|2,228,224|2,228,224|2,228,224|2,228,224|

From 500 to 5,000 the collected JS heap changes were +0.481% empty,
+0.149% with unavailable contexts, +0.119% static, +1.446% camera,
+0.146% old placement and +0.117% fixed placement. Camera growth from
1,500 to 5,000 was +0.104%. Keep the earlier increase visible. The
five original controls and fixed placement each used a separate browser.

The forced-GC repeat on `cba1b86` finished 19,100 operations in
613.919 s. Across all 198 rows the only WASM growth came during initial
cancellation setup. Placement and camera capacity stayed at 2,490,368
bytes. Final draws, context and buffer totals matched `babd612`. Collected
JS median changes were +1.62% cancellation, +1.02% loss, +1.91% remount,
+0.58% resize, +0.39% placement and +0.67% motion, using the same three
checkpoint comparison. Cancellation embedder growth was +29.32% and
camera backing storage grew +1.03%. The checker returned 1. This closes
the observed placement capacity increase on this revision only.

The `babd612` no-draw-probe control below isolates the hour's
embedder growth to the viewer hide/restore path. Six fresh browsers,
five warmup cycles and 61 collected samples each. Nodes and listener
counts held steady in each case. The three plain canvases use explicit
backing resize. The viewer also runs the framework, overlays, resize
handlers and renderer. These are accelerated controls.

|Action|Embedder change over 60 cycles (bytes)|Median change per two cycles|
|---|---:|---:|
|Viewer idle|0|0|
|Eight camera keys per cycle|−472|0|
|Plain canvases|0|0|
|Plain WebGL clears|0|0|
|Viewer hide and restore|+53,272|+1,824|
|Viewer edge toggles|0|0|

In 29 of 30 non-overlapping pairs the restored viewer's embedder
usage increased. The paired median agrees with the +912 bytes per
combined restore/motion window in the hour. The single-cycle median
was +972 bytes; changes often alternated between +1,936 and −112.
This narrows the reproducer. It does not identify a live object or
prove that a specific dependency retains it.

`c86917e` (project `76279a4e4b5bd205309f3d4012fa620b443f8fee`)
also clears hover on section resize. Its standalone checker enforces
each view's churn totals and continues through later batches after
document-count alerts. On the archived hour the 3,540-draw mutation now
fails at window 3 with `[60, 60, 1]`. All six synthetic test groups pass,
including removal of one submission per window in any view. Reanalysis
of all five original traces preserved both passes and all three holds;
natural collection now reports the later placement increase too.

The next review found further issues with pooled samples and timer waits.
`6f57a9c` separates post-restore, post-motion idle and post-toggle idle
growth, requires 60 complete cycles and checks gaps, drain and active
intervals. Nine checker tests passed in the isolated export. The large-grid
driver now uses 720 scheduled moves during a single capture. The demo
reserves space for hover and its tour checks a fresh pick at reduced size
and rollback after a nonzero edit. See the [runbook](runbook.md) for
separate fresh and reload controls.

`c86917e` and `6f57a9c` received static reviews and checker tests. Their
queued browser work was cancelled before launch. The next viewer,
`b0baae7`, uses a stable callback per view, clears the source's readout
on error and uses each view's preset for Home. Its schema 5 driver
records individual edge-change deltas. The separate `2447700` checker
and install update leaves that viewer and all collectors unchanged. All
14 Python tests passed on the clean export. The stricter checker still
passes the original smoke and motion traces and holds the two stress
traces and hour. See the ledger for the specific failure controls.

On `b0baae7` Clippy, Chromium WebGL2 and WebGPU, DPR 2, the three-d
tour, smoke trace and both clean registry clients passed. The nine
synthetic lift and cancellation checks passed on canvas, translation
and rotation handles. The resize probe on Orbit cleared the stationary
readout; a fresh pick at the same coordinate missed. The linked client
WASM SHA-256 was `907cbecfa7eebf74c2aead0e2bdef3f2cb0152c2569349debfeb90138be3ed28`.
Both client locks matched the original locks. This still used the
original facade.

### Sustained input and memory on `b0baae7`

The 720-move orbit reproduced the timing miss in both orders. All four
trials recorded 360 submission groups and 358 active intervals. In the
forward order wgpu and three-d both measured 33.5 ms active p95. In the
reverse order three-d measured 33.6 ms and wgpu 33.7 ms. For each trace,
358 successive submission gaps contained two inputs and one contained a
single input. Raw times, completion markers and exit codes agree. All
four exceed 33 ms. The alternating pattern is consistent with registering
the renderer's animation callback after the producer registers its next
tick. The comparison measures CPU-side GL calls. The timestamps cannot
identify the submitted pose or establish physical presentation.

|Wheel input|Inputs|Submission groups|Active intervals|Active p95, ms|
|---|---:|---:|---:|---:|
|30 Hz|500|500|498|50.1|
|60 Hz|500|499|497|17.3|
|120 Hz|900|450|448|16.8|
|Irregular|500|466|464|29.1|
|Injected pause|500|499|495|17.3|

The pause produced a 266.5 ms submission gap. The checker excludes the
pause boundary from active service. The 60 Hz wheel pass and the large
grid orbit miss exercise different producers and workloads.

Both fresh-navigation stress traces completed 19,100 operations and 198
rows each (forced 614.703 s; natural 613.939 s). Each ended at
17,122 / 7,022 / 7,022 draws, 3,133 contexts and 28,197 buffer calls.
WASM capacity rose during cancellation setup from 2,162,688 to 2,490,368
bytes and stayed there through placement and camera motion. In the
separate 5,000-placement control without draw instrumentation it stayed
at 2,228,224 bytes, with 597 nodes and 57 listeners.

|Phase|Forced JS|Forced embedder|Forced backing|Natural JS|Natural embedder|Natural backing|
|---|---:|---:|---:|---:|---:|---:|
|Cancellation|+1.243%|+22.766%|0%|−34.659%|−92.466%|−21.107%|
|Loss|+0.747%|0%|0%|+0.931%|+2.658%|+0.001%|
|Mount|+1.934%|−0.001%|0%|+0.011%|−28.792%|−10.354%|
|Resize|+0.054%|+0.194%|0%|+7.421%|+124.842%|0%|
|Placement|+0.319%|0%|0%|−1.173%|−4.272%|−0.048%|
|Camera|+0.548%|−0.395%|+1.025%|−0.440%|−6.408%|+11.923%|

Percentages compare the first three nonzero checkpoints with the last
three by median within each phase. Both policies remain **HOLD**. Natural
collection has a different timing distribution. Six early rows had four
documents, ending at cancellation 400. The remaining 192 rows had one.
Peak nodes/listeners were 18,032/13,390, ending at 629/58. Tools opened
for placement (208 elements) and closed for camera motion (154); preserve
the transition alerts and use comparable states to investigate retention.
The visibility control again measured +53,272 embedder bytes in 60
restore cycles, median +1,824 per two cycles, 29/30 positive. Keys ended
472 bytes lower. Idle, plain canvases, plain GL and edges ended unchanged.
These observations leave allocation ownership open.

The reload control completed the same 19,100 operations in 613.633 s.
Its final draws, contexts and buffer calls matched both fresh-navigation
runs. Five samples had six documents through cancellation 300. The other
193 had one. Nodes and listeners peaked at 14,025 and 10,102 and ended at
618 and 45. Resize JS and embedder medians grew 6.411% and 93.080%;
placement grew 6.605% and 53.277%. The subsequent motion phase fell
8.544% and 44.816%. Extra documents also occurred with fresh navigation.
The timing of collection affects these observations; the reload trial
does not identify the retaining objects.

The hour covered 99.593% of 3,614.726 seconds in 240 activity windows.
All 60 restorations submitted once on each view. All 27,112 camera
commands submitted on the main view only. Each of 3,600 edge toggles
submitted exactly once on all three views, and the 120 idle windows had
zero submissions. Totals were 30,774 / 3,662 / 3,662 including startup.
There were three contexts, 27 buffer calls, one document and 58 listeners
throughout. WASM grew one 65,536-byte page at window 7 (churn) and held
at 2,228,224 bytes for the remaining 235 samples including that window.

|Hour sample, first/last five medians|JS change|Embedder bytes|Embedder change|Backing change|
|---|---:|---:|---:|---:|
|After restoring the views|−0.411%|782,600 → 829,928|+6.048%|−0.066%|
|Idle after motion|−0.495%|781,256 → 828,584|+6.058%|−0.051%|
|Idle after edge toggles|−0.498%|780,400 → 828,584|+6.174%|−0.068%|

Embedder usage increased across every measured restore boundary (59/59,
median +2,256 bytes). The median change during subsequent motion was
−1,344 bytes. Neither idle phase had any positive delta. Between
successive post-churn idle samples, 57/59 rose and 39/59 grew by exactly
912 bytes. Keep the memory gate **HOLD** pending attribution.

All 18 timed stages have terminal receipts. Both orbit measurements
and three trace checks returned 1; the other 13 stages returned 0.
Verified five trace hashes, twelve asset hashes and five collector
hashes. The separate reload SHA-256 is
`4069060b11df6d65c1c17914844845d472fb6afe33b4a5fb97be1697a91fd833`.
The checker at `a8fb34c` accepted smoke and wheel motion and held forced
stress, natural stress, hour and reload under their original `b0baae7`
identity. These runs precede the camera scheduling changes.

### Browser allocation controls on `babd612` and `b0baae7`

Both offline Chromium 157 censuses finished all 24 observations. The
shell hit a disk limit while copying console output. Both RAM-backed
result files contain all six cases at 0, 20, 100 and 200 cycles, and
both logs have all six completion markers. Only aggregate counts and
shallow sizes were saved. The idle and reload cases on `b0baae7` each
had one document after collection at all four checkpoints, down from
four and six respectively before the first collection.

Both viewers produced the same counts during hide/show:

|Cycles|LayoutShift|LayoutShiftAttribution|DOMRectReadOnly|Combined shallow bytes|
|---:|---:|---:|---:|---:|
|0|0|0|0|0|
|20|40|80|160|18,240|
|100|150|300|600|68,400|
|200|150|300|600|68,400|

Two shift records (152 bytes each), four attributions (40 each) and
eight rectangles (56 each) total **912 bytes per early cycle**. This
matches the hour's median increase. Counts leveled off between samples
100 and 200. No WebGL class count increased in this restore case.
On the `b0baae7` tool-toggle control, the same three classes reached
114,000 bytes by 100 cycles, also unchanged at 200. These measurements
support a browser performance history explanation for part of the
increase. The heap census and the hour were separate processes. Check
the buffered history against a run with the footer held stationary.

In the `b0baae7` mount and cancellation trials, the native WebGL2
context count went from three to four by 20 cycles and stayed at four
through 200. Old canvases reported context loss. The count of entries
marked detached rose from 40 to 87, then stayed at 87. The mount trial's
long-animation-frame entries rose from one to 200. Five timing classes
in `logs/r10-layout-attribution` grew from 1,392 to 121,856 shallow
bytes. The JS code category grew by 282,136 bytes. Neither census
establishes why one additional context object remains reachable or when
the driver reclaimed its allocations. Keep the memory findings open.

### Earlier controls and registry replay

The `ab1da71` linked probe on `b0baae7` preserved Top and Front hover
across unrelated changes. One background move with three pending
callbacks left the old face text visible. The subsequent DPR test
timed out waiting for a changed backing width at 1.75. Count the stale
hover as reproduced; no after-resize label was sampled in this attempt.
`logs/r10-linked-harness.mjs` preserves this earlier probe.

`2447700` reinstalled the retained `babd612` archives offline on
Rust 1.100.1. Staged and retained bytes, index records, sibling checksums
and both 380-entry client locks matched. Missing-facade resolution failed
as expected before retry. The default triangle and linked viewer each
rendered and reloaded locally. The six `b0baae7` trace rechecks gave
the same two passes and four holds described above. This rehearsal
does not qualify the revised facade.

### Revised facade and evidence checks

`2d4eef3` and `ab961aa` changed the shared `web.rs` in both trees.
Hover now clears if a pending frame prevents a valid pick, on display
scale changes and on successful pointer capture. The last case covers
movements below the four-pixel drag threshold. The host still owns
invalidation after an external pose change, resize, replacement or
failure. The main and secondary view tests separately check hit
acquisition, invalidation and unrelated-view events.

`ff6bd4a`, `8298546` and `074da69` extended growth detection after
warm-up, a late rise, or a terminal collection. The checker validates
numeric clocks and retains earlier observations when there is an extra
document. The clean `074da69` export passed 18 synthetic tests and
formatting. The original smoke and motion remain passes; forced,
natural and hour remain holds. A short rising sequence is a review
signal even if the last collection frees it. It cannot establish
retention on its own.

The scheduling changes in `737cc35` through `05d349e` reserve a refresh
during input, batch live jobs sharing a camera inside the app and submit
before reporting to the host. A failed view loses its active input and
screen immediately. Selection releases capture before callbacks. Nested
blur defers manipulation cancellation until the host returns. Dimension
clicks verify the live screen.

`450bb9d` keeps dimension buttons tied to stable host IDs, hides passive
markers during clipping, distinguishes the Compare canvases and rebases a
pinch after a linked camera edit. `ac82c0d` names Studio canvases and
reserves two or four budget shares while Prepare covers Design. This
reserves room for the optional perspective surface even in bed view.
`4908db3` rebased the entire pinch on CSS size changes. Review found
that this loses the original span at either zoom limit. `f4c7890` keeps
the zoom reference through resize, rebases the pan origin when its scale
changes and converts contact displacement at the effective zoom. A
captured move on a collapsed surface releases both contacts. `ac64bc6`
also clears stale shared and independent Lab selections on scene changes.
`c5914a5` retains the span reference during a linked rotation or pan.
Only a change in zoom resets that reference. `7892d1d` checks selections
against the accepted Lab gauge preview even when its panel is unmounted
and forwards the Front and Top presets for keyboard Home.
Independent static review found no release blocker at `7892d1d`. It
flagged different Home and Reset poses on the Lab 64-gauge benchmark.
`a8fb34c` aligns both with the benchmark's initial camera. Independent
static review passed for linked input, recovery and Lab controls. It
identified a test gap: an incorrect initial camera could still match
both resets. The additional Lab test checks the known zero pose and
focused keyboard activation. The two
exports matched all 83 tracked project files; their common source
manifest SHA-256 is
`5a89ebbde93bcf2743d497a8e922bad39c08c2526d4a8ebcfc14702bd9d79c00`.
Formatting, 18 synthetic checker tests, workflow lint and parity (seven
identical modules, ten reviewed deltas) passed. Keep the four decisions
on hold until fresh runtime, packaging, integration and review evidence
is reconciled.

### Browser scale controls and the scheduler build

`ab961aa` completed pinned checks, Vulkan, WebGPU, three-d, touch,
hover, smoke, packaging and three loopback dry runs. The forced pending
moves reproduced stale hover on `b0baae7` for both solid and background
on all three views. The six moves cleared hover on `ab961aa`. Both
linked runs subsequently timed out waiting for a change in canvas width.
The WebGL tour, DPR 2, DPR 1.75 and installed viewer also timed out at
the scale change. The triangle client had already passed. Keep the
original registry command's exit 1.

On Chromium 157, `Emulation.setDeviceMetricsOverride` alone changed the
reported DPR from 1 to 1.75. The browser sent no resolution event to
either the viewer or an independent `matchMedia` listener. Re-evaluating
screen media without resizing the viewport sent the event to both. The
793×547 backing became 1,387×957 with the CSS box still 792.6875×546.78125.
`7a9f001` checks a trusted transition and unchanged CSS dimensions. The
linked replay saw a new draw and cleared hover on Orbit, Top and Front.
The installed client passed the revised tour using exactly the same WASM
(`ca237e6697ca782737d2e26d0ab32e92568a9ab4a2cc3c4aa1a327b4fffd4757`).
Verified all three staged archives, index records, sibling checksums and
two 380-entry locks. Only the facade differed from the original packages
(`b6202a9478610ca6642a334ee182887fd34d2181ea0427ea436a701cf748b907`).

The DPR 1.75 replay then failed the Legacy screenshot comparison.
Detaching the extra CDP session reset DPR to 1 before the next screenshot.
The two 1,042×937 canvases also had origins 605.609375 CSS pixels apart.
`6428f15` keeps the session open and aligns the test crops by reducing
the gap to 6.390625 CSS pixels (604 CSS pixels between origins).
Canvas dimensions stay fixed. The realigned right PNG matched the
original left PNG byte for byte. All six alternative conditions differed.
The updated `ab961aa` tours at 1.75 and 2 passed. These emulated cases
cannot establish physical monitor behavior.

`a8fb34c` **failed to compile for wasm**. The frame queue's write guard
borrowed the signal before a move closure captured it (E0503). This
affected the fixture, Clippy, demo and seven historical builds. Their
follow-on missing Playwright errors are setup failures. No timed run
started. `9b1f739` copies the signal handle before taking the write
guard in both trees. The clean export matched 83 files. Relative to
`a8fb34c` only the standalone browser test and scheduler changed in
the project. The new manifest SHA-256 is
`bb575591cce531d9f4cfc9ee6bcad8d30fff62d985e5d0a609eed6d1312923b5`.
Formatting, parity, workflow lint and 18 checker tests passed.

An initial diagnostic with the scheduler fix passed all four zoom-limit
and four linked rotation cases, both 20 px pan trials and both collapsed
axes. Both contacts released on collapse. Both leader orders produced
12 matching submitted poses per view and no extra callbacks during drain.
This first check reused a failed build's dependency cache. Repeat with
a clean target for acceptance. For the earlier controls only, the
disposable harness applies the same two-line compile correction to
hash-checked historical sources. Keep these distinct from untouched
builds and require the specific behavioral failure.

### Reentrant callbacks and retained hover

The clean `9b1f739` two-view fixture passed. The duplicate and missing
controls both failed at step six on the intended view. With the earlier
`737cc35` a blur at selection trapped. After applying only the signal
copy to each historical control, `5cc5be3` reported the first pose
while draw counts were `[1,0]` and trapped on blur during Begin and
Move. `5fd64c4` trapped on a nested restart and reported one selection
on the failed sibling. `2e7d443` allowed an edit after the error.
`05d349e` redirected a held press to ID 18, retained two clipped markers
and lost the linked rotation. `ac82c0d` changed vertical pan after a
horizontal move following resize. `4908db3` returned 2.3068528 at a
starting zoom of 2.8, doubled a 20 px pan and retained both captures
on collapse. `ac64bc6` lost the same zoom after a linked rotation.
The archive checker rejected six altered copies of these receipts
and the linked observations.

On the superseded `9b1f739` build, the pinned Rust checks, demos,
Chromium GL and WebGPU, both DPRs, three-d, touch, hover, linked controls,
smoke, native examples, Vulkan tests and registry rehearsal all returned
zero. The nonzero overall script status includes deliberate controls.
Both earlier `ab961aa` backends reported a wrong pose at displacement 6,
the `737cc35` camera pair disagreed on step one and `b0baae7` retained
hover on handle capture. All 83 source files, three packages, three dry
runs and two 380-entry locks verified. The superseded facade archive
was 51,950 bytes, SHA-256
`a4192d6d56f8cf1929652ee73583398ce601329eb9984abadec4c5aacc16b465`.
No hour or Studio numbers are assigned to that build.

Independent code review of `9b1f739` found a further case. With a hit
already acquired, the host blurred the window synchronously while
processing a handle Begin. The browser released capture and delivered
Cancel, but the hover was still set. `85f8675` records successful
capture independently of whether that handle is still active after
the host returns. A fresh build with the same fixture delivered the
empty hit after Cancel and before mouse-up. On each build, unmounting
both views cancelled the sole pending animation frame with no reports.
Remount retained the yaw. One more key produced one batch and one
report per view.

`1bd0a96` also includes the revised Compare test and submission
counter. The 83-file manifest SHA-256 is
`a8f47df63a3bc0f502745846bf4cecdd65b1ac211e01f7ee45d781dbea2ce04e`.
Only `web.rs`, `demo/src/compare.rs` and `tests/browser.mjs` changed
in the project since `9b1f739`. Independent static review passed in
scope. The preset check assumes full resolution and 4× resolve on the
standard fixture. At DPR 2.25 High can correctly reduce resolution to
stay within its target budget. Treat that test limitation separately
from physical display and visual checks.

The private `evidence-frozen-studio.zip` covers the original viewer
and Studio runs, not the revised runtime. Its 743 members and manifest
verified on fresh extraction. SHA-256:
`6295fdd156238e015fdfbb8bf78a8216b7e0c24330d820d157ecf8efa7046ea8`.

The separate historical archive
`out/m6.46-b0baae7/evidence-through-b0baae7.zip` contains 939 members
(3,464,904 bytes compressed). It adds the `b0baae7` viewer's raw runs,
memory controls, trace rechecks and the repeat registry install. Its
packages still belong to `babd612`. Both the archive verifier and
`sha256sum -c SHA256SUMS` passed on clean extractions. SHA-256:
`00bc8cdac08006eeeb1bfa54256d62c6064fc72c09ad599a091979f734f25f3c`.

## Distribution and maintenance

The `1bd0a96` locked notice inventory matches the original 392 records
after JSON parsing; the order of filenames in some `texts` maps changed.
All 233 distinct text digests verified. The two lockfiles, manifests,
toolchain pin and npm lock compared byte for byte with `babd612`. A
separate offline resolution selected tokio 1.55.0 and toml_edit
0.25.22+spec-1.1.0 and added windows-link 0.101.0. That inventory has
393 records and the same 54 missing texts. Preserve both locks.

The 2026-11-27 stable manifest returned for this check identifies the
same Rust compiler commit as the local 1.100.1 pin. Its Cargo package
metadata uses 0.101.0 and the parent Rust repository hash. A direct
comparison to `cargo -Vv` failed on those fields. The official Cargo
archive verified against the manifest; the binary matched local Cargo
on release 1.100.1, full Cargo commit, date and host. Local compiler
equivalence leaves independent hosted resolution and CI open.

* **P02/P03.** Both spellings of each crate returned 404 from the sparse
  index, crates.io API and prospective owner's public repository endpoint.
  A 404 confers no ownership. Confirm current naming and confusion policy,
  team controls, canonical repository, documentation and homepage links.
  Cargo warned about missing links. Obtain written authorization for
  inherited Rust, WGSL and assets. The private notice inventory has 392
  records, 233 distinct text blobs and 54 records without top-level texts,
  including local and development packages. Source and review missing
  texts and obligations against actual delivered artifacts, including
  generated JS, bindgen snippets and CSS. Both declared license files
  are in every release archive. See `projects/dioxus-viewport/NOTICES.md` at that revision.
* **I01.** Local actionlint, parity and historical summaries passed.
  The parent workflow runs on matching push and PR paths. Nested workflows
  only apply in a future independent repository. Hosted CI, timeouts,
  tool paths and hosted docs require real runner receipts. Verify the
  installed Binaryen, browser, compiler and adapter in those logs.
* **I02.** A local semver check of 970 locked name/version pairs against
  the RustSec snapshot (SHA-256 `bfb94257b4e5af9353ce7c0323928eb5b0ce8319da9f2c38d3b74fb357ba27a1`)
  flagged 17 records across graphs. The optional trusted wire codec uses
  unmaintained bincode 1.3.3. The experimental graph includes cgmath
  0.18.0 (including an unsoundness advisory) and instant 0.1.13.
  The parent graph adds six zip 4.6.1 advisories and eight other flags.
  These matches do not establish reachability; the standalone default Web
  tree excludes the flagged packages. Repeat with current indices, audit
  npm and build tools separately and require explicit maintenance decisions.
  Keep the original locks until coordinated upgrades can be tested.
* Public read-only rechecks found [field #28](https://github.com/sagikazarmark/dioxus-field/issues/28),
  [components #72](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/72)
  and [Dioform #152](https://github.com/sagikazarmark/dioform/issues/152)
  open. [Dioxus #5921](https://github.com/DioxusLabs/dioxus/pull/5921)
  was closed. Release endpoints reported Dioxus 0.7.12 and wgpu 31.0.1;
  this candidate remains on 0.7.10 and 26.0.1 respectively. Follow
  [wgpu #11501](https://github.com/gfx-rs/wgpu/issues/11501) for loss
  during initialization. No independently confirmed new upstream defect.
  Recent issue and PR review was bounded; recheck current releases, open
  reproductions and duplicates before any filing.
* **D01.** Keep deployment disabled. Require an audited static bundle,
  protected deployment environment, tested route, caching, response
  headers, prior-bundle restore and a separate owner decision. No user
  assets are needed to repeat these checks.
