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
