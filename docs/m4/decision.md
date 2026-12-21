# M4 decision · keep the private generator experiment

**Yes for the software workflow. Hold the mechanical design at a nominal
fit study.** The same two-bay configuration drives Studio, the CLI, an
ordinary v2 assembly and the coupon. Reuse survives an editable fork.
No physical fit, load, retention, safety, distribution or deployment
approval follows from this result.

[Five-minute demo](demo.md) · [generator authoring](architecture.md) ·
[geometry and deviations](mechanics.md) · [measurements](measurements.md)
· [replay](testing.md) · [blank test card](test-card.md)

|Question|Verdict and evidence|
|---|---|
|Can a typed generator produce an editable assembly?|**Pass within current limits.** [Compact input](../../examples/subrack.json) → 8 definitions, 9 occurrences, 5 study solids and 4 reference occurrences. [CLI materialization](../../examples/subrack-fork.json) and Studio use the same validated document. The generated job delegates to v2 resolution and build. A new product still needs explicit catalog, component and report integration.|
|Can Studio edit it without losing identity or the source?|**Pass on scripted paths.** B moves by 5 mm. Repack puts B at 0–30 and A at 30–55, keeping the selected ID. [Invalid drafts](evidence/invalid.png) stay out of history and suppress downloads. The [saved source](evidence/fit.json) reopens unchanged. In the [edited fork](evidence/fork.json), A guide X is 42.5 and device X is 47.5 after undo, redo, save and reopen. A fresh CLI process reproduces its five study solids.|
|Does the nominal interface meet the geometric checks?|**Pass for the modeled subset.** Both stack heights, 84 closed bores, two bay widths, 15 mm edges and seam crossing, gauges and profiles checked. The [default](evidence/interference.json) gives 12 intended contacts, 24 separations and no overlap or unknown. A deliberately misplaced guide overlaps. Sampled straight insertion clears and a 0.4 mm lateral error collides. Interference remains advisory.|
|Can a builder reproduce the exports and BOM?|**Pass on synthetic cases.** Six [native and worker comparisons](evidence/geometry.json) include 32 occurrences and 21 exported solids. STEP, GLB and print poses, units, copies, exclusion and feature checks passed. [Field BOM](evidence/bom.txt) separates study, envelope and purchased items. [Coupon BOM](evidence/coupon-bom.txt) lists four print bodies and trial hardware. A fork has generic assembly exports; it does not regenerate the product BOM.|
|Is there an isolated prototype export?|**Pass for the coupon only.** `prototype.zip` contains `plate.3mf` and `key.stl`, `slide.stl`, `rail-gauge.stl`, `head.stl`. Nominal CLI ZIPs stayed byte-identical across private label and provenance changes. The worker and native marked-configuration audits found no sentinel in names, members or nested 3MF. PrusaSlicer reported four manifold bodies. Field and fork jobs have no approved plate.|
|Sustained editing and speed?|**Bounded in the measured run.** History saturated, zero additional live blocks and −92 live UI bytes from edit 200 to 1,000. Placement reused all eight meshes with zero solid builds and zero geometry uploads. See [times and rendering caveat](measurements.md); the historical three-view software WebGPU test still misses 33 ms.|
|Is the rack ready for a build?|**No.** 420 mm exceeds A1. The bands are envelopes and there is no split or engineered structure. Only S has modeled mating geometry. Q/P are rejected and 5/10 mm fillers only reserve space. No P1/P2 files were available. The [short screen](evidence/coupon.png) derives from the supplied v0.2 description. It cannot establish P1 equivalence or P2 behavior.|

## What remains open

- The [smallest next experiment](test-card.md) is two identified sets
  of **C28-N59-D36** on one controlled printer profile. Cross the keys
  and slides, try a measured thin square nut and screw, and record drag,
  seating, spin and passage before considering a changed dimension.
  Keep the parts off the rack. No printing or hardware procurement was done.
  Even a successful screen leaves guide insertion and capture, loaded
  travel, lift, screw length, keeper, cable, door and strength tests open.
