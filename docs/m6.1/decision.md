# M6.1 decision · private single-solid studies

**Accept the bounded CLI and read-only Studio path for local digital
studies. Hold public distribution, physical use and unrestricted CAD.**
The same nine operations built the plate, case, bracket, common, rotated
key and ring through ordinary revisioned commands. No example has a
production dispatch path. [Tutorial](tutorial.md) · [Test record](testing.md)
· [Measurements](measurements.md) · [Local ZIP](../../Part-Studio-M6.1.zip)

|Gate|Verdict and limits|
|---|---|
|Document and commands|Pass for the v1 contract tested. One explicit root, ID links, deterministic order, staged edits and bounded undo. History and ID reservations are session-local. No file concurrency guarantee.|
|Exact native geometry|Pass on the analytic corpus. Independent valid one-solid STEP, axes, sections and through cuts. Keep the general validity and crash-containment gates open.|
|Browser execution|Pass in Chromium with the actual worker. Preview, export, rejection, restart and synthetic trap handling exercised. Scheduler late/timeout cases are simulations. No other browser qualification.|
|Projects|Pass v1/v2 exchange and disposable local recovery, including old-reader refusal and preservation. Keep backups private. No database or project migration.|
|Manufacturing|Pass tested loose STEP/STL/3MF and one planned item on both targets. Stale revision blocked through undo. Existing exclusions, locks, coupon, recentering and partial-export rules still apply. No physical qualification.|
|Editor|Ready for bounded M6.2 implementation and usability tests. No feature editor in this release. Keep automatic schema editing, topology selection and live assembly linking disabled.|

## What was measured

Twenty-four generated states per target, twenty-six structural, semantic
and build controls, plus six deliberately wrong geometry comparisons per
target. Local STEP volume in mm³: plate 29613.241156, width 120
35613.241156, Ø6 35365.840735, bypass 35931.327412. Case 25608,
28188 then 35208. Bracket 18803.650459 then 18717.256661 with the same
volume after moving one hole. Ring 1413.716694 then 2035.752040 as
the bore follows the outer diameter from Ø10 to Ø12. The key's bore at
(−5,11) discriminates equal-volume reflections. Geometry files are in the
ZIP. [Open issues and dispositions](upstream/issues.md).

At the reader's six-decimal precision, native and worker STEP bounds,
volumes and cylindrical surface measurements agree across all 24 states.
The largest absolute STEP volume difference from the analytic predictions
was below 0.000001 mm³. The largest relative STL or Core 3MF volume
error was 0.060% rounded. These results cover the named corpus only.

## File map

* `crates/generators/src/solid_part/`: types, expressions, compilation,
  frames, commands, exact kernel adapter and tests. `lib.rs` registers
  one model; `input.rs` checks raw JSON. `crates/parameters` provides
  the model-specific source validation hook. See [schema](schema.json),
  [document](document.md), [commands](commands.md).
* `crates/cad-cli/src/bin/cad*`: authoring, validation, projects and
  Prepare ingress. `cad-kit/src`: build diagnostics and mesh guards;
  `generators/src/prepare/kernel.rs`: same manufacturing checks.
* `crates/studio`, `cad-worker`, `dioxus-parameters`: read-only route,
  raw document checks and generated-form test scope. Existing ticket
  protocol, renderer, dependency pins, project/storage versions and
  staged viewport remain unchanged.
* `examples/solid`, `scripts/*61.*`, `crates/generators/examples/solid61.rs`,
  root justfile and projects workflow: replay, regressions, readers,
  evidence and packaging. [M6.2 editor handoff](editor-handoff.md) ·
  [Evaluation and M6.3 frames](evaluation.md).

## Stop conditions and rollback

Disable new creation on incorrect geometry, inconsistent references,
accepted intent loss, stale downloads, tool leakage, sustained growth
or privacy failure. Preserve private backups of all new-model documents
including trash and previous records. Restore the matching catalog, CLI,
Studio and worker together from `7ea278f130c9d652f1c594d154eff01cc5bbdb5c`.
Keep the original profile intact. Use a separate profile with a compatible
pre-feature backup. Never strip unknown models or rewrite them on refusal.
Retain the matching newer reader for recovery. No push or deployment.
