# Upstream investigation · 2026-12-21

Three public reports, all verified OPEN by `gh issue view` after submission
as `sagikazarmark`. No comments, PRs or drafts. The links below include
the exact self-contained native programs and commands. No design, browser
capture, application code or machine path is needed.

| Finding and owner | Tested | Result and local mitigation | Removal test |
|---|---|---|---|
| [dioxus-field #28](https://github.com/sagikazarmark/dioxus-field/issues/28) · [repro](field-28.md) | 0.9.0 = main `26e74aadadf89f92f06369b9c5f0b28126ce9f28`, Dioxus 0.7.10 | Repeated `use_binding(None, false)` with no context: +585600, +585536, +651072 live bytes in successive 1000-render blocks, twice. Stable explicit control +192, 0, 0. Supply an explicit binding initialized once per mount to standalone selects. | A pinned release with a flat fallback probe. Remove `use_select_binding` only after adapter, IME, preset and soak checks. |
| [dioxus-daisyui-components #72](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/72) · [repro](checkbox-72.md) | main `c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615`, same field and Dioxus | The checkbox independently constructs a fallback on every render, even with an explicit binding. Dirtying only the mounted child: +588412, +585536, +651072 bytes twice. Use controlled native visibility inputs with daisyUI classes. | Restore kit checkboxes after the control plateaus and keyboard visibility, assembly, geometry and soak tests pass. A field-only fix cannot remove this allocation. |
| [Dioform #152](https://github.com/sagikazarmark/dioform/issues/152) · [repro](dioform-152.md) | 0.11.0 `ceb1f23`; main `6cd1a7d` differs only in the integration test manifest | The registry demo's text-to-FieldContext conversion retains +1651136, +1651072, +1520000 bytes without mounting a control. Stable conversion with reactive metadata +824, 0, 0 twice. Keep placement bindings per keyed mount. | Recheck a released conversion or hook against cancellation, draft errors, focus exit, name and XYZ edits and parent changes. Never cache across field identities. |

These are mounted-scope retention defects. The counters exclude free
allocator capacity. Each separate probe used `cargo run --release --offline`
twice, no platform or renderer. `gh auth status` and `gh api user` confirmed
identity. Checked package repository URLs, default branches, tags, field
archive VCS metadata, GitHub community profiles and `.github` contents;
no issue templates. The kit's `docs/agents/issue-tracker.md` specifies
GitHub CLI. Inspected all-state issue/PR listings (`issues?state=all`,
including PRs) across the three UI repos and field. Rechecked
`gh issue list` and `gh pr list` with `--state all --limit 100` and
`use_binding` or `Checkbox memory`; field #3–4 concern a higher-level
API. Dioform also uses `docs/agents/issue-tracker.md`; searched issues
and PRs for `binding allocation`, `FieldContext memory`, `FieldContext
retention` and `retained callback`. #45 concerns reset semantics.
Reviewed GitHub Markdown output of all sanitized bodies, submitted
via `gh issue create --repo … --title … --body-file …`, verified number,
URL, author, title and state. No dependency changes.

## Prior art and controls

* [Dioxus PR 5921](https://github.com/DioxusLabs/dioxus/pull/5921)
  explicitly addresses unbounded User Timing entries by clearing marks
  and measures after recording them. Merged as `b2c3ea6` on 2026-10-15;
  verified `clear_marks` and `clear_measures` in main. Latest GitHub
  release `v0.7.12` diverges from that merge and still uses `tracing-wasm`.
  The locked 0.7.10 logger uses `tracing-wasm` 0.2.1; the latter's manifest
  repository `storyai/tracing-wasm` returned 404. Searched all-state issues
  and PRs (`tracing-wasm`, `performance.mark`, `clearMarks`, `tracing-wasm
  memory`). No duplicate filing. [Evidence](../memory.md) includes
  V8 node totals and timing entry counts. Reconsider `launch_cfg` when a
  compatible release carries the cleanup, no timing entries accumulate and
  Studio diagnostics, panic reporting and soak still work.
* [Dioxus #5671](https://github.com/DioxusLabs/dioxus/issues/5671)
  covers mapped stores; [PR 5711](https://github.com/DioxusLabs/dioxus/pull/5711)
  merged. [Open PR 5716](https://github.com/DioxusLabs/dioxus/pull/5716)
  already describes subscriber retention with converted props, and the
  separate owner lifetime of explicit `ReadSignal::from` in render bodies.
  Hoist Studio's explicit conversions and keep stable sources for theme
  and exploded toggles. These are local changes; keep the hooks even
  if the PR lands. No second submission. Reassess converted props on a
  released fix with the same live counters.
* Rechecked the [M2.5 reports](../../m2.5/upstream/issues.md) against
  the [M3 closure/merge ledger](../../m3/upstream.md). All eight remain
  closed. Replayed [standalone consumers](../../m3/repros/README.md)
  on both generations; [new logs](../evidence/upstream). First attempt
  picked up bindgen 0.2.126 via a foreign PATH prefix and stopped at a
  schema mismatch. Restoring the project shell's 0.2.130 fixed the run.
* [Dioform 145](https://github.com/sagikazarmark/dioform/issues/145)
  and [146](https://github.com/sagikazarmark/dioform/issues/146):
  0.10 → 0.11 (`6120152`, `747a651`), focus-exit spelling opt-in works;
  retain parse-aware submit guards as documented. [Draft](../evidence/upstream/new-draft.txt).
* [Schemaform 89](https://github.com/sagikazarmark/schemaform/issues/89),
  [90](https://github.com/sagikazarmark/schemaform/issues/90),
  [91](https://github.com/sagikazarmark/schemaform/issues/91):
  0.9 → 0.10 (`ede8270`), [reactive findings, null vs absence and
  fixed-object UI](../evidence/upstream/new-schema.txt) pass. Keep the
  known fractional wire adapter until the [native decoder control](../evidence/upstream/new-native.txt)
  passes directly.
* [Kit 65](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/65),
  [66](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/66),
  [67](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/67):
  `bc4656c` → `c96d837` (`6720069`), [picker focus, rejection and
  preset replay](../evidence/upstream/new-picker.txt) pass. Keep clearing
  on external view changes. Timing variability and virtual display
  pacing do not isolate any additional dependency defect.
