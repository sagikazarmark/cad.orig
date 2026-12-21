# M4.5 · local project decision

**Go for the tested private Chromium workflow.** Wait for the save
acknowledgement and keep a separate private backup. This decision covers
software behavior on the synthetic cases. No mechanical approval,
redistribution, publication, deployment or viewport migration.
[Distribution restrictions](../m1/distribution.md) remain in force.

[Five-minute demo](demo.md) · [Recovery](recovery.md) · [Format and CLI](format.md) ·
[Replay](testing.md) · [Measurements](measurements.md) · [Upstream](upstream/issues.md)

## What supports this decision

* **Independence.** A real Studio session created Rack experiments with
  the two-bay Nominal, Tight and Loose fit inputs, compared them, and
  materialized Loose. The rail moved +5 mm in X. Changing the source fit
  record left the fork unchanged. Closing Chromium after acknowledgement
  and returning on the same origin recovered all four documents and the
  active fork. A second pair, same-name variants, source removal, restore
  and undo kept document identities separate. [Desktop](evidence/compare.png)
  · [Narrow](evidence/narrow.png).
* **Recovery.** Real IDB transactions, two writers, deferred IDB callbacks
  and a held preview reply exercised ordering. A stale writer could
  neither replace nor recreate a removed project. Conflict recovery
  produced a different local ID. An aborted transaction followed by
  termination of the disposable browser preserved the acknowledged
  state. The previous save opened deliberately in a separate session.
  Quota, blocked storage, malformed and future inputs exercised rescue
  and refusal paths. A valid input remained recoverable after a kernel
  rejection. The acceptance boundary is editor validation.
* **Exchange.** Both round-trip directions compared parsed project data
  excluding only the new local identifier. A fresh-profile import then
  supplied the active inputs for native and browser jobs. Independent
  readers matched the shifted fork's five solids and nominal coupon's
  four bodies. The private backup retained the inactive synthetic STEP;
  the coupon package excluded it. [Reader results](evidence/geometry.json).
* **Bounded session.** The 1,000-action profile met the predeclared
  allocation thresholds, retained one viewport and showed a constant
  upload count. The current and previous record stayed bounded despite
  fluctuating browser storage usage. Reopening and explicit removal
  passed. See the [limits of these observations](measurements.md).

## Implementation boundary

`generators::project` owns the pure model, catalog validation and v1
migration. Both the CLI and Studio use this module without a new SDK.
The Studio controller updates committed inputs synchronously and
serializes the bounded project after coalescing. A write captures its
project ID and edit serial. Transitions to another project are locked
while writing. A newer serial requires another save. The IDB transaction
compares both the expected storage revision and body before replacing
anything. The reader epoch and editor import token invalidate superseded
reads. `Editor::reset` and the keyed form clear history and selection.
Each switch commits a new worker ticket even when designs are equal.
Existing engine epoch/request/revision checks, the manifest comparison
and draft gate protect geometry exports. Only the active Design reaches
CAD. The manufacturing code never receives the project.

The cost of one inspectable JSON format is repeated embedded data and
whole-body writes on flush. Trash and even a recent switch can consume
recovery space. No version browser or automatic merge. A browser clear,
eviction or disk failure can remove every local revision. The saved
indicator reflects this tab's completed transaction; another tab can
subsequently change the database. Use a dedicated origin and trusted
inputs. No encrypted vault or secure deletion guarantee.

## Scope of verification

Baseline and criteria: [plan](plan.md). The installed distribution passed
live M4 smoke before the UI changes. The new shell includes just.
The historical `just summary` output matched before and after the
implementation. It provides no live correctness evidence. See
[selected local results and asset hashes](evidence/tests.txt).

The M4 full configurator run passed again after the startup fix:
27 tour actions, 12 default contacts with zero unresolved, the six
native/worker cases, coupon privacy audit, slicer import, 32-occurrence
scale cases, cancellation controls, a separate 1,000-action profile
(+41 live bytes and zero additional blocks at equal history depth)
and all 360 timed actions. The M3.5 release gate passed on a tracked
archive of `54134fc` using the shared Cargo target and a separate worker cache.
The archive excludes private STL fixtures. The synthetic preview suite
ran with the documented exclusions. Two optional Vulkan tests (`pixels`
and `selection_cost`) remained ignored. Slicer checks used information
mode, omitting toolpaths. The isolated timing repeat measured a 469 ms
p95 for reference-heavy saves. During concurrent checks the longest
observed acknowledgement took 1.05 seconds.

An additional Firefox check found that opening Projects during startup
could cancel auto-restore. The project still appeared in the list. A
delayed Chromium startup read reproduced this on the first candidate.
Studio now refreshes the list independently of restoring the saved
document. A later selection or edit still cancels the pending restore.
Firefox 160.0.1 passed after this change: the same private backup survived
a browser restart, a stale tab could download a rescue, and the winning
reorder survived reload.

WPE WebKit 27.2 passed `just project-webkit` twice on Linux. Each run
used a fresh profile. The initial backup matched after a restart. A
stale tab recovered its own selection by download without changing the
winning tab's saved order. A second restart preserved the complete
winning backup, storage revision and previous save.

No hosted CI run, physical power interruption, real disk exhaustion,
hardware input-to-photon measurement, printer, private part, Safari,
system IME, screen reader or attended usability review. The complete
project suite used Chromium. Firefox and WPE WebKit project checks
covered restart and conflicts. Reopen this decision for lost acknowledged data,
silent overwrite, a stale export, leaked source or sustained growth.

**Smallest next check:** test the same restart and conflict sequence in
Safari on macOS before extending the decision to Safari.
