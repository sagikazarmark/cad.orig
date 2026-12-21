# Checkpoint A · standalone consumer replay

2026-12-21, Linux x86-64, headless Chromium 157.0.8103.78, Playwright
1.66.1. These are isolated consumers of the public libraries. They use
synthetic form data, a simulated camera change (F2), and a disabled export
button. They exercise neither Studio nor CAD/GPU code.

## Run

From the checkout root with a Chromium that supports `appearance: base-select`:

```sh
export CHROME="$(command -v chromium)"  # or the absolute path to the executable
devenv shell -- bash docs/m3/repros/run.sh
```

By default the last line names a fresh evidence directory. To reproduce this
capture, supply an output directory as the first argument. Here the cached
executable was `/nix/store/b3xq32a3v70bq0w9r7z88d7rrpba7cq7-chromium-157.0.8103.78/bin/chromium`.
With the Cargo cache populated, the capture command was:

```sh
export REPRO_TARGET="$(mktemp -d)"  # optional, absolute, reusable Cargo target
CARGO_NET_OFFLINE=true devenv shell -- bash docs/m3/repros/run.sh docs/m3/evidence/repros
```

[run.sh](run.sh) copies the [archived consumers](../../m2.5/upstream/)
into temporary workspaces and installs the checkout's npm lock with `npm ci`
there. The consumer manifests pin the direct dependencies. Like the original
consumers they resolve transitive dependencies afresh, then build `--locked`
for each run. See [old](../evidence/repros/old-tree.txt) and
[new](../evidence/repros/new-tree.txt) filtered WASM graphs and
[tools](../evidence/repros/tools.txt). The Schemaform browser extension
explicitly enables `web-sys/Location`: without it Dioxus Web 0.7.10's
`history.rs` failed to compile (`Window::location`, E0599).

The [patch](upgraded.patch) changes expected picker results and the native
nullable-object case only in the upgraded copy. The original Point check
runs on both defaults, including clipboard paste, and the runner diffs the
logs. [point.rs](point.rs) adds the opt-in spelling policy, Escape, a
submission attempt and export gating. [schema.rs](schema.rs) extends the
native probes to browser inputs, actions, submission and reload.
[browser.mjs](browser.mjs) asserts rendered state after two animation frames.

## Versions and upstream checks

The crates.io sparse index, Git refs, GitHub releases and merged PRs were
checked over the network. All eight [linked issues](../../m2.5/upstream/issues.md)
were closed. The selected releases' `.cargo_vcs_info.json` matched their
tags, including Dioform core/derive and both Schemaform crates. GitHub's
compare API returned `behind_by: 0` for each merge → selected revision.

