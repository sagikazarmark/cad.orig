# M6.46 release ledger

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
