# M7.0 · Projects and solids

Reference: `ec73ab67600ce0512d3857f13c5cbd013ab6f019`. Run the
[headless integration tests](../../crates/generators/tests/documents7.rs)
from the repository root:

```sh
devenv shell cargo test --locked --release -p generators --test documents7
```

The target also runs under `just studio-contract` and `just solid-contract`.
Cargo reports each case separately. Inputs are checked-in [examples](../../examples/)
and mutations in memory; no browser, worker, project store or generated files
are required. Reopening means serializing the whole project, parsing it with
`Project::parse` and comparing typed values. This permits JSON formatting and
number normalization. The tests compare diff lines exactly, including their
order, unit suffixes and trailing spaces on unitless lines.

## What the new cases pin

| Test name prefix | Inputs and observations |
|---|---|
| `rack_and_gridfinity` | `rack.cadproject.json` and `gridfinity.cadproject.json` each reopen as v1 with four live documents. Rack opens the assembly fork of Loose revision 2; both variants point to Nominal revision 1. Gridfinity opens the layout, followed in storage by bin, baseplate and bin. Reversing bays and swapping bins produce separate `/bay_order` and `/bin_order` entries, ID-based leaf changes, tenths converted to mm and height in U. Cross-model comparison fails. |
| `mixed_project_keeps` | Start from the planned layout in `prepare-a1.cadproject.json`, derive an assembly fork, add `solid/plate.json`, then derive a solid variant. Move the variant first. Editing the source advances it to revision 2; an identical commit leaves it there. Trashing the active source selects the variant. Its revision-1 origin survives even with both sources in trash. Restore preserves the edited plate and planned layout without changing selection. |
| `mixed_project_version` | Only the layout has a plan. Its presence in trash still requires v2. Deleting the last plan gives v1; saving it again gives v2. Both version mismatches fail. A height edit makes the retained plan stale. Reopening preserves it; trying to save it again fails without changing the project. |
| `mixed_project_rejects_bad_origins` | With the variant active, test both inactive and trashed entries. Reject a future plan revision, overlapping Gridfinity bins, missing solid root and blank legacy occurrence name with exact document paths. A valid `mount.json` migrates to assembly v2 even in trash. Reject an origin cycle, future revision, cross-model variant and invalid fork. |
| `mixed_project_rejects_bad_first` | An invalid first solid leaves the project unchanged. Four additional rings fill the eight slots; trashing one still leaves no room for another variant. |
| `pending_edit` | `solid/width.apply.json` is valid for the captured source. Switching to an identical document, changing only project ID or advancing only document revision rejects publication and preserves the target and session history. The original accepts the edit once, at project document revision 2 with one undo entry. |
| `invalid_solid_files` | `solid/invalid/duplicate.json` fails raw preflight at `/parameters/history` (`doc.duplicate`). `cycle.json` and `future.json` fail solid open at `/parameters/0` (`graph.cycle`) and `/model_version` (`model.version`). A valid mount opened as a solid gives `/model` (`model.unknown`). All are errors. |
| `plate_replay` | Rebuild from `solid/plate.replay.json`, compare with `plate.json`, then apply all eight `plate.edits.json` commands in a fresh session. Check revision, linked x and pitch, diameter, geometry-change flags, suppression and restoration, `/history_order` diff, rename, undo and redo. The 12 construction frames include four tool entries at (±42, ±22, −1) mm, moving to x = ±52. Suppression leaves two frames and produces `ref.missing` at `/root` for the lost member. |
| `ring_replay` | Likewise rebuild `ring.json` from `ring.replay.json`. `ring.edits.json` changes the linked inner diameter from 10 to 12 mm. Check all six affected IDs, the five construction frames and the bore at (0, 0, −1) mm. Reusing the command gives `edit.revision` at `/expected_revision` with source and history intact. |

Both replay cases check exact frame names, origins and axes for the
unsuppressed designs. These fixtures use integer translations and identity
axes. Each case also pins one complete versioned `part:v1:` assembly anchor
and its translation across edits (`holes.tool/array/1/1` and `ring.tool/bore`).
These keys can be persisted by an attachment. A construction frame describes
the producing operation; it does not prove that a face or even a solid survives.

## Existing coverage and remaining checks

The following is a source trace. Use the batch receipt for current run results.

- **Project domain.** [Project tests](../../crates/generators/src/project/tests.rs)
  cover historical forks, last-live protection, wrong-source plan saves,
  limits, v1 migration, STEP redaction and escaped payloads. [Gridfinity
  tests](../../crates/generators/src/gridfinity/tests.rs) check bin identity
  after removal. `project.rs` calls catalog validation and migration in
  `checked`, materialization in `derive`, eligibility in `parse` and ordered
  metadata plus schema in `compare`. The suite uses today's real catalog.
  It does not simulate a supported historical layout whose expansion now fails.
- **Project exchange and storage.** `just project-native` runs
  [native45.py](../../scripts/native45.py) for CLI validation, packing,
  extraction, refused overwrites and invalid trash. `just m5-check` includes
  [native5.py](../../scripts/native5.py) for all four Gridfinity extractions.
  [Studio save coordination](../../crates/studio/src/projects.rs) tracks
  pending edits; [store.js](../../crates/studio/src/store.js) compares both
  stored body and storage revision in an IndexedDB transaction. `just
  project-browser` runs [projects45.mjs](../../scripts/projects45.mjs):
  its story covers rack variants, restore and mixed imports; `failures()`
  tests late replies, quota, abort, rescue backup, conflict and recovery.
  These require a matched build and fresh profile. Headless rejection tests
  cannot verify local durability or a two-tab race. The exact four-document
  Rust mixture has no CLI/browser round trip in this target.
- **Solid domain.** [Solid tests](../../crates/generators/src/solid_part/tests.rs)
  cover expression rules, graph and work limits, snapshots and shared inputs;
  [editing tests](../../crates/generators/src/solid_part/editing.rs) cover
  mount changes, revision exhaustion and first-part transactions. `Document::open`
  calls catalog validation. `editing::accept` stages a project clone before
  checking authority. [Assembly tests](../../crates/generators/src/assembly/v2/tests.rs)
  cover an attached plate and refusal when its frame disappears. The new
  cases sample persisted anchor suffixes; they do not enumerate all chains,
  test actual UI cancellation or inspect a kernel cache.
- **Geometry and worker.** The separate sequence `just solid-replay DIR`,
  `just solid-native DIR`, `just solid-worker DIR`, `just solid-readers DIR`
  uses a single fresh run directory. [solid61.py](../../scripts/solid61.py)
  replays the CLI corpus and checks native rejection codes.
  [solid61.mjs](../../scripts/solid61.mjs) drives worker builds and exports.
  [verify61.py](../../scripts/verify61.py) measures STEP bounds and axes
  (0.0001 mm), volume (absolute error below 0.001 mm³), mesh bounds
  (0.05 mm) and mesh volume (relative error below 0.002), with material
  probes and negative controls. `solid-worker` also runs
  [storage61.mjs](../../scripts/storage61.mjs). Both storage scripts depend
  on selectors such as `#projects`, `#library` and `#save-status`; a selector
  failure can prevent later assertions from running. Headless replay alone
  establishes neither accepted kernel geometry nor worker/export parity.
