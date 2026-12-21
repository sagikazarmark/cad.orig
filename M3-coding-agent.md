# M3 — Upgrade the UI libraries and build interactive mechanical assemblies

Execute M3 in the existing Part Studio repository. Deliver working code, tests, examples, measurements and a decision report. Begin with a separately verifiable dependency upgrade, then build the interactive assembly features. Do not stop after planning.

## Goal and acceptance demonstration

A user opens the M2 plate-and-spacers example, attaches each spacer to its corresponding hole, and changes the hole spacing from 48 to 52 mm. The spacers move from X = ±24 to ±26 mm relative to the plate. Changing plate thickness moves them vertically. Dragging or rotating the plate moves the attached parts in all three views without calling OCCT during the gesture. The user can detach a spacer in place, undo, save, reopen, and reproduce the assembly through the CLI. The reference ring remains excluded from manufacturing exports.

Use this demonstration as the primary acceptance test. Make it available as a sample and an automated regression. Keep existing generators usable throughout.

## 0. Establish the baseline

Read repository instructions, README, Cargo manifests and lockfiles, devenv configuration, scripts/ui.sh, scripts/css.py, scripts/check25.sh and relevant tests. Read docs/m2/{document,authoring,migration,dioform,presentation}.md and docs/m2.5, especially decision, testing, rendering, cache, upstream/issues.md and the standalone upstream reproducers. Inspect the code before selecting APIs.

M2.5 archive reference is f4940c7. Record the actual initial commit and dirty state. Preserve newer work, private fixtures and previous evidence. Record baseline failures before upgrading. Write docs/m3/plan.md with milestones, priorities and verification commands. Continue implementation autonomously. Use small commits where available. No remote pushes, publishing, deployment or modifications to upstream repositories. Do not file new issues in this milestone. Record any new upstream findings with standalone reproducers locally.

## 1. P0 — Upgrade all three integrations first

This is an explicit requirement. Make actual dependency and integration changes in Part Studio.

| Dependency | M2.5 starting point | Upgrade source |
|---|---|---|
| Dioform | dioform 0.10.0 with dioxus-field | https://github.com/sagikazarmark/dioform |
| Schemaform | schemaform and schemaform-dioxus 0.9.0 | https://github.com/sagikazarmark/schemaform |
| DaisyUI component kit | dioxus-daisyui-components Git bc4656cef841c87b4483c05aa407de0e34aecf64 | https://github.com/sagikazarmark/dioxus-daisyui-components |

1. Check current registry releases, tags, default branch HEADs, changelogs, manifests, migrations and official examples. Record the actual revisions and current state of the eight linked issues and their associated PRs. A closed issue alone does not establish that the dependency contains the fix.
2. Upgrade the components repository dependency to the newest compatible upstream default-branch commit, pinned to its full SHA. Inspect its new dependency requirements and component APIs. Prefer current compatible stable releases for Dioform and both Schemaform crates. If fixes are only on main or the kit requires unpublished versions, use compatible immutable Git revisions for the relevant family. Verify resolved versions and source identities from Cargo.lock and cargo tree. Avoid duplicate incompatible form, field, or Dioxus types, including identical versions from different sources.
3. Update dioxus-field, Dioxus, primitives, Tailwind, daisyUI, build tooling and related transitive dependencies as required for compatibility. Avoid unrelated blanket updates. Check all affected manifests, CSS discovery, lockfiles, active scripts, examples and CI. Preserve the historical M2.5 measurement fixtures. Keep reproducibility with locked Cargo builds, npm ci and existing Nix/devenv paths. No floating branches, machine-local paths or vendored forks.
4. If the newest combination fails, isolate and document the failure, try supported features or a compatible revision set, and retain the newest verified combination. If a dependency is already current, prove that explicitly. Never silently leave an old pin or claim an unverified upgrade. Continue independent work when blocked.
5. Update application code to use the upgraded APIs. Keep Schemaform in charge of JSON Schema controls, Dioform in charge of fixed typed forms, and the owner's kit plus Tailwind/daisyUI for presentation. Reuse new upstream facilities where they remove local glue. Keep mechanical validation and execution independent of UI libraries.

### Replay the M2.5 issue matrix

Run the old consumer reproducers against the old and selected new dependencies. Adapt examples for renamed APIs while preserving the original behavior under test. Exercise the Studio integration too.

