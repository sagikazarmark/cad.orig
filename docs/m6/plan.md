# M6 preregistration · 2026-12-22

Before prototypes or scoring. All runs start from main
`b198b3eb05c6ce83bce57303c3f70d6c493c6ca2` (clean, ahead 15), plus only
the M6 study. Reference review `a331d95db6c013589f27c3e85e5a3f763465f60a`.
No production edits. Reuse verified SDK only. Original synthetic mm, RH Z up.

Hypotheses: ordered instructions with named results and prefix reuse may be
enough; stable typed inputs + independent presentation history may justify
lowering to a DAG if branch savings survive real kernel costs. Pure trees
may win on portability; a graph alone may suffice without a timeline.
Test the two interactive finalists (ordered vs history + dependencies)
against identical geometry and a fresh rebuild. Count source lines,
concepts, compact bytes, work, errors and selection consequences.

Score 1 (poor) to 5 (direct support), weighted average: correctness after
edit 20, comprehensibility 12, error locality 10, persistent references 12,
serialization/migration 8, incremental work 12, Rust/WASM feasibility 8,
future sketch fit 5, UI simplicity 7, structured agent edits 6. Reweight
equally and double simplicity criteria (comprehension, serialization, UI).
Data loss, silently wrong solids or nondeterministic replay veto any score.

* Center 100×60×5 at Z=0 bottom, R4 profile and vertical fillet, overcut
  Ø4.5 at ±(width/2−8), ±22. W120, Ø6, suppress/restore,
  swap independent definitions and undo, serialize/restart/repeat.
  Separate +90° asymmetric off-axis cut, shared blank with two independent
  bores. Edit one bore; untouched sibling should stay cached. Scale both
  history length and fanout. Test empty Boolean, recovery, late completion.
* Independent STEP: valid, one solid per root, bounds, axial centers,
  radii, through depth within 0.0001 mm, axis components within 1e-6,
  volume within 0.001 mm³ of
  `(W*60-(4-pi)*16-4*pi*(D/2)^2)*5` (omit holes if suppressed).
  STL closed, one component, corresponding dimensions within 0.05 mm,
  positive volume within 0.2%. Reject wrong inset, stale diameter and
  reflected control even with identical bounds/volume. Compare incremental
  to full at every step including location-sensitive geometry and errors.
* Check strict reads, round trips, malformed versions/IDs/units/graphs,
  budgets, geometric limits, stale revisions. Probe edge sets vs singles,
  edit, reorder, split, vanished edge, deletion. No nearest-match healing.
* Native release and real worker kernel where available; separate process
  startup from warm edits (20 cycles, median and nearest-rank p95), record
  cache work, calls, meshes, memory, handles and environment. Archive raw
  observations; distinguish observed failures, unavailable APIs and inference.
  Any deviation or missing proof stays explicit at decision.
