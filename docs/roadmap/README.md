# Customizer and CAD Studio · M7–M10

**M7, M8.0–M8.3 and [M9](receipts/M9.8.md#final-verification) passed
for private engineering.** Try the [CAD Studio walkthrough](solid-v2.md#constrain-a-drawing).
M8.4–M8.5 are deferred pending the [owner's component brief](receipts/M8.4.md).
M10 requires M8.5. Start with
[the decision record](decisions.md), then use the [execution runbook](execution.md)
and [batch ledger](status.md). The baseline for the file references below is
`ec73ab6`. Recheck them against the checkout at the start of each batch.

The [owner's scope amendment](decisions.md#2026-12-24--scope-amendment-current-applications-and-formats)
applies from M7.2 onward. Update all current callers together. No legacy
migrations, deprecation period or backward compatibility are required.

## Four coupling points at the start of M7

| At `ec73ab6` | Change first | Evidence required before new product work |
|---|---|---|
| [PRODUCT.md](../../PRODUCT.md) previously gave three tasks equal weight in one product. | The brief now assigns a primary job to each app. Assembly, inspection and Prepare are shared capabilities. M7.0 records the existing behavior separately. | A task can be assigned to one app or to a shared capability. Target features are clearly distinguished from current routes. |
| [generators](../../crates/generators/src/lib.rs) owns the catalog, solids, assembly resolution, project rules and print planning. | M7.1–7.5 isolate inputs, planning, projects, solids, assemblies and catalog composition in dependency order. | Each domain tests without the product catalog. Compatibility fixtures pass through the composed registry, CLI and worker. |
| `crates/studio/src/prepare.rs` receives the assembly editor and recognizes Gridfinity. | M7.6 supplies a revision-bound preparation session, generic labels and explicit save/export operations. M7.1 separates manufacturing policy from packing. | The same workspace runs with a test host, a configured part and a modeled part. No editing session is required. Restricted parts stay restricted. |
| `crates/studio/src/main.rs` selects families, edits documents, routes commands and manages session lifetime. | M7.7 moves editing behavior into the owning workspace. M7.8 builds and boots the two apps separately. | A new family requires no shared shell change. Each app runs with the other app's UI absent. |

See the [current application boundaries](separation.md) and
[separation gate](receipts/M7.9.md) for the implementation and evidence.

## Delivery order

| Milestone | Outcome the owner can try | Entry condition |
|---|---|---|
| [M7 · Separate the applications](m7.md) | Open existing work in the appropriate app. Inspect and prepare it with the other app absent. | Begin at M7.0. |
| [M8 · Finish the Customizer workflow](m8.md) | Configure a real component, save variants, make a plate, revise a dimension and print a new arrangement. | M7 passed. First product priority. |
| [M9 · Extend CAD Studio](m9.md) | Sketch and constrain a profile, form a solid, cut it, finish selected edges and revise upstream dimensions. | M7 passed. Schedule after M8 by default. |
| [M10 · Exchange designs](m10.md) | Open an independent generated solid in CAD, then author and reopen a portable customizable plate. | M8 and M9 passed for the integrated milestone. |

The order expresses priority. M9 has no technical dependency on M8's
catalog features. If the owner changes priorities, M9 can follow M7 directly.
M10 has two separate proofs: a frozen solid preserves shape; a template
preserves editable intent. Neither requires solving the other by inference.

## Scope and evidence

- One Rust workspace, local browser execution, matched worker and native
  CLI. Preserve the existing viewport integration. Keep the existing private
  release hold, [distribution constraints](../m1/distribution.md) and
  [manual checks](../m6.46/acceptance.md) visible throughout.
- Use one reviewable batch by default. **M7.0 is the first execution request.**
  Every batch describes work, an observable exit test and its dependencies.
  The runbook supplies shared regression checks and subagent ownership rules.
- Planned milestones authorize neither deployment nor changes to a user's
  stored projects. An engineering pass on synthetic files says nothing about
  physical fit, load capacity, slicer compatibility beyond tested cases or
  permission to redistribute.
- Record implementation findings alongside the batch that produced them.
  Preserve previous milestones as evidence for their exact builds. Reproduce
  current behavior before relying on an old test or benchmark.
