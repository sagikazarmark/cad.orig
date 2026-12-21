# Dioform investigation — 2026-12-21

Repository: [sagikazarmark/dioform](https://github.com/sagikazarmark/dioform). Checked [the ledger](issues.md) first. Filed and verified #145 and #146. The links below are the exact body files.

| Candidate | Disposition | Public title | Body |
|---|---|---|---|
| Successful numeric text | Enhancement | `Allow use_number to preserve decimal text until Focus Exit` | [dioform-spelling.md](drafts/dioform-spelling.md) |
| Pending edits and submission | Documentation gap | `Document why validate_for_submit() can return true with a parse blocker` | [dioform-submit.md](drafts/dioform-submit.md) |

## Versions and search

* `gh auth status` and `gh repo view`: active `sagikazarmark`, ADMIN access, issues enabled, Discussions disabled. No CONTRIBUTING file or issue forms in the tree or community profile. README covers contributions; [tracker guidance](https://github.com/sagikazarmark/dioform/blob/3dc22c59769f0b074246442ffaa55564fb369bd7/docs/agents/issue-tracker.md) uses `gh`. Checked CLI flags for issue/PR search, body files and viewing results. Reviewed both drafts for disclosure: synthetic `Point`, public references only.
* M2 pins crates.io `dioform` 0.10.0 (`dioxus-field` enabled). Package VCS metadata and [latest release v0.10.0](https://github.com/sagikazarmark/dioform/releases/tag/v0.10.0) both resolve to [b756aafe48f513be56f55700df3752035e1f0609](https://github.com/sagikazarmark/dioform/commit/b756aafe48f513be56f55700df3752035e1f0609). `main` moved during review from that commit to [3dc22c59769f0b074246442ffaa55564fb369bd7](https://github.com/sagikazarmark/dioform/commit/3dc22c59769f0b074246442ffaa55564fb369bd7) ([lockfile and workflow only](https://github.com/sagikazarmark/dioform/compare/b756aafe48f513be56f55700df3752035e1f0609...3dc22c59769f0b074246442ffaa55564fb369bd7)). Manifest: Rust 1.92 minimum, edition 2024, Dioxus 0.7, hooks/signals 0.7.10 compatible, dioxus-field 0.9.0.
* Used `gh api --paginate` on `repos/sagikazarmark/dioform/{issues?state=all,issues/comments,pulls/comments,releases}`. Searched 77 issues, 67 PRs (open and closed including merged), 212 conversation comments, 28 inline reviews and 10 releases. Re-fetched issues and comments after the merges; same bodies. Also ran `gh issue list` and `gh pr list` with `--state all --limit 100 --search` for `"use_number" OR "decimal" OR "noncanonical" OR "caret" OR "spelling"` and `"validate_for_submit" OR "pending edits" OR "unsaved" OR "is_dirty"` in titles, bodies and comments. Repeat duplicate checks immediately before filing.
* Expanded local searches across that data, README, CONTEXT, docs, ADRs, demo, source and tests: `number_with`, `ParsedTextBinding`, numeric, fractional, trailing zero/point, formatter, raw input/text, cursor, valid noncanonical text, focus, commit, blur, reset, invalid draft, dirty tracking, navigation guard, parse blocker, `parse_errors`, `can_submit`, `submit_availability`, `begin_submission`, preflight and pending changes. No duplicate or previously declined request found. The remaining open [epic #81](https://github.com/sagikazarmark/dioform/issues/81) covers Dioxus integration.
* Closest for spelling: [PR #102](https://github.com/sagikazarmark/dioform/pull/102) preserves invalid input, [#98](https://github.com/sagikazarmark/dioform/issues/98) distinguishes Commit from Focus Exit, [#113](https://github.com/sagikazarmark/dioform/issues/113) / [PR #115](https://github.com/sagikazarmark/dioform/pull/115) cover browser rejection restoration. ADR 0055 explicitly scopes valid noncanonical text out of that restoration decision. The request concerns live user input.
* Closest for submission: [#58](https://github.com/sagikazarmark/dioform/issues/58) covers disabled buttons hiding errors, [#57](https://github.com/sagikazarmark/dioform/issues/57) retired validation tokens, [#111](https://github.com/sagikazarmark/dioform/issues/111) core-only server validation. The browser and async guides explain availability; `demo/src/examples/happy_path.rs` shows dirty, parse and availability reads together. Neither that example nor the facade rustdoc explains the `validate_for_submit()` return value with an active parse blocker. ADRs 0007, 0019 and 0033 distinguish progressive preflight, known blockers and attempt outcomes. No bypass proposed.

## Reproduction and evidence

Ran [Point](dioform/src/main.rs) natively and as a controlled text input with [Chromium checks](dioform/check.cjs) outside the project. Separate consumers for the published pin, release checkout and updated `main`; identical native and browser logs across all three. Also extracted and ran each draft's Rust block independently on all three. `cargo tree` confirmed path dependencies on the checkout's facade, core and derive for source runs. Upstream trees stayed clean. Linux x86_64, Rust/Cargo 1.100.1, Dioxus Web 0.7.10, dioxus-field 0.9.0, wasm-bindgen 0.2.130, Node 24.22.3, Playwright 1.66.1, headless Chromium 157.0.8103.78.

The browser probe records `input` text and selection before rendering, then DOM text, selection, binding, typed snapshot, parse count, `can_submit()` and a child reading only the pending predicate after two animation frames. Selection start and end coincided throughout. Each row below replaces the entire text; blur left each rendered result unchanged.

| Input / caret | DOM and binding / caret | Typed x | Parse errors / can submit |
|---|---|---:|---|
| `-` / 1 (pristine) | `-` / 1 | 0 | 1 / false |
| `0.00` / 4 | `0` / 1 | 0 | 0 / true |
| `1.` / 2 | `1` / 1 | 1 | 0 / true |
| `1.0` / 3 | `1` / 1 | 1 | 0 / true |
| `1.05` / 4 | `1.05` / 4 | 1.05 | 0 / true |
| `-1.` / 3 | `-1` / 2 | -1 | 0 / true |
| `-1.0` / 4 | `-1` / 2 | -1 | 0 / true |
| `-1.05` / 5 | `-1.05` / 5 | -1.05 | 0 / true |
| `1e` / 2 | `1e` / 2 | -1.05 | 1 / false |
| empty / 0 | empty / 0 | -1.05 | 1 / false |

**Numeric text.** With renders between keys `1`, `.`, `0`, `5`, observed `1 → 1 → 10 → 105`. Replacing with `1.0` then pressing `5` gave `15`; actual clipboard paste of `1.05` gave `1.05`. From `1.0` and `-`, focused `reset()` restored `0`, `x.set_value(7.5)` displayed `7.5` and was dirty, and `reinitialize` displayed a clean `2.5`. All three cleared blockers. [ADR 0052](https://github.com/sagikazarmark/dioform/blob/3dc22c59769f0b074246442ffaa55564fb369bd7/docs/adr/0052-bind-parsed-fields-to-the-field-convention-as-rendered-text.md) and [the implementation](https://github.com/sagikazarmark/dioform/blob/3dc22c59769f0b074246442ffaa55564fb369bd7/crates/dioform/src/lib.rs#L3031-L3115) intentionally format successful parses. ADR 0050 makes Focus Exit independent of Commit.

The [parsed inputs demo](https://github.com/sagikazarmark/dioform/blob/3dc22c59769f0b074246442ffaa55564fb369bd7/demo/src/examples/parsed_inputs.rs) customizes formatting, but a formatter taking `&f64` cannot recover the spelling on its own. In two extra `main` browser runs using the draft app and `use_number_with`, (1) rejecting `ends_with('.')` and otherwise parsing `f64` with `f64::to_string` gave `1 → 1. → 1 → 15`; (2) parsing normally, caching `event.value()` in a signal before `on_input`, formatting from it and clearing on blur gave `1 → 1. → 1.0 → 1.05`. In (2), `-1.0` formatted to `-1` on blur and `-` survived blur. Keep local spelling state until a supported option preserves successful text, handles external changes and passes these lifecycle checks. The host can still reject incomplete decimals by policy.

**Submission.** With only `-` entered, `is_dirty() == false`, `parse_errors().len() == 1`, `validate_for_submit() == true`, `can_submit() == false`, `begin_submission().blocker() == Some(SubmitBlocker::ParseErrors)`. Two attempts recorded. This agrees with the [listener test](https://github.com/sagikazarmark/dioform/blob/3dc22c59769f0b074246442ffaa55564fb369bd7/crates/dioform/tests/tracer_bullet.rs#L4778-L4807) and [parsing guide](https://github.com/sagikazarmark/dioform/blob/3dc22c59769f0b074246442ffaa55564fb369bd7/docs/input-helpers.md#parsing-versus-validation). Use `begin_submission()` directly for a synchronous attempt. `is_dirty() || !parse_errors().is_empty()` reacted `false → true → false` for pristine, `-`, repair to `0.00`. This covers the host's policy with existing selectors. Skip a separate pending-edits API request; a narrow rustdoc example addresses the remaining gap.

## Replay

From the project root with npm dependencies installed, `CHROME` exported and the Cargo cache populated (omit `--offline` for a cold cache). The commands copy only synthetic sources. The logged outcomes above serve as comparison data; the probe asserts the observed 0.10.0 behavior.

```sh
devenv shell -- bash -euo pipefail <<'SH'
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
export NODE_PATH="$PWD/node_modules" CARGO_TARGET_DIR="$d/target" CARGO_BUILD_JOBS=2
repo=sagikazarmark/dioform
for ref in registry b756aafe48f513be56f55700df3752035e1f0609 3dc22c59769f0b074246442ffaa55564fb369bd7; do
  cp -R docs/m2.5/upstream/dioform "$d/$ref"
  if [ "$ref" != registry ]; then
    gh repo clone "$repo" "$d/src-$ref" -- --depth=1 --revision="$ref"
    cat >> "$d/$ref/Cargo.toml" <<TOML

[patch.crates-io]
dioform = { path = "../src-$ref/crates/dioform" }
TOML
  fi
  (
    cd "$d/$ref"
    cargo run --offline --quiet
    cargo build --offline --quiet --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir web "$CARGO_TARGET_DIR/wasm32-unknown-unknown/debug/point.wasm"
    node check.cjs
  ) | tee "$d/$ref.log"
  diff -u "$d/registry.log" "$d/$ref.log"
done
SH
```
