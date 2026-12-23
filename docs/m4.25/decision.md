# M4.25 decision · 2026-12-21

> **Archived decision.** This evaluation preceded the [registry migration](../viewport.md).
> The local candidate and its recipes are available in a [historical checkout](../viewport.md#historical-checkouts).

At M4.25 we kept the viewport as a local extraction candidate and left
production on the original crates. The copy worked by itself and in
disposable Studio builds. Performance parity remained open.

|Question|Verdict|Basis|
|---|---|---|
|Can the directory stand alone?|**Yes, locally.**|The `projects/dioxus-viewport` workspace passed `just check` outside this checkout, including a production Web demo and Cargo verification of all three packages. A separate two-dependency consumer resolved its own lock and rendered the indexed triangle.|
|Can Studio use these APIs?|**Yes, in the disposable integration.**|A single core served the UI and worker. The original CLI and editor code worked with manifest aliases, explicit compatibility features and renamed optimization overrides. Release tests covered real devices, loss, worker recovery, motion, saving and exports.|
|Migrate now?|**No.**|WebGL2 motion passed. Both builds missed 33 ms on virtual WebGPU. The width-edit p95 increase repeated in both orders and the cross-check. Three-view selection varied by run. Physical presentation remains unverified. Keep the existing backend defaults.|
|Publish or deploy?|**No.**|Names are provisional. Resolve inherited licensing, bundle notices, minimum compiler coverage, hosted CI and repository ownership first. Deployment is disabled; no public demo or registry release.|

## Engineering decisions

1. **Keep the opt-in allocator in the application.** The [browser
   experiment](profiling.md) found a usable alternative in `stats_alloc`.
   It matched the successful-allocation control but counts requests before
   knowing whether they succeeded. Keep the current meter and short
   stack probe. No profiling library, toolbar or allocator in the viewport.
2. **Keep the typed-parameter adapter internal.** The reusable form and
   schema mechanisms already live upstream. Version policy, numeric draft
   handling, placement and validation remain application decisions.
   [Ownership and second-consumer test](parameters.md).

## Handoff

- [Naming and project conventions](conventions.md) · [copy map, license
  review and cutover checklist](architecture.md) · [upstream issues](upstream/issues.md).
- [Tests, commands and omissions](testing.md) · [measurements and
  investigation](measurements.md) · [raw evidence](evidence/).
- `just summary` rechecks the historical M3.5 and M4 reports plus both new
  run orders, offline. `just standalone` and `just external-consumer`
  exercise tracked candidate files. `just disposable-integration` builds
  the two application trees from committed sources outside the checkout.

Before any switch, isolate the width-edit cost, rerun paired gates, and
perform the [physical display replay](../m3.5/testing.md#physical-display-replay-and-capture).
Then review release rights and every source difference accumulated since
the copy. Keep the original application, worker, lock and export readers
together as the rollback point. Today rollback only requires discarding
the disposable builds. No application edits or data conversions to undo.

## What stays local

The candidate uses provisional `dioxus-viewport`, `dioxus-viewport-core` and
`dioxus-viewport-wgpu` names. The original measurements predate the
shared prefix on the two lower layers. The three original directories, parent Cargo
files and historical reports are unchanged. The nested project includes
its own development shell, workflows and unpublished demo.
The follow-up `dioxus-viewport-three-d` experiment is unpublished and
excluded from the default build. The M4.25 measurements and migration
decision concern the original wgpu path.
Copy that directory alone if a later handoff is authorized. The parent
reports, experiment scripts and disposable applications stay here.
No new upstream defect was independently confirmed. The three existing
binding reports remain open; no duplicate was filed.
