# Next milestone · implementation prompt

```text
Work in the existing Part Studio Rust repository. Implement only a private,
bounded “Solid part” vertical slice. M6 is research; its executable files
are disposable and its experimental format is unregistered. Recheck HEAD,
instructions, status, root manifests and README, docs/m6/decision.md,
document.md, references.md, evaluation.md, the M3 attachment/transform
rules, M4.5 projects, M5 registry and current M5.5/follow-up Prepare gates.
Preserve dirty inputs, existing readers, projects and all legacy exports.
Record a baseline and private compatible backup strategy first. Do not
open a real user database during tests. No publication, remote changes,
printer activity, Dagger, external execution or automatic network input.

Work in checkpoints. Record tested revision, commands and discriminating
failures at each one. Use Rust, the existing just workflow locally and in
CI, scripts/verified.sh for native CAD, scripts/worker.sh for the actual
kernel and independent readers. Serialize builds per target. Keep current
Cadrum, OCCT, Dioxus, active renderer, project versions and storage schema.
Stop and request review before a dependency, database or protocol change,
deleting user work or broadening this allowlist. Roll back the isolated
feature if a gate cannot pass. Do not silently relax validation.

1. Contract first. In crates/generators/src add an internal module and
compiled Parameters/Spec registration in lib.rs for Design format 1,
model solid-part version 1. No kernel dependency in headless validation.
Use closed strict variants with stable parameter and feature IDs, separate
labels, presentation order, typed references, one explicit printable
root, one part-local XY plane (RH mm, Z up) and named hole frames.
Use bounded f64 mm/degree/scalar literals and binary + - * / by ID,
typed units, no implicit coercion. Max 64 parameters, 32 steps, one
subtraction with at most four drill placements. Limit sizes, radii,
clearance, transforms, bytes and expression work before geometry.
Use the M6 plate and off-axis fixtures as input examples, define final
field names explicitly; do not auto-import experimental JSON. Keep a
two-consumer fixture as a headless regression for future multiple roots.
Validate inactive, suppressed and trashed inputs. Give codes, JSON
Pointers, source IDs, actual vs expected and a repair. Test duplicate
IDs, unknown fields/versions, bad units, cycles, dangling ports, zero
division, nonfinite results, oversized data, radius and collapsed holes.
Stage insert, update, rewire, suppress, rename, delete, reorder and batch
against an expected revision. Reject atomically; undo/redo restore IDs
on new revisions. No implicit retargeting. Prove a CLI round trip.

2. Exact path. In the generator's kernel module implement Build with
cad-kit and current worker dispatch. Compile explicit dependencies to
a stable order, rebuild fully at first. Center a box or analytic rounded
rectangle on XY, extrude up; use one through cylinder extending 1 mm
past both faces, at one signed offset or a symmetric rectangular pattern.
Hide tools from final roots, BOM and files. Reject unexpected count,
failed cut or unchanged result, with a specific diagnostic. Exercise a
real disjoint common in an isolated test adapter for failure recovery.
Keep f64 exact evaluation, current preview qualities, separate manufacturing
mesh and STEP. Do not promise general validity. Benchmark before enabling
an optional per-worker cache; retain a full-replay switch and test every
cached result against it. Bound memory, clear on replacement and worker
restart. Do not cache kernel pointers in source or UI.

3. Interaction. Add an opt-in Rust editor under crates/studio/src via
the compiled editor map. Use the existing viewport unchanged. Add blank,
edit dimensions, add drill/pattern, inspect dependencies, suppress,
reorder independent rows and undo with keyboard alternatives. Preview
one draft at a time; commit once per Apply/drag. Selection uses named
features and datums. Show failing step, blocked descendants and clearly
label the last good revision. Save accepted intent even after a build
failure. Invalid drafts stay local. Keep every manufacturing action
disabled until current document, revision, request, epoch, job and
inventory match. Simulate late success, trap, timeout and restart. Use
cad-runtime and cad-worker's existing ticket protocol. No new JS runtime.

4. Reuse and persistence. In generators/src/assembly.rs register the
single-root component and validated Anchored frames. Insert a complete
definition snapshot into assembly v2. Two occurrences share a definition;
Make independent affects one. Verify a rotated child follows a hole when
that embedded definition changes and suppression cannot leave a dangling
anchor. BOM counts copies, not tools. Variants/forks are independent
historical snapshots without plans. Reuse catalog CLI validate, generate,
project and prepare paths. Preserve maximum eight project entries including
trash, 1 MiB pretty Design and 9 MiB project. No IDB upgrade: retain strict
transaction, compare exact body plus revision, previous save, backup,
conflict and quota recovery. Use disposable profiles. Verify downgrade
refusal leaves the database unchanged. No source or metadata in loose
manufacturing meshes. Keep backups and full bundles private.

5. Acceptance. Build 100×60×5 plate, underside 0, R4, through Ø4.5 inset
8. Hole centers (±42,±22) become (±52,±22) at width 120. Change only Ø
to 6, suppress/restore pattern, swap blank/tool and undo. Save, restart,
reopen, compare CLI to actual Chromium worker. Rotate an asymmetric
40×24×5 fixture +90° about Z: bore at (11,5) becomes (−5,11).
Reject mirrored, stale and wrong-offset controls even if bounds and
volume agree. Independently check valid one-solid STEP, axes, radii,
through cuts, bounds within 0.0001 mm and volume within 0.001 mm³ of
(w*60−(4−π)*16−4*π*(dia/2)^2)*5. Require closed oriented printable
meshes within 0.05 mm and 0.2% volume. Inspect prepared Core 3MF
membership and poses with existing readers. A width edit or undo must
block old-plan export, require explicit reconciliation and placement,
reset risk acceptance and preserve locks, exclusions, coupon and partial
export restrictions. No automatic repack. Recheck existing just project,
M5 and Prepare tests. Record cold and 20 warm edit timings separately,
browser memory after repeated changes and keyboard-only recovery.

Defer free sketch solving, general CSG and booleans, arbitrary face/edge
references, 3D fillets/chamfers, direct imported-solid editing, linked
libraries, plugins, scripts, AI agents, MCP, viewport extraction and
changes under projects/dioxus-viewport. Later a sketch can produce a
typed profile, a checked frontend can emit the same bounded commands,
and richer kernel history can be tested behind a private adapter.

Stop after the slice and evidence. Deliver a file map, check results,
limitations and rollback. Rollback: disable creation, disable cache,
restore matching CLI/UI/worker and registrations together. Before an
older reader is used, export private new-model backups, retain the
original profile intact and use a separate profile with a compatible
pre-feature backup. Never strip unknown models or rewrite saved data.
```

🎯 Target: repository coding agent (OpenCode). 💡 Each checkpoint tests a
failure that could otherwise leave a plausible but incorrect part.
