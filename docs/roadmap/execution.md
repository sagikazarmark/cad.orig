# Coding agent runbook

## Copy this instruction into a coding agent with subagent support

```text
Act as implementation lead in this Rust CAD repository. Execute scope: M7.0.
Read docs/roadmap/README.md, decisions.md, execution.md and status.md in
that directory, PRODUCT.md, and the relevant milestone file. Follow the
repository's current instructions. Verify prerequisites against the checkout.
Use subagents for independent investigations, disjoint implementation or
tests, and an independent review. Own integration, actual verification and
the ledger yourself. Keep each batch buildable. Implement only the selected
scope, respect the stated gates, and stop at its end or at a blocker.
Record results, unrun checks, risks, rollback and the next allowed batch in
the repository. Do not publish, deploy, push or modify personal data.
Report the outcome and receipt path. Do not begin the next scope.
```

**Target:** a repository coding agent that can delegate and run local tools.
Paste as written for the first run. On later runs replace only `M7.0` in the
instruction with one batch ID, a consecutive range such as `M7.1–M7.2`,
one milestone such as `M8`, or `next`. A whole milestone still runs as
sequential batches with receipts. `next` means the first unfinished batch
in the [ledger](status.md) in default order. Resume interrupted work before
starting anything new. Do not silently skip a blocked batch.

## Lead responsibilities

1. **Check the starting state.** Read the last receipt, applicable decision
   records and current diff. Verify dependency exits and local prerequisites.
   Record the starting revision and any uncommitted inputs. Protect unrelated
   work. Never reset, replace or clean the user's checkout, browser profiles
   or backups. Do not assume a commit or worktree is required.
2. **Choose a reviewable unit.** Default to one ledger row. For a large
   row, append named substeps and evidence to its receipt. Keep the parent
   `in progress` until every exit criterion passes. Stop after a safe
   checkpoint if the remaining work cannot be integrated in this run.
3. **Delegate deliberately.** Supply the exact batch, accepted decisions,
   paths the subagent may edit, expected behavior, tests, forbidden changes
   and return format. Start independent tasks together. Settle interfaces
   before assigning dependent edits. No recursive delegation. If subagents
   are unavailable, disclose that and obtain approval for a solo run before
   starting implementation.
4. **Integrate serially.** The lead owns shared manifests, `Cargo.lock`,
   public API changes, registry wiring, build scripts, `justfile`, routing,
   ledger and receipts unless explicitly reassigned to one writer. Avoid
   simultaneous writes to generated assets, `dist/`, shared result paths,
   worker caches or a browser profile. Check every subagent diff and resolve
   contradictions. Run the integrated checks yourself.
5. **Review and close.** Give a separate reviewer read-only access to the
   integrated diff and original exit criteria. Require concrete findings
   with file locations, failure cases and missing evidence. Fix and rerun
   affected tests. Update the ledger and receipt before continuing. For
   range or milestone scope continue only while prerequisites pass.

## Subagent assignments

Pick only the roles useful for the selected batch. An investigator or
reviewer can work without editing code. Keep one writer per file.

| Scope | Independent work | Lead integration and review focus |
|---|---|---|
| M7.0 | A traces Cargo and feature edges; B maps browser routes, sessions and flags; C inventories fixtures, export restrictions and reader commands. | Merge findings into one baseline suite. Run it; reviewer checks missing failure cases. |
| M7.1–7.5 | A owns the domain being extracted; B owns separate integration fixtures/readers; C traces downstream callers and build assumptions read-only. | Agree on the narrow interface, handle dispatch and manifests. Check for cycles, broadened allowlists and skipped tests. |
| M7.6–7.9 | A owns the active workspace extraction; B owns browser tests; C checks app assets and dependency graphs. | Preserve lifecycle and map scenarios to current routes. Serve each app without its sibling. |
| M8 | A owns the component or configuration screen; B owns headless fixtures or independent geometry checks; C exercises the end-to-end task. | Confirm component brief, validation, saved states and preparation without CAD. |
| M9.0 | Separate solver, kernel and selection investigations with disjoint experiment folders. | Compare evidence and record decisions before adopting dependencies. |
| M9.1–9.8 | A owns domain commands/evaluation; B owns UI after contracts stabilize; C owns test drawings and independent readers. | Integrate the same feature through CLI and worker. Review ambiguous references and cancellation. |
| M10 | A owns producer; B owns consumer after interface review; C tests malformed inputs, privacy and cross-runtime reproduction. | Control schema versions and transaction boundaries. Review what is lost at each handoff. |

Subagents return changed paths, assumptions, tests actually executed,
observations and unresolved risks. The lead makes the final pass/hold call
against evidence. A subagent summary alone is insufficient.

## Verification matrix

