# Decision record · two applications on one CAD foundation

**Accepted by the owner · 2026-12-24.** Applies from M7. This record settles
product direction and dependency rules. Proposed crate names, routes, file
encodings, solver choices and individual example components remain engineering
proposals until their batch tests or review resolve them.

## D1 · Separate configuring from authoring

Both workflows are parametric. Customizer users work with the choices a
component author has exposed. CAD Studio users define how the part is built.
Give each a distinct entry point, primary actions, command scope and editing
state. The initial reference points are [BasicCAD](https://basiccad.xyz)
for local modeling and [MakerWorld Customize](https://makerworld.com/en/makerlab)
for the short path from an existing design to a printable variant.

A single universal editor would force each new tool through both interaction
models. Two independent implementations would duplicate print preparation,
storage and geometry checks. We accept the cost of testing two entry points
and their compatibility path to avoid both problems. Review this decision
if real tasks routinely require switching during a single edit.

## D2 · One repository and workspace, independently runnable applications

Keep the kernel, viewport integration, runtime, worker infrastructure,
headless design contracts, project infrastructure and CLI shared. Both
apps can initially use one distribution and one worker build. Each must
build, boot and finish its primary task without the other's UI package or
served assets. Shared readers may understand both kinds of documents.
The combined catalog may be present for mixed-project compatibility.

The applications depend on shared libraries. A library cannot import an
application. Application-specific forms, commands and undo stacks stay in
their app. A combined launcher may depend on both. Defer separate repositories,
release cadences and tailored worker binaries until size, deployment or
licensing evidence warrants them.

## D3 · Share capabilities through their inputs

Inspect, measure, section, assemble, prepare and export wherever the active
document supports them. Each capability receives the document context,
geometry, permissions and operations it actually uses. A product adapter
supplies labels and specialized controls. A headless adapter resolves model
versions, component eligibility and manufacturing restrictions.

Prepare operates on manufacturing stock and a versioned plan tied to the
accepted source revision. Camera state, isolation, clipping, draft previews
and assembly pose must never silently become bed transforms. Keep independent
export checks even when the UI hides an unavailable action. Reconsider a
shared capability only when the two workflows need incompatible semantics.

## D4 · Explicit, one-way handoff with independent ownership

For eligible generated parts, **Open in CAD Studio** creates a new document.
Preserve the configuration and the source revision where available. Start
with a validated exact base solid and allow native downstream operations.
An unsupported conversion fails visibly and leaves both documents intact.
Do not infer editable history from triangles, silently substitute a reference
or keep an implicit live link. Existing assembly forks, component snapshots
and extraction keep their current meanings.

This trades automatic updates for reproducibility. Evaluate a configurable
generator feature later if users repeatedly rebuild the same downstream
edits. It requires separate approval of dependency versions, references,
failure recovery and update semantics. Automatic reverse conversion of
arbitrary CAD edits is outside scope.

## D5 · Explore portable components through declarative CAD

Keep compiled Rust generators for layout, algorithmic geometry and specialized
validation. A configuration stores values for an installed generator. A
portable template should instead carry its declarative construction and a
curated interface: stable parameter IDs, constraints, defaults and presets.
CAD Studio authors the template; Customizer consumes it on a compatible
runtime without installing a component-specific module.

Test a small plate before defining a general format. Opening its full native
document is intentional authoring, distinct from reconstructing a generator.
Defer executable plugins, a scripting language, a marketplace and OpenSCAD
interchange. Revisit only with concrete failed use cases. Record which
inputs remain runtime-dependent even if the portability experiment succeeds.

## D6 · Sequence investment and retain release safeguards

Resolve coupling first, deliver personal-use components next, then invest in
interactive CAD and interoperability. BasicCAD is a direction for the editing
experience, with no commitment to feature parity. Keep local operation,
private evaluation, explicit backups, opt-in solid editing on existing
routes and existing rights restrictions. A new app name or file format
does not lift a release hold. Review [the current baseline](../m6.45/decision.md)
and [viewport migration](../viewport.md) before changing any gate.

## Amending this record

Append a dated entry with status, owner, evidence, alternatives, consequences,
rollback and the decision it supersedes. Implementation choices consistent
with D1–D6 belong in batch receipts. Escalate a conflict with these decisions
before implementing a divergent design. A successful prototype alone cannot
change the product contract.

## 2026-12-24 · Scope amendment: current applications and formats

**Accepted by the owner during M7.2.** “No need for legacy migration
or any deprecation or backward compatibility.” Applies to remaining
M7–M10 work. Supersedes only the compatibility expectations in D1–D2
and the corresponding batch and runbook instructions. Earlier receipts
describe their actual candidates.

- Update in-tree consumers with their providers. No deprecated aliases,
  compatibility-only forwarding APIs or transition period are required.
- M7.8 can ship the two independent local entry points directly. Omit
  the combined compatibility launcher, redirects and old-link support.
  Exercise routing, reload, recovery and opt-in editing on the active
  entry points. Retain the existing checks while their routes are in use.
- Support the current file contracts across the apps, CLI and worker.
  No new legacy readers, conversions, dual writes or old-reader tests
  are required. For example, the current project writer emits both v1
  (no plans) and v2 (plans); both remain active. Reject unsupported
  inputs without changing accepted state. Preserve the original bytes
  and protect unsaved changes. No destructive migration is authorized.
- Keep current behavioral, safety and performance assertions. When an
  entry point is retired, map its scenarios to current tests and retain
  historical evidence. Restore a matched build with its own disposable
  fixtures for rollback. The owner still reviews new file contracts,
  runtime dependencies, release changes and editing gates.

This removes the maintenance cost of parallel interfaces. Old links,
callers and files may cease to work. A need for a particular historical
reader or route would require a separate request.

## 2026-12-25 · Schedule M9 before completing M8

**Accepted by the owner after M8.3.** Defer M8.4 and M8.5 until a real
component is identified. M7.9 passed and satisfies M9's entry condition.
This changes D6's default order only. Resume at the [brief](receipts/M8.4.md)
when available. Inventing a component would leave the personal-use task
untested. No change to M8 or M10 acceptance, format review or release gates.

## 2026-12-25 · Single current solid-part model version 2

**Approved by the owner after [M9.0](receipts/M9.0.md).** Use v2 for all
solid parts, including standalone designs and embedded components. Keep
the Design, assembly and project envelopes. Store sketches and their
dimensions in the existing ordered history; a published part still needs
a solid root. Keep CAD Studio authoring opt-in. The new roles and feature
semantics justify an explicit version boundary instead of overloading v1.
Reject v1 solids without mutating or converting input. Keep M8.3's
complete matched build for opening old copies in a separate profile.
This resolves the M9.1 format hold only. No new runtime dependency,
kernel fork, change of release restrictions or migration approved.

## 2026-12-25 · M9.4 live solid validation

**Approved by the owner during [M9.4](receipts/M9.4.md).** Carry a
repository-local patch to the pinned Cadrum 0.9.3 binding to expose OCCT's
existing solid validity and closed-shell checks on native and wasm32.
Keep OCCT itself, runtime dependencies, file versions and distribution
restrictions unchanged. This approval covers the validation query only.