- Dioform #145: typing 1., 1.0, 1.05, negative drafts, caret, blur, cancel, reset and external replacement. #146: parse-blocked submissions, dirty state and export gating.
- Schemaform #89: reactive canonical values, incomplete text, paths and validity through array reorder. #90: absent versus null versus populated objects and JSON round trips. #91: fixed-object layout and presence controls.
- Dioxus DaisyUI Components #65: focus transitions inside NativeSelect. #66: rejected controlled changes must leave DOM and FormData consistent. #67: repeat a camera preset after orbiting with keyboard focus preserved.

For every workaround record keep, simplify or remove, with evidence. Check the serde_json/arbitrary_precision timing decoder, optional-object translation, keyboard/IME handling and external diagnostics. Preserve incomplete edits and stale-export suppression. Test the forms-only app without CAD/GPU and the release Studio build with both themes, narrow viewport, visible focus, correct Tailwind scanning and subpath hosting.

**Checkpoint A:** record before/after pins, upstream links, resolved graph, migration diff, tests, screenshots and payload changes in docs/m3/upgrades.md. Create an independently runnable upgrade checkpoint before mixing in M3 features. Prefer a separate commit. When Git is unavailable, preserve a focused patch. Compare M2.5 → upgraded baseline → M3 separately.

## 2. P0 — Shared rigid transforms and document evolution

Inspect existing cad-kit::Pose, preview::Body, scene encoding, renderer, picking, exports and the assembly v1 editor. cad-kit already applies extrinsic XYZ rotations. The v1 editor restricts placement to Z. Reuse existing math where correct and centralize the shared contract in a kernel-free layer.

- Use right-handed Z-up millimetres. Compute with f64 and convert at rendering boundaries. Define composition, inverse, point/vector transformation, orientation conventions, angle units and local/world semantics. Use stable rigid rotation math internally. Avoid repetitive Euler round trips, scale, shear and reflections.
- Add a versioned assembly representation supporting free XYZ translation and arbitrary 3D orientation, plus attachment-based placement. Prefer the existing Design envelope with assembly model version 2. Keep all existing v1 designs readable in Studio and CLI. Map legacy Z rotation exactly. Document migration and explicit rejection of unknown versions. Preserve stable definition and occurrence IDs.
- Keep print placement distinct from assembly placement. Check the same effective world poses in preview, BVH picking, bounds, STEP, GLB and manifests. Verify STL/3MF use expected print orientations and correct quantities.
- Test noncommuting rotations, inverse round trips, near-singular input, invalid/nonfinite values, transformed picking, repeated instances and legacy exports.

## 3. P0 — Named anchors and deterministic relationships

Give component definitions semantic local coordinate frames derived from validated parameters. Start with plate.left_hole and plate.right_hole at the top face, and washer.bottom_center and washer.top_center. Document the orientation of each frame. Keep anchors independent of tessellation and revision-local face numbers.

Support a free occurrence or one directed attachment per child. Store parent occurrence ID, parent anchor, child anchor and optional rigid offset in the parent anchor frame. For column vectors with anchors mapping anchor-local coordinates into part space, use:

    child_world = parent_world × parent_anchor × offset × inverse(child_anchor)

Define coincident orientation as the initial convention. Explicitly document any opposed-normal mode. Verify the formula analytically with rotated parents, off-centre child anchors and chains at least three levels deep.

Resolve the graph deterministically in shared Rust code used by UI, CLI and worker. Reject cycles, self-attachment, dangling references, missing anchors and invalid poses with actionable field paths and dependency traces. Do not retain stale world transforms after an invalid edit. Keep the last accepted scene visible and disable stale exports.

Support attach, detach preserving world pose, editing an offset and resolving parent changes. Make deletion of a referenced parent explicit and reversible. Define copy, make-independent and reference-only semantics. Preserve hidden versus nonmanufacturing behavior. Do not implement a general constraint solver or persistent CAD face naming.

## 4. P0 — Interactive assembly editor

Integrate the new model into Studio. Use a component tree with linked selection, visibility, attachment status and an inspector. Keep generated recipe parameters in Schemaform and fixed placement/attachment fields in Dioform. Provide discoverable actions to pick a child anchor and target anchor, preview alignment, confirm or cancel. Display frame markers and useful diagnostics without obscuring ordinary selection.

