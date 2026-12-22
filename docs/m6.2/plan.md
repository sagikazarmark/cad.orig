# M6.2 · interactive single solids

Start clean `main` 2e53da95c5c07abf3579f61cd8ca0f7a2687cca7.
No AGENTS.md found. Use the root devenv, just, locked Cargo/npm,
verified native and Podman SDK paths. Separate archived summaries from
live baseline and candidate runs. Use disposable profiles and scratch
builds (less than 2 GiB free on the checkout volume after baseline).
Preserve experiments, contracts, reader, catalog defaults and viewport.

## Order and evidence contract

1. Rust tests: `solid_part::Session` stages commands including undo/redo,
   `Design::new` and project add/commit/limits before synchronous publication
   against project, active document, revision and mount generation. Reject
   stale, invalid, exhausted and over-budget attempts without allocating or
   mutating history. Empty stays local; the first valid primitive opens r0
   with no undo. Check scheduler switch, delayed export, rejection, timeout
   and restart separately. Test save serials against newer edits.
2. Opt in through `?parts` in Studio main, retain read-only fallback.
   Bind the projects desk, library CAS, runtime and existing worker/viewport.
   Start with primitive → edit → local save/reopen → download, then plate.
   Record initial Design and actual commands per session outside storage.
   Exercise all nine operations, typed operands and local dimensions, sharing,
   promotion, detach, delete, reorder, root, suppression and branch. Use
   compiler/parser and existing budgets. No automatic GC or special builds.
3. Chromium journeys from blank via rendered controls only. Separately run
   every [handoff row](../m6.1/editor-handoff.md) with plate/common fixtures:
   switch/late work, `width /`, Escape/IME/Tab, 120mm affected set,
   `ref.missing`, frame removal, tool focus, empty common and repair before
   and after reopen, stale plan after undo. Capture keyboard runs at 1440
   and 390 px, review screenshots. Inject storage and worker failures
   separately. Retain private rescue and retry. Check Prepare review and
   changed inventory, placement rules with parent tests, Firefox smoke.
4. Fresh CLI prefix replay versus captured intent and worker. Use M6.1
   readers on actual loose and planned files. Check one valid STEP solid,
   local bounds (0.0001 mm), volume (0.001 mm³), axes, sections, cuts;
   print pose, oriented closed mesh, Core membership/privacy, dimensions
   (0.05 mm) and volume (0.2%). Include stale and reflected controls.
5. Release timings: cold separately; 20+ warm median and nearest-rank p95.
   Targets on software Chromium: input to frame proxy ≤100 ms, commit/undo
   to matching frame ≤500 ms, local durable acknowledgement ≤750 ms.
   Compare worker phases against live M6.1, count rapid jobs and test 32
   features. Soak 1,000 cycles after warm-up; compare equivalent checkpoints
   for allocator live bytes, capacity, history, pending and viewport counters.
   Investigate sustained growth, distinguish capacity from live objects.
6. Parent just regressions, upstream ledger, tutorial, attended script
   (open without participants), evidence ZIP, extract/check and release
   verdicts. No external writes except verified new public-safe bugs.

## Independent expectations fixed before creation

* Rounded R4 plate: 5(60W−16(4−π)−πd²) mm³, W=100→120,
  d=4.5→6, omit last term on bypass. Through centers (±(W/2−8),±22).
* Case: 1500W−27(W−2t)(50−2t), W=80→90, t=2→3;
  floor z=3, open top. 25608, 28188, 35208 mm³.
* Bracket positive octant, overlapping foot/web V=19000−10π(d/2)²,
  d=5→6. Z at (45→42,20), X at (20,28).
* Original offset rectangular window: 48×32×6 stock, 12×8 through
  from a 10 high box at (9,−5,−2), then move to (−7,−5,−2).
  V=8640 mm³ both times. Probe both centers and window boundaries at
  several heights; mirrored and stale answers must fail.

Disable affected functionality on wrong geometry, inconsistent references,
lost intent, stale authorization, tool leakage, sustained unbounded growth
or privacy failure. Remove the opt-in to roll back to read-only with the
matching M6.1 worker. Keep unknown data untouched. Private digital study
only; [distribution hold](../m1/distribution.md). Stop at M6.2.
