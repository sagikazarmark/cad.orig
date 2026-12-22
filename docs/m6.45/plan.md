# M6.45 private gate · frozen before implementation

Start `72d43a65f3f6f0eb78959b40479e1ce179cbcacf` clean main, no AGENTS.
67a0528 is the earlier M6.4 executable source. Ryzen 5 5500 (12 threads),
RTX 3060 driver 595.112.07, Linux, devenv Rust/Cargo 1.100.1, just 1.59,
Node 24.22.3, bindgen 0.2.130. Only 1.7 GiB free on disk at entry;
use a fresh git archive on executable tmpfs with locked dependencies,
cached verified OCCT and offline Podman. No profile reuse. Preserve older
archives, handoffs and outputs. The local v3.4 ZIP matches the M1 digest;
front-view halves, rearward displacement; no verified manufacturer
drawing. Keep its contents out of tests. Synthetic mm, right handed,
+Y rear, +Z up. [Distribution hold](../m1/distribution.md).

## Checkpoints and rollback

1. Replay M6.4 artifact and parent summaries separately. Fresh release
   `just studio-build`, `just studio-contract`, `just studio-adapter before`,
   `just studio-profiles old` in isolation. Freeze editor62.mjs at start
   revision (adapters25.mjs is the distinct CSP/IME control). Discard scratch
   outputs to roll back.
2. Compare root and staged wgpu, leave three-d independent. Match Fit
   isometric orthographic, Top, perspective and edges off/on; same camera
   per pair. DPR 1/1.5/2, 1200×800 CSS stress view, one and three views,
   native 1× vs reduced/native/High 4× and supersampling. Preserve classic.
   Target budget including resize overlap 128–512 MiB shared; no adapter
   memory guesses. Separate CPU submissions from presentation. Roll back
   by Legacy reset or restoring both renderer trees with their hosts.
3. Keep blank → thick, 1440×960 100%, capture every accepted state
   (including three exports), no injected data. Separate improved route:
   allow atomic named dimensions table with explicit individual fields;
   never omit a pitch, offset or size edit. Count clicks, input, keys,
   focus, scroll and distance, automation duration, errors, commands and
   exports. Report capture overhead separately. ≤60 clicks (aim 50),
   <19 scroll (aim ≤7). Light/dark also 1280×800 and 390×844, keyboard
   and pointer. Preserve IME, field undo and Apply-only checked batches.
   Keep modern recovery files; use previous assets only on compatible
   copies in a clean profile.
4. Stage definition edits locally. Confirm only against unchanged authority
   with all bindings valid. Exercise fork, shared, cancel, undo, CAS,
   project rejection, lost frames, explicit detach, stale Prepare and
   reopened exports. Roll back to extraction/replacement; preserve backups.

## Drawings and independent controls

* [Round sequence](../m6.25/guide.md) exactly: 140×130×5 R5 centered
  at underside Z0, pitches 95×90.8, Ø12.5 + twice 0.6, extra 1,
  Ø5 at ±(width/2−8), ±30. Rows 90.85 then +0.475 (−44.95,+45.9);
  reject zero/reversed. W150 moves only attachment X ±62→67; H6.
  112862.126849 mm³. Branch to overall Y12×5 slots (straight 7),
  undo/redo; 112022.126849, delta 840. Check axes, ends and signs.
* Carrier: 115×111 →117×112 envelope plus independent 1 per side,
  base outer = envelope + 8 each axis, H4, two 3-wide mirrored guides
  from Z3 to 12, centered X ±(envelope/2+2.5), 95×90.8 Ø13.7 feet,
  30×15 access centered (12,−20). Probe mirrored and asymmetric points.
* Square 125×125×8, Ø5 through pitch 75→80 square plus independent
  100 square Ø4 with Ø8 shoulder depth 2. Eight holes; 6 left under head.
* Ear: 60×30×4 foot; 60×4×30 web at Y=13, Z0. Two Y12×5
  slots X±20,Y−3→−2, margin ≥6; Y bore Ø5 X0 Z20. Probe open corner.
* Pocket in 30×30×8, F=10→11 plus 0.2 on each flat, depth 3,
  Ø5 coaxial bore. Intersect three strips turned 0/60/120°. Check
  area √3 F²/2 using cleared F, circumdiameter 2F/√3, subtract bore
  overlap once. Reject 30° rotation by flat midpoint probe.
* 40×30×6 plate. [Legacy step/taper](../m6.4/plan.md) and surface
  Ø4→8 at 90°: transition 2 vs legacy mouth 6⅔. Top/bottom, overrun
  1→2, H6→8, Ø9 mouth, Ø5 shaft, 60°, blind depth 4; check signed
  floor, conical section, reject head ≤ shaft and excessive depths.
* Rail 120→130×12×6, Ø4 at 10 from ends, stop 6×12×10 at right
  end. Two copies at Y±70 with carrier and ear. Shared length then
  fork 110. Check separation and deliberate overlap, counts 4, missing
  second tool on pattern shrink. Rotated attachment control as
  [M6.3](../m6.3/plan.md). Repeat on unrelated open case per editor62.

Use M6.25 tolerances 0.0001 mm/0.001 mm³ and oriented print meshes
0.05 mm/0.2%; independent STEP/classification, STL and 3MF placements.
For each: blank, change, undo, redo, reopen, CLI replay, compare outputs.
Hold wrong geometry, leaks, lost intent, broken binding or stale export.
Preserve [transactions](../m6.2/transactions.md), quotas and storage.
Warm up separately; ≥20 samples, median and nearest-rank p95 ≤33 ms per
active view, input/frame/save ≤100/500/750 ms. Compare overlay off/on,
orbit/pan/zoom/movement; idle must stop. Separate 1000 preview and
1000 assembly cycles, investigate >1% matched retained growth and trends
in live bytes, capacities, pending work, heap, caches and targets.
Physical, participant and platform gaps stay pending. No M6.5.