Implement viewport translation handles for each axis and rotation rings for each axis. Support local/world coordinates, snapping, numeric entry and an accessible keyboard/form alternative. Prioritize robust pointer capture, correct DPR and resize handling, camera-gesture arbitration, near-parallel ray cases, and Escape, pointer cancellation and lost capture. Add plane dragging if time permits.

**Interactive placement must stay local until commit.**

- Capture the accepted document, revision and starting pose. Update temporary instance transforms and attached descendants on pointer movement. Synchronize three views while retaining independent cameras. Keep picking and bounds consistent with the displayed preview or deliberately suspend ambiguous operations.
- During drag issue zero worker build requests, rebuild zero solids and upload zero unchanged immutable geometry. Coalesce redraws. Block export of an uncommitted pose. Do not rebuild on camera, hover or selection changes.
- On release validate and commit one logical edit, one undo item and at most one worker build for the accepted placement. Reconcile only the matching revision. A pure placement with warm meshes must reuse exact parts and tessellations. Cancel restores the starting state with no history entry. Protect against selection changes, model switches, late replies and failed commits. Editing an attached child changes its offset or requires explicit detach.
- Test undo/redo of an entire drag, chained motion, linked definition edits and attachment changes. Preserve GPU loss recovery and the M2.5 per-device cache limits.

**Checkpoint B:** demonstrate the plate and spacers workflow end to end before stretching scope.

## 5. P1 — Inspection and imported references

Add a two-point measurement tool with world positions, distance and XYZ deltas. Distinguish mesh-based estimates from analytic anchor measurements. Investigate interference reporting with bounding-box candidate filtering and exact kernel checks on explicit request. Distinguish contact, overlap, separation and unknown. Avoid claiming precise clearance from a bounding box.

Implement a bounded local STEP reference-import path if feasible. Use an original small asymmetric STEP fixture and, if already available, the private UGREEN-85115.step as an optional example. Keep the latter labeled approximate. Place and rotate the reference, define a manual frame and attach a generated part. Exclude references from printable and manufacturing exports. Document units, multi-solid policy, file/resource limits, recovery, missing assets and deterministic CLI asset resolution. Use document-relative or content-addressed assets without absolute machine paths. Never silently upload imported files. Avoid expanding into general CAD editing or designing a load-rated rack.

If P1 work is blocked, retain a focused reproducer and report exactly what remains. Do not sacrifice P0 correctness for it.

## 6. Verification and handoff

Extend the existing native, WASM and Playwright coverage. Run formatting, target-specific Clippy, tests, clean locked release builds and independent geometry verification. Keep historical evidence untouched. Include both WebGL2 and WebGPU, Firefox and WPE where available. Label actual adapters, missing targets and software rendering. Keep Safari/Metal separate from Linux WebKit.

- Replay the seven M2.5 export cases and matched 283-edit workload. Add the attached assembly, a rotated parent, edited spacing, detach/undo and a three-level chain. Reopen browser-saved JSON in a clean CLI process. Independently inspect STEP axes and hole/spacer alignment, GLB poses and 3MF print placements. Include a negative case where geometry would look plausible despite incorrect transforms.
- Record raw bytes and gzip by asset, cold and warm startup, one-bay, shared-clearance and warm-return latency, cache counters, per-device uploads, worker dispatch counts, memory and interaction frame intervals. Use comparable runs and at least 20 samples per key path where feasible. Report median and p95, distinguish input-to-submission from actual display timing.
- Target p95 drag frame intervals below 33 ms on an identified accelerated device. Treat this as a performance goal. Zero unintended builds, stale exports and incorrect transforms are correctness requirements. Check at least 100 gestures for drift and retained memory. Provide a one-command local replay when hardware is unavailable.
- Keep static hosting and CLI independence. Preserve worker/UI pairing and explicit protocol mismatch recovery. Retain private distribution restrictions. Do not claim physical compatibility from digital alignment.

Update README with a five-minute tour. Produce docs/m3/{plan,upgrades,transforms,relationships,editor,testing,benchmarks,decision}.md, sample documents, screenshots and raw evidence. End with the upgrade checkpoint and exact pins, all eight issue outcomes, retained workarounds, completed/blocked matrix, demo commands, measured regressions, remaining limitations and the smallest next task. Include paths to the files needed for independent review. Do not start M4.