| Consumer | M2.5 → selected | Evidence of inclusion |
|---|---|---|
| Dioform (`dioxus-field`) | 0.10.0 → [0.11.0](https://github.com/sagikazarmark/dioform/releases/tag/v0.11.0), `ceb1f2390536bc5dcb4b26b04f48a4c469cebfbc` | [#147](https://github.com/sagikazarmark/dioform/pull/147) `6120152` and [#148](https://github.com/sagikazarmark/dioform/pull/148) `747a651` merged. [Main](https://github.com/sagikazarmark/dioform/compare/v0.11.0...6cd1a7dde97c735bb0d6a567db782138cacb657a) changed only an integration-test manifest. |
| Schemaform + adapter | 0.9.0 → [0.10.0](https://github.com/sagikazarmark/schemaform/releases/tag/v0.10.0), `29513acb0f05df949b61da38092c5a18336fc44c` (also main) | [#92](https://github.com/sagikazarmark/schemaform/pull/92) `ede8270` merged. |
| Dioxus DaisyUI Components | `bc4656cef841c87b4483c05aa407de0e34aecf64` → [main](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615/Cargo.toml) `c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615` | No tags; sparse index 404. [#68](https://github.com/sagikazarmark/dioxus-daisyui-components/pull/68) `6720069` merged; [#71](https://github.com/sagikazarmark/dioxus-daisyui-components/pull/71) requires both Schemaform crates at 0.10.0. |

Both sets used stable Dioxus 0.7.10, dioxus-field 0.9.0 and primitives
`8db95e8d6e024f3181547100ba74724db0793780`. The kit's documented minimum
daisyUI 5.8.3 worked with Tailwind 4.3.5. Example read-only checks:

```sh
git ls-remote --symref https://github.com/sagikazarmark/dioform HEAD 'refs/tags/*'
curl -fsSL https://index.crates.io/sc/he/schemaform-dioxus | tail -1
gh api repos/sagikazarmark/schemaform/issues/89 --jq .state
gh api repos/sagikazarmark/schemaform/pulls/92 --jq '[.merged_at,.merge_commit_sha]'
gh api repos/sagikazarmark/schemaform/compare/ede82700719be99e399429e7a00ed614c4e2c305...v0.10.0 --jq '[.status,.behind_by]'
```

## Browser observations and consumer decisions

### Dioform · [old](../evidence/repros/old-draft.txt) / [new](../evidence/repros/new-draft.txt)

- **#145 — simplify.** With a render between keys, `1 . 0 5` yielded
  `1 → 1 → 10 → 105` on both [old](../evidence/repros/old-point.txt) and
  [new](../evidence/repros/new-point.txt) defaults. `format_on_focus_exit()`
  yielded `1 → 1. → 1.0 → 1.05` with carets 1, 2, 3, 4. Inserting a zero
  before the last digit left the caret at 4 in `1.005`. Blur formatted
  `-1.` and `-1.0` to `-1`; `-`, `1e` and empty input survived blur.
  Escape (host reset), reset, equal/different replacement and reinitialization
  cleared retained text with focus preserved. Remove a spelling-only cache;
  keep any stricter domain parser: `1.` already parses as 1 in this probe.
  [Old](../evidence/repros/old-decimal.png) / [new](../evidence/repros/new-decimal.png).
- **#146 — keep.** Both returned `validate_for_submit() == true` on pristine
  `-` with `dirty=false`, one parse error and `can_submit=false`.
  `begin_submission()` reported `ParseErrors` (second attempt).
  `dirty || !parse_errors().is_empty()` protected pending edits. The test
  disabled export on `dirty || !can_submit()` and enabled it after repair
  to `0.00`. [Blocked state](../evidence/repros/new-blocked.png).

### Schemaform · [old](../evidence/repros/old-schema.txt) / [new](../evidence/repros/new-schema.txt)

- **#89 — simplify.** Both retained `5.` and the same item identity across
  `/samples/0 → /samples/1` while canonical data changed `[5,8] → [8,5]`.
  Repair yielded `[8,5.25]`. The move action focuses a button, so the browser
  used the untouched row for the pre-blur minimum test. The new reactive
  `reader().snapshot()` exposed invalid data before any visible validation
  finding and distinguished a blocking host diagnostic from an advisory
  one with valid canonical data. Replace the old presentation walk and
  separate validation read; keep canonical data and blocked text distinct.
  [Moved draft](../evidence/repros/new-move.png).
- **#90 — remove lossy translation for supported fixed-object properties.**
  0.9 strict compilation failed with `validation.type.ambiguous`; native
  lenient analysis preserved all four seeds but blocked submission. 0.10
  strictly accepted absence, explicit [null](../evidence/repros/new-null.png),
  `{}` and `{"n":3}` under `options`. Each was submitted, changed, and
  restored from the submitted JSON. Native reset also passed; a wrong-type
  `n` blocked submission. Nullable arrays still failed strict compilation.
- **#91 — remove markup-dependent layout where the renderer applies.**
  The ordinary-object control matcher continued to see only `/options/n`.
  `FixedObjectRenderer` placed the actions beside the legend and wrapped
  the supplied children. Add, remove, incompatible-null replacement, label,
  summary focus on incomplete `3.`, and read-only action suppression passed.
  [Built-in](../evidence/repros/old-group.png) / [custom](../evidence/repros/new-group.png).

**Timing decoder — keep `Number` → `as_f64()`.** The archived flattened
enum probe failed with buffered `f64` for `0.1` and `0.10` in both forms
graphs and with precision alone. Going through `Value` still failed on
`0.10`. Stock Serde JSON and the `Number` adapter passed. See the native
[old](../evidence/repros/old-native.txt) / [new](../evidence/repros/new-native.txt)
controls and form transitions.

### NativeSelect · [old](../evidence/repros/old-picker.txt) / [new](../evidence/repros/new-picker.txt)

- **#65 — remove duplicate internal focus filtering.** Under `base-select`,
  ArrowDown, Enter, Tab gave cumulative exits `[1,2,3] → [0,0,1]`.
  ArrowDown twice, Escape, Tab gave `[1,2,3,4] → [0,0,0,1]`. DOM focus
  still traversed select and options.
- **#66 — remove forced owner rewrites for rejected picks.** Declining Front
  with Side selected left `front` in both DOM and FormData on the old pin.
  Both stayed `side` on the new pin, through Tab. [Old](../evidence/repros/old-picker.png)
  / [new](../evidence/repros/new-picker.png).
- **#67 — simplify to external clearing.** On both pins the persistent
  picker stayed Free after F2 and reselection. Clearing the controlled value
  on F2 restored Front twice with two commits and the same focused select.
  Clearing after every pick also repeated Front, but under `appearance:auto`
  two ArrowDown keys picked Front twice instead of reaching Side. This is
  the [documented preset pattern](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615/src/components/native_select/docs/examples/presets.rs).