- Save the compact design and edited assembly separately. The source
  snapshot is local to the tab, overwritten by another fork, and consumed
  on return. Return discards unsaved fork changes. A manual assembly edit
  can violate the product grid or fit assumptions. Local product recipes
  have fixed dimensions in the generic inspector. Use the source to
  regenerate a changed fit.
- Keep designs, manifests, BOMs and bundles local. The [existing STEP
  warning and audit](../m3.5/references.md) still apply to sources added
  to a fork. The [replay](evidence/step-audit.json) covers synthetic
  embedded STEP, source preservation, exclusion and recovery. No vendor
  STEP, physical display, actual printer, Safari or attended usability
  review. The 360 px keyboard check passed; the sticky action bar can
  cover part of a field while scrolling. Check reachability with an
  on-screen keyboard during attended review.
- Preserve 16 definitions / 32 occurrences. Repeated widths share geometry.
  The typed tests accept 16 and reject 17; Studio rejects 33 occurrences
  and recovers at 32. The 84 positions describe the rail, not a promise
  of 84 independently modeled bays. Keep current rendering defaults,
  [workarounds and issue owners](upstream/issues.md). No new upstream
  report or change. [Distribution restrictions](../m1/distribution.md)
  still apply. Reopen this decision for incorrect exports, disclosure,
  lost accepted state or unbounded retention.

## Traceability

Baseline `542b1a59a811935d5f5536c9c153da1c5fe99ff7`. See the
[pre-implementation plan](plan.md). The working distribution differed
from the M3.5 record, so the baseline smoke used a separate distribution
matching the archived M3.5 asset hashes. The native kernel suite passed
29 tests there and 33 in M4.

Application, worker and clean `git archive` release:
**`b63a6cc9f4e5d1c40fec56f6b969b6671f846a39`**. Thirteen Rust files
changed (+1,499/−22). Same dependency pins, lockfiles, worker protocol
version and renderer defaults. The protocol accepts an additional export
format; use matching worker and UI assets. On this disk-limited host the
tracked archive reused the absolute Cargo target, downloaded worker SDK
and verified OCCT cache; Rust source timestamps were refreshed. This
was a clean source run with warm build caches.

`SLICER_INFO_ONLY=1 sh scripts/check35.sh release` passed, including
legacy independent geometry and Firefox and Linux WPE compatibility
paths. See [selected log lines](evidence/release.txt). The private STL
fixtures were absent from the archive so the synthetic preview suite ran.
The default test selection ignored native Vulkan pixels and selection
microbenchmark. Xvfb emitted DRI3 warnings and Firefox warned about
deprecated renderer diagnostics. Toolpath generation and extrusion
checks were deliberately skipped. No G-code was generated. Separate
M3.5 smoke and M4 smoke passed on the matching release assets. The new
configurator was exercised in Chromium. Tests outside Chromium used
the legacy examples.

`sh scripts/check4.sh full` passed in a second tracked archive at
`5f7f1b9cd5f6281566282a2d5cfaa55b2d60f4dd` with the matching release
and allocator distributions. The 360 timing samples include 20 per
action. Draft, committed move, swap and combined fit p95 were 12.5,
34.8, 32.9 and 461.4 ms respectively. Navigation p95 was 1,250.6 ms.
The repeat soak changed by +44 live bytes and zero blocks. `bc9e6ea`
and `bf41950` add the isolated-width assertion, screenshots, nominal
plate and private-field checks. Those tour and reader extensions passed
separately on the same release. The application diff since `b63a6cc`
is empty. Recompute the archived checks with `sh scripts/check4.sh summary`.
Both M3.5 and M4 offline summaries matched the working tree byte for
byte in a fresh archive of `06b7bcb23c2795003cb4b34b412b9e4a58862942`.
The following commit adds this decision and clarifies README export scope.
