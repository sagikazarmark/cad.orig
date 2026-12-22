# M6.2 decision · interactive single solids

**Keep the editor opt-in for private digital studies. Hold default
enablement, public distribution and physical qualification.** The
creation evidence supports a limited trial. Nobody has completed the
[attended exercise](tutorial.md) yet.

[Start a plate](tutorial.md) · [Transactions](transactions.md) ·
[Test record](testing.md) · [Performance](measurements.md) ·
[Handoff matrix](handoff.md) · [Local ZIP](../../Part-Studio-M6.2.zip)

|Gate|Verdict|
|---|---|
|Creation and editing|Pass on the named corpus. Four blank builds, 41 captured states, 33 accepted commands and eight initial/reopened states. The nine operations use the existing v1 types. Intersection also exercised separately. No fixture path in the blank journeys.|
|Command and project integrity|Pass for tested boundaries. Stage both before publishing. Failed direct actions, invalid dimensions, full document list, stale authority and exhausted project revision preserve prior state. First solid is the non-undoable baseline. Switching resets undo.|
|Storage and recovery|Pass locally. Aborted write, rescue, retry, delayed acknowledgement, two-tab conflict and save as copy, failed-source backup and reopen, session cap and rollback through the M6.1 reader. No schema migration. Local storage can still be cleared.|
|Worker and stale work|Pass in software Chromium. Verified real empty Boolean, last-valid label, Undo, repair, late preview, late artifact, restart and timeout. Trap was simulated. No claim of general kernel fault containment.|
|Keyboard and usability|Automated handoff passed at 1440 and 390 px. Real participant, screen reader and OS input-method qualification remain open. Long narrow forms and repetitive labels need observation.|
|Other browsers|Firefox 160.0.1 with geckodriver 0.37.1 under Xvfb created and changed a box to 7500 mm³ and presented revision 2. Headless WebGL failed. No full Firefox, WebKit or hardware GPU qualification.|
|Digital manufacture|Pass for the measured STEP, STL and Core 3MF files and saved plate poses. Plans required explicit review after a change and after equal-geometry Undo. No new slicer certification, machine control, material or fit claim.|
|Interactive cost|Measured input, frame and save p95s passed on this host. No sustained growth observed over 1,000 switch/repair cycles and another 1,000 full-history edits. See [retention results](measurements.md) for scope. Keep the existing bounds.|
|Parent contracts|Pass for the recorded live and offline checks. No change to protocol, kernel implementation, renderer, extracted workspaces, dependency pins, saved formats or Prepare rules.|

## What the files establish

The keyboard runs add 28 fixture states, 20 accepted commands. All 69
states matched fresh CLI source/behavior checks. The six expected failures
were the empty intersection and its repeat and reopen, once per size.
There were **63 successful states per target**: 378 loose files and four
planned files across Chromium and native. OCP reported equal bounds,
centroids, axes, face counts and volumes across targets at reader precision.
Maximum absolute STEP volume error was below 0.000001 mm³. Maximum
relative loose mesh volume error was below 0.001%. There were 1,178
point classifications across both targets. File readers use the
[predeclared expectations](plan.md) independently of the source model.

|Part|Measured STEP volume in mm³ and distinguishing check|
|---|---|
|R4 plate, 5 thick|29613.241156 → 35613.241156 → 35365.840735 → 35931.327412 on bypass. Four through bores move from X ±42 to ±52 and change from Ø4.5 to Ø6.|
|Open case|25608 → 28188 → 35208. Floor stays at 3; wall changes from 2 to 3.|
|Right-angle bracket|18803.650459 → 18717.256661. Z bore moves from X=45 to 42 with no volume change; orthogonal bore stays at Y=20, Z=28.|
|Offset window|8640 both times. Opening center moves from (9,−5) to (−7,−5). Stale and mirror expectations fail.|
|Intersection fixture|500 at shift 5, `build.empty` at 20, then 500 after repair.|

In the plate backups the v2 plan matched document revision 2, remained
at 2 while the source advanced through 3 and 4, then matched 4 only after
review and save. Both exportable plans placed one item at (128,128,0)
on the nominal 256 bed, bounds (68,98,0)–(188,158,5). Changed inventory
required placement. The CLI blocked both stale backups. Keep existing
coupon, locking, exclusion, partial-output and import-risk checks.

## Limits, ownership and rollback

* `crates/generators/src/solid_part/editing.rs` stages the command and
  project against current authority. `crates/studio/src/part.rs` and
  `part/operations.rs` own the form and translate user choices to edits.
  `main.rs`, `projects.rs` and `web/studio.css` host the optional workspace.
  `cad-runtime` clears fallback on open. See `scripts/*62.*`, `justfile`
  and the projects workflow for local and CI checks.
* Use distinct operands for intersections. A repeated handle can return
  a [Cadrum Boolean error](upstream/issues.md). Export stays blocked;
  repair or Undo. No special-case kernel branch or external filing.
* Disable authoring on incorrect geometry, reference inconsistency,
  silent loss, stale authorization, tool leakage, sustained growth or
  a privacy failure. Remove `parts` and `new` for the read-only view.
  Preserve backups, trash and recovery records. For full rollback restore
  matching Studio, worker and CLI from
  `2e53da95c5c07abf3579f61cd8ca0f7a2687cca7` on a separate origin or
  profile. Never rewrite unknown data. Preserve the newer reader.
* [Distribution hold](../m1/distribution.md) unchanged. No assembly
  expansion, upstream changes, push, publication, deployment or toolpaths.
