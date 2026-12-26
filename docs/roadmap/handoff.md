# Execution handoff · 2026-12-25

**[M9 passed](receipts/M9.8.md#final-verification):** Preserve `out/m98/`, `out/m97/` and
`out/retry96/evidence/`, including the restored `prior/matched` M9.5
set and `v1/dist` M8.3 browser subset. Earlier evidence paths below are
historical references. A second verified copy is in `.devenv-cad-evidence`.

**Next: [M8.4](receipts/M8.4.md) when a real component is identified.**
M8.4 and M8.5 remain owner-deferred. M10 cannot start until M8.5 passes.
Start with the [ledger](status.md), [M9.8](receipts/M9.8.md) and
[runbook](execution.md). Base `ec73ab6`
on main; the owner supplied edits to PRODUCT.md and README.md and
untracked roadmap plans. No commits. Preserve all working changes.

## What exists

- Read the [owner amendment](decisions.md#2026-12-24--scope-amendment-current-applications-and-formats)
  before continuing. No legacy migration, deprecation or backward
  compatibility work. Update callers directly; omit the compatibility
  launcher. Keep separate UIs, shared headless capabilities, approved
  stock and revision for Prepare, opt-in editing and the private release
  hold. The owner authorized the focused `web/studio.css` repair only
   for M7.0. M7.1 adds two local packages to the lockfile.
- M7.0 added Cargo graph checks, 21 Rust integration cases, CLI/worker
  manufacturing checks, mixed project and route tests, timing and matched
  asset verification. See `baseline-*.md` here. Tests in `scripts/forms1.mjs`
  and `scripts/projects45.mjs` now check current validation and drag state.
- H/K/W, editor, snapshots, Customizer, Prepare, independent readers and
  worker refusals passed individually. Run native builds serially. Two
  independent reviewers recommended holding on the original regression.

## Resolved issue and next steps

1. `just project-browser` fails on the original at 1440 × 960. Starting a
   local-project drag expands the header, changing the canvas rectangle.
   The viewport correctly cancels; no live draft was exported. Do not
   widen the test or weaken cancellation.
2. The owner authorized the prerequisite production CSS fix. The
   [receipt](receipts/M7.0.md) covers the original experiment and the
   final `web/studio.css` rules scoped to active manipulation handles.
   Disposable browser tests passed, including `scripts/drag7.mjs`.
3. Original serial replay `out/m7-rhm6t8jd` failed only the drag test;
   the independent `verify45.py` reader passed on its completed downloads.
   The corrected replay is `out/m7-o_dd5f8r`. Its inputs include the
   reviewed runner, stock logging, CSS and drag checks. 39/39 passed;
   the release differs from the original in only the two app.css files.
   In `devenv shell`, Bash `source out/m70.1G9YK8LN/env` on this host.
   Run `python3 scripts/baseline7.py` (fresh ignored run) and compare
   `python3 scripts/baseline7.py --compare out/m70.1G9YK8LN/frozen RUN`.
   The one-time M7.0 comparison `python3 "$D/accept.py" out/m7-o_dd5f8r`
   passed before extraction. It requires the M7.0 source and binary hashes.
   The frozen original contains the matched release and asset-bound
   timing. Read the receipt for environment setup if ignored files are
   unavailable. Rebuild the original separately if necessary.
4. M7.1 raw ingress reviewed. Planning moved; standalone packing replays
   passed. Initial integrated run `out/m7-53o2biwo` uses the first policy
   adapter. Its 39 checks passed but review identified authority gaps.
   The lead integrated the corrections to make the source and assembly
   read-only and bind policy at job creation. All 15 corrected files
   matched the staged copies. See [M7.1](receipts/M7.1.md) for evidence.
   The corrected replay `out/m7-e6a_s0_a` passed 39/39, worker lint,
   independent review and `python3 out/m71.buKgW8AD/compare.py RUN`.
   That helper expects all 39 commands and the current source hashes.
5. M7.2 moved persistence to `cad-project` with explicit catalog operations.
   The initial replay `out/m7-jqivj79_` passed 39/39. The Prepare timing
   investigation and independent review corrections are in the receipt.
   `out/m7-puzwn3co` passed all 39 but was held after a repeatable shift
   in heavy-project timing. `out/m7-c9sfrboi` also passed 39/39; caching
   the entire project helped selection but left the preceding edit slow.
   The current writer reuses only unchanged, already checked design bytes.
   The per-design replay `out/m7-zvusbug6` passed 39/39. Review found
   raw JSON interoperability defects. The correction passed 79 tests
   in each JSON mode, including signed zero and error priority. Integrated
   six paths and verified both sets of hashes against `numeric-final.json`.
   The unchanged M7.1 control reproduced the timing shift when delaying
   only the preceding save. `out/m7-_49dm5yi` passed 39/39 and both
   directions of browser rollback. Its heavy timing flag cleared but
   small Apply flagged. The in-memory v1 migration guard is integrated;
   both hashes matched the review. The new `finish.sh` run uses
   `SCRIPT=out/m72.75zZ39cn/apply.mjs` and includes `paired.py`.
   `out/m7-hh6xd3tb` passed all 39, independent review, artifact checks
   and timing investigation, including two isolated recovery repeats.
   Never time builds concurrently.
6. M7.3 split `cad-solid` from project editing and direct callers. See
   [receipt](receipts/M7.3.md). `devenv shell -- bash out/m73.e5qxmwRl/run.sh`
   passed in `out/m7-5aj_sfv_`. The reviewed manual CLI path fix passed
   `out/m73.e5qxmwRl/recheck.sh` on the same outputs. Use the final
   manifest `out/m73.e5qxmwRl/recheck-ZqiauPGm/updated.json` for M7.4.
    Check disk capacity before builds (16 GB free after M7.3).
7. M7.4 separated `cad-assembly` from `generators` registration. The
   [receipt](receipts/M7.4.md) records the verified M7.3 controls, two
   independent reviews and feature correction. Matched replay command
   `devenv shell -- bash out/m74.bm96jpcz/run.sh` now requires all 39
   earlier checks plus `assembly7`. Leave `M35_FIXTURE`, `CONTEXT`,
   `TABLE`, `SLOTS`, `SNAPSHOTS`, `TOUR` and `CARGO_TARGET_DIR` unset.
   The lead also runs `CARGO_NET_OFFLINE=false ACTION=clippy sh
   scripts/worker.sh` with the verification environment. Preserve the
   control directories, including `out/geometry3.QZ1cr6WL`, and check
   the final 442 hashes against `out/m74.bm96jpcz/reviewed.json`.
   All 40 checks, comparisons and independent reviews passed. M7.4
   recovery release: `out/m7-gyf3vyfg/matched`.
8. M7.5: `cad-documents` is the composition owner. The reusable form
   package and the `forms` demo have independent roots. Both reviewers'
   fixes are integrated; see [receipt](receipts/M7.5.md). `out/m75.v6b1mn5l/`
   contains the M7.4 source copy, review controls and `reviewed.json`.
   In this checkout use `devenv shell -- bash out/m75.v6b1mn5l/extra.sh`
   for native examples and the active viewport native command, then
   `devenv shell -- bash out/m75.v6b1mn5l/run.sh` for worker lint, 41
   checks and comparisons. Run `just m5-third` in the verification
   environment separately, with a fresh target and the same 449 input
   hashes. The earlier `out/third.w9lRQlk3` was a pre-review control.
   The standard replay `out/m7-usbctuva` and extension `out/third.uXSIxV8o`
   passed, including hash and geometry comparisons. Preserve the standard
    matched release for M7.6 controls.
9. M7.6: `out/m76.1mxoc2fw` holds the verified pre-change source, controls
   and reviewed candidate. `devenv shell -- bash out/m76.1mxoc2fw/run.sh`
   runs all 42 gates and comparisons. Run `devenv shell -- python3
   out/m76.1mxoc2fw/verify.py RUN` for the additional backup, history,
   manufactured output and source checks, using the printed `out/m7-*`
   directory as `RUN`. Recheck real unload behavior with `navigation.mjs`
   in the same evidence root against `RUN/prepare7/host/site`. Both
   reviews cleared after correction. All 42 checks passed in
    `out/m7-j_co72sl`. Comparisons in `out/m76.1mxoc2fw/check-nnw5JmRO`.
10. M7.7: `out/m77.c43bj93c/before` preserves the verified M7.6
    inputs. The first replay `out/m7-i32709hv` passed 47/48. Both assembly
    import waits in `projects45.mjs` now require the next accepted frame
    and the full fixture. `candidate-I3JeizyV/reviewed.json` in the same
    evidence directory identifies the corrected inputs. See the
    [receipt](receipts/M7.7.md) for controls. The retry
    `devenv shell -- bash out/m77.c43bj93c/run.sh` produced
    `out/m7-mkvzdevw` and `out/m77.c43bj93c/check-EhIvYQOg`. Keep all
    inputs stable during the replay. The runner checks the M7.6 worker
    comparison for the single changed source line number and automatically
    invokes `extras.sh CHECK` for exact hash, data segment and remaining
    comparisons. `CHECK` is the printed `out/m77.c43bj93c/check-*`
    directory. Run the separate
    current-checkout extension with
    `devenv shell -- bash out/m77.c43bj93c/third.sh CHECK` after the main
    replay. 48/48 gates and all comparisons passed. Extension
    `out/third.Zjig5XQb` passed after resuming worker compilation with
    `resume-extension.sh` following ENOSPC. Budget space for isolated
    compiler targets. Preserve the staged sources, matched builds and logs.
11. M7.8: retire the combined route and package. Preserve the last combined
    release `out/m7-mkvzdevw/matched` for comparison on fresh profiles.
    Work and controls in `out/m78.v9qm1fnv`; see [the M7.8
    receipt](receipts/M7.8.md). `fixed-S81wdOOG` passed 13 isolated cases,
    delayed stock and retained slots. The first integrated `run.sh`
    (`out/m7-th4f511c`) passed 50/51. Header wrapping displaced the grid
    drop target. The original, split and corrected probes are under
    `out/m78.v9qm1fnv`. `strengthen.sh` and `integrate.py` completed;
    do not reapply them. `staged-final` passed 13 cases; `grid-inputs.json`
    identifies the 479 inputs including the grid fix. Keep source inputs
    stable throughout the replay. `devenv shell -- bash
    out/m78.v9qm1fnv/retry.sh` includes the concurrent CSS test and
    supplemental evidence checks. This candidate predates the read-only
    warning correction; do not close M7.8 on that replay. `advisory/`
    passed the 13 isolated warning checks (`warnings-HRmMoG6P`).
    `recovery/` also addresses the hidden Restart CAD button on failed
    downloads. `recovery-inputs.json` records all four changes from the
    grid candidate. The focused checks and reviews passed (13 isolated
    cases, 34 routes, both download faults and delayed response checks).
    The grid replay `out/m7-bdakoghg` passed all 52 checks, worker
    Clippy and `crosscheck.py` (`final-aIMZGCu8`). The lead applied
    `integrate-advisory.py` once; originals are in `before-advisory`.
    Do not reapply. Use `devenv shell -- bash
    out/m78.v9qm1fnv/verify-root.sh` for the corrected 52 checks,
    comparisons including `crosscheck.py`, and worker Clippy. Run
    `devenv shell -- bash out/m78.v9qm1fnv/postcheck.sh REPORT` on the
    printed `root-*` report directory for the final source and asset
    checks and an interrupted plate export. Treat this replay as a
    control: a reviewer found missing A1 guidance in CAD Studio.
    `row-controls-e6hMbZuw` reproduces this and an inherited modeling
    retry issue. `guidance/` stages five files (`guidance-inputs.json`).
    The staged `verify-guidance.sh` passed (`guided-lDnPeQVc`), and
    the independent reviewer cleared the hold. `out/m7-f4widnb_` /
    `root-1l4sdcP7` passed 52 gates. The supplemental Prepare timing
    flag under concurrent load cleared on two isolated repeats (see
    receipt); `resume-recovery.sh` completed all remaining comparisons
    and postchecks. The lead applied `integrate-guidance.py` once.
    Do not reapply. Use `devenv shell -- bash
    out/m78.v9qm1fnv/replay-guidance.sh` for the corrected 52 gates,
    36 route cases, worker Clippy, size and retry checks. The command
    passed (`out/m7-_gidlil1`, `accepted-check-FtXDFvA0`).
12. M7.9: `out/m79.rUkIWrx1` contains the 486-file snapshot, rollback
    and gate scripts. Disposable rollback passed (`rollback-x7ynm5_8`).
    The 53-gate replay (`out/m7-b6m2c38k`, `check-AaHjf51x`),
    comparisons and independent reviews passed. See [the receipt](receipts/M7.9.md)
    for the disk failure in the third-family exercise (`out/third.L9XGFLj9`).
    `resume-third.sh` passed (`resume-vUPxxC6S.log`), and `close.py`
    confirmed the production and extended builds, saved project,
    independent fork and missing-generator refusal.
    The independent review and [private M7 decision](receipts/M7.9.md#private-engineering-decision)
    are complete.
13. [M8.0](receipts/M8.0.md) passed H, matched builds, eight isolated
    tasks, CLI and reader checks and review. `out/m80.n0r5LHOx/base-aOxPoLwx`
    matches M7.9. `check-yZOqfLst` records the new `just customizer-tasks`
    run. Use the combined root for `studio-ux` and the isolated site for
    the new tasks. A real component brief remains pending through M8.3.
14. [M8.1](receipts/M8.1.md) passed H, W, B-Customizer and independent
    review. Use `out/m81.ke1mtyzr/verify-f3YSf0u7` for the matched release.
    Disk exhaustion interrupted the last gate. `tmp-build.py` under
    `out/m81.ke1mtyzr` runs the original independent builds in fresh
    RAM-backed directories. `verify-build.py` and `audit.py` confirmed
    results. Keep shell initialization, native Cargo and timings serial.
15. [M8.2](receipts/M8.2.md) passed after recovery of all 35 gates.
    Use `out/m82.ztc1rhwq/verify-X2UmWrXa`, `audit-final.log` and the
    recovered browser reports. Avoid large binary assertion diffs, cap
    Node old space and serialize browser, native and independent runs.
    Use temporary storage under `/run/user/1000` when disk is tight.
16. [M8.3](receipts/M8.3.md) passed 47/47 after review corrections.
    Use `out/m83.6txh0nsp/m83-verify-OqyabA1K`, `audit-OqyabA1K.log`
    and `bounds-OqyabA1K.log`. `inputs.json.files` contains the 493
    inputs for assembly validation. Keep view comparisons at matched
    export positions and strict byte checks on prepared plate retries.
    Check disk and RAM first; `native.py` stages a verified source copy
    and maps C++ diagnostic paths to achieve identical CLI bytes. The
    compiler will rebuild discarded Rust cache entries as needed.
17. [M8.4](receipts/M8.4.md) needs the owner's real component and agreed
    measurements. The owner deferred both remaining M8 batches and
    requested M9. Preserve the M8 acceptance gate when work resumes.
18. [M9.0](receipts/M9.0.md) passed. Keep the 20 experiment files outside
    the production workspace. See `out/m90.k0b4K9VC/gates.kiLp7KFH` and
    `studies.zcqNKfoc/replay` under the same evidence root. Initial go:
    directed scalar constraints, guarded profiles and named vertical
    corners only. The kernel accepted a self-intersection. Validate before
    calling it and withhold operations lacking reliable postconditions.
19. [M9.1](receipts/M9.1.md) passed after the owner approved the single
    current [`solid-part` v2](solid-v2.md) format. Use the complete
    `out/m91.lO4t0xcf/m91-W.LKfoXxLA/matched` set for v2. The final 498
    inputs are in `m91-B.8xeAuRQG/inputs.json` under that evidence root.
    Preserve the M8.3 matched set and all original inputs for isolated
    v1 recovery. `final-audit.log` covers all 14 operations including
    the additional `m91-extra.3UNko48v` profiles and holes.
20. [M9.2](receipts/M9.2.md) passed after five review fixes. Use the
    complete `out/m92.ai4ouqmp/m92-W.0pDGunUZ/matched` build and
    `m92-H.zmiGtHdt/inputs.json` under that root. See `final-audit.log`.
    Stage edits on RAM first: repeated disk exhaustion truncated writes.
21. [M9.3](receipts/M9.3.md) passed 53 checks after independent review.
    Use `out/m93.yt5kd3lj/m93-W.76bu6u9s/matched`, `m93-H.xm1bbznu/inputs.json`
    and `final-audit.log` under that root. `verify-snapshots.py` checks
    the archive independently. Use solved sketches for contour checks.
    Preserve the original seeds and explicit root. M9.4 requires staged
    geometry, fresh authority checks and guarded publication.
22. [M9.4](receipts/M9.4.md) passed 76 checks in 19 groups. Use
    `out/m94.tq4cak2q/m94-W.42azpcZk/matched` and `m94-H.lXHDjezd/inputs.json`
    under the same evidence root. Run `verify-snapshots.py` there for
    independent evidence verification. Preserve the validation-only
    Cadrum patch. Count all Boolean results before accepting a single
    shell. At M9.5 entry fix temporary validator revision advice.
23. [M9.5](receipts/M9.5.md) passed 80 checks in 20 groups. Use
    `out/m95.5jovtue2/m95-W.qrnYaRjO/matched` and `m95-K.Jfs9tzWU/inputs.json`
    in the same evidence directory. `verify-snapshots.py` verifies all
    54 inventories. The validator advice and Inspector focus are fixed.
    See the binary64 expression caveat in [solid v2](solid-v2.md).
    Next: verified persistent references. No authorization for a further
     binding change or unrestricted subshape selection.
24. [M9.6](receipts/M9.6.md) passed after the disk recovery. Local CLI,
    both apps, Forms and worker match `out/retry96/evidence/final/matched`.
    All 23 groups passed. Keep the 567 inputs and evidence immutable.
    M9.7 must prove the entire finish result contains exactly one solid
    and resolve each corner on the live operand.
25. [M9.7](receipts/M9.7.md#final-verification) passed all 26 groups.
    Rollback set: `out/m97/evidence/W.tdADCK6t/matched`. Keep its
    private tar and inventory. Use compatible copies in a fresh profile.
26. [M9.8](receipts/M9.8.md#final-verification) passed 97 checks in 40
    groups. The installed CLI, apps, Forms and worker match
    `out/m98/evidence/W.y6l0SS3B/matched`. Verify with
    `python3 -B out/m98/archive.py verify` in the development shell.
    Both isolated Studio drawings passed fresh reopen, Undo, CLI replay,
    assembly snapshot and Prepare. See the [walkthrough](solid-v2.md)
    for opt-in editing, limits and recovery. The optional 33 ms gesture
    target remains unmet on SwiftShader. No hardware or fit acceptance.
    Resume with the owner's component, dimensions, tolerances, output
    requirements and fit test. Keep synthetic drawings separate from
    the personal-use task.