Run from the repository root in `devenv shell`. Follow the
[local quickstart](../../README.md#local-quickstart) for locked Node
dependencies, container engine and worker setup. Use verified OCCT builds,
Chromium/Playwright and the Python geometry readers required by each script.
Check the current `justfile` and script inputs before running. These are
the baseline commands at `ec73ab6`; M7.0 establishes which pass on the
current checkout. Preserve equivalent coverage when targets move.

| Check | Baseline commands and intent |
|---|---|
| **H** · headless and graph | `just studio-contract`, `just solid-contract`, `just viewport-check`. Add explicit package tests and isolated wasm32 checks for each new domain. `cargo test` alone selects only `cad-runtime`. Extend `scripts/graphs2.py` or a companion for forbidden edges. |
| **K** · kernel and native | `just project-native`, `just m5-native`, `just m55-native`. Test moved kernel packages through `scripts/verified.sh cargo test --locked --release -p PACKAGE --features kernel` with the actual package and feature. Exercise the CLI and independent geometry readers for changed operations. |
| **W** · matched builds | From M7.8 `just apps-build` builds both apps, worker and CLI. `just customizer-build` and `just cad-studio-build` each build one app plus the worker. `sh scripts/ui.sh forms` checks the demo. Run `ACTION=clippy sh scripts/worker.sh` on worker changes. Include both independent builds and asset isolation tests. |
| **B-project** | `just project-browser` plus conflicting saves, invalid imports, mixed projects, standalone replacement and recovery. |
| **B-prepare** | `just m55-browser` plus the restriction, label, placement and stale-plan cases in M7. Use independent 3MF/STEP readers for output claims. |
| **B-editor** | `node scripts/studio-ux.mjs` plus current draft, cancellation, typed commands and replay tests. Check existing `just editor-ui DIR` and `just editor-faults DIR` against current selectors during M7.0. |
| **B-assembly** | `just studio-snapshots DIR` with a fresh evidence path, plus attached, reference and layout fork cases. |
| **B-Customizer** | With `DIST` set to the isolated Customizer site and `CAD` to its matched CLI, run `just m5-check`, `just customizer-tasks DIR`, `just customizer-variants DIR`, `just customizer-plates DIR`, `node scripts/library8.mjs DIR`, `node scripts/slots7.mjs DIR` and `node scripts/rejection7.mjs DIR`. Set `PYTHON` to an interpreter with OCP and lib3mf for the readers. Use a fresh directory for each. Run `node scripts/cancel8.mjs DIR` against the combined distribution for both apps' stale preview checks. With only CAD Studio served, run `node scripts/inspect8.mjs DIR cad-studio` then `"$PYTHON" scripts/verify_inspect8.py DIR cad-studio` on those downloads. |
| **B** · complete browser matrix | All B groups, active route tests and, once available, both isolated applications. Include keyboard, narrow layout, browser errors, cancellation, worker recovery and stale inputs. |

- Run H for any Rust change. Run K for kernel, export, CLI, schema or
  registry changes. Always build W before B against the same candidate;
  for browser checks use the relevant B groups plus any named by the batch.
  At milestone closure run H, K, W and B. An added scenario requires an
  assertion or a reproducible documented observation.
- Use a unique ignored `out/` path per run and a fresh subdirectory per
  command that accepts `DIR` or `RESULTS`. Avoid a globally exported
  `RESULTS`. Use disposable local browser profiles and synthetic data.
  Keep raw evidence private. Record software vs hardware rendering and
  do not infer physical interaction, fit, strength or printability.
- Handle stale historical tests explicitly. Reproduce on the baseline,
  preserve their behavioral assertions in a current harness and record
  the mapping. Do not edit archived evidence, weaken budgets or count a
  historical receipt as a fresh run. Include the current checkout when
  testing scripts that otherwise archive `HEAD`.
- A missing SDK, reader, browser or device is an unrun check. Complete
  independent work, explain the blocker and keep required checks open.
  Separate private engineering acceptance from public release and manual
  hardware checks. Retain the [distribution hold](../m1/distribution.md).

## Stop conditions and recovery

- Stop before a new incompatible persisted/wire format, destructive migration,
  new third-party runtime dependency, kernel fork, deployment, change to a
  release or editing gate, or weakening of a reference/export restriction.
  Present the evidence and smallest pending decision. Planned first-party
  crate extraction and isolated experiments are within scope.
- Pause the affected batch for unresolved data loss, wrong geometry,
  unexplained regression, ambiguous reference, unmet owner input or an
  unavailable mandatory test. State what remains safe to run. No automatic
  approval after a timeout.
- Restore a known-good **matched** UI, worker, CLI and lockfile using a
  separate disposable checkout or preserved local build. Reopen compatible
  copies in a fresh profile. Never overwrite newer files to make rollback
  pass. Describe the smallest reversible change; do not revert unrelated work.

## Receipt format

Create `docs/roadmap/receipts/M7.0.md` for the first run and use the exact
batch ID thereafter. Append dated retries. Keep summaries and reproduction
instructions in the repository; keep large outputs in ignored storage.

```md
# Batch ID · title · date · status
- Scope, starting revision, local inputs, prerequisites:
- Behavior before / after and affected files:
- Subagent assignments and independent findings:
- Decisions, evidence and deviations from plan:
- Checks: exact command | candidate | expected | observed | pass/fail/unrun
- Fixtures, tolerances, output locations and reproduction steps:
- Compatibility, export, privacy and rollback result:
- Unresolved risks, blocked checks and owner decisions:
- Exit criteria met / outstanding:
- Next allowed batch or substep:
```
