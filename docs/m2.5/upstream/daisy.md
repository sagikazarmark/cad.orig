# DaisyUI components — repeatable view presets

## Scope and prior art (2026-12-21)

Checked [the ledger](issues.md) first. `gh auth status` confirmed `sagikazarmark`;
[`sagikazarmark/dioxus-daisyui-components`](https://github.com/sagikazarmark/dioxus-daisyui-components)
has issues enabled, admin access and Discussions disabled. Read the upstream
`AGENTS.md` and `docs/agents/issue-tracker.md` (use `gh`, issues for requests).
No CONTRIBUTING file, issue template/form or changelog in the checkout.
Checked `gh issue list`, `gh pr list`, `gh issue create` and `gh issue view` help.

The M2 pin, API HEAD and independently cloned `main` all resolve to
[`bc4656cef841c87b4483c05aa407de0e34aecf64`](https://github.com/sagikazarmark/dioxus-daisyui-components/commit/bc4656cef841c87b4483c05aa407de0e34aecf64)
(manifest 0.1.0, Rust ≥1.92, Dioxus 0.7, browser CSR, daisyUI ≥5.8.3).
`gh repo view` reports no latest release; paginated GitHub releases and tags
are empty. ADR 0025 describes the unpublished package. Cargo search found no
package and its crates.io sparse-index entry returned 404 (direct crates.io
API returned 403). There is no separate release or release note to test.

Searched both `gh issue list` and `gh pr list` with `--state all --limit 100
--search` for `NativeSelect`, `"native select"`, `"placeholder" "reset"`,
`"repeatable" OR "reselect" OR "same option" OR "same value"`, `"command picker"
OR "action picker" OR "DropdownMenu"` and `"on_change" OR "on_commit"`.
Also fetched titles, bodies and comments without a search filter (21 issues,
43 PRs, limit 200), searched locally including `native_select`, `native-select`,
`same choice` and `reset to placeholder`, and searched the checkout's docs,
examples, tests and implementation. Closest matches:

- [#5](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/5)
  and [PR #7](https://github.com/sagikazarmark/dioxus-daisyui-components/pull/7)
  introduced the native control, including placeholder mapping and external writes.
  [#6](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/6) and
  [PR #8](https://github.com/sagikazarmark/dioxus-daisyui-components/pull/8)
  concern field composition. [PR #59](https://github.com/sagikazarmark/dioxus-daisyui-components/pull/59)
  adds a presentational Menu. [PR #63](https://github.com/sagikazarmark/dioxus-daisyui-components/pull/63)
  and [PR #64](https://github.com/sagikazarmark/dioxus-daisyui-components/pull/64)
  address checkable inputs and Filter resets.
- ADRs 0028 and [0032](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/docs/adr/0032-the-native-select-complements-the-listbox.md):
  native focus and single selection are deliberate. `on_change` maps `input`
  to `Some(T)`; native `change` drives `on_commit`. The disabled empty option
  represents `None`. The [controlled example](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/src/components/native_select/docs/examples/controlled.rs)
  selects another real option externally. The placeholder example and browser
  specs separately cover initial `None`, external selection and focus exit.
  No duplicate or declined proposal found for repeating a preset. ADR 0030
  puts runnable examples in the Preview, linked from the README.

Two independent issues surfaced while testing focus and controlled values.
Additional all-state issue/PR searches included `"controlled" "select"`,
`"NativeSelect" "controlled"`, `"rejected change" OR "declines" OR "rejects"
OR "reconciliation"`, `"select" "FormData"`, `"select" "stale" OR "wrong value"`,
`"select" "submitted value"`, `"on_focus_exit" OR "focusout" OR "base-select"`,
`"focus exit" "select"`, `"focus" "option" "popup"`, `"picker" "blur"`,
`"focus scope" "select"` and `"keyboard" "repeat"`. [#3](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/3)
and [PR #4](https://github.com/sagikazarmark/dioxus-daisyui-components/pull/4)
cover Input adornments. PR #63 mentions a WebKit `Select` focus test and
addresses rejected **checkable** inputs (ADR 0039). Neither covers a native
select's internal option transitions or declined selection. Final review
rechecked `main`, `NativeSelect`, `"native select"`, `"on_focus_exit" OR
"base-select"` and `"repeatable presets" OR "declined change" OR "rejected pick"`
in issues and PRs. No duplicate found. Recheck immediately before filing.

## Standalone verification

The [consumer](daisy/src/main.rs) uses a separate Cargo workspace and target,
the Git dependency with default features, Dioxus Web 0.7.10, Rust 1.100.1,
wasm-bindgen 0.2.130, Node 24.22.3, Tailwind 4.3.5, daisyUI 5.8.3 and
Playwright 1.66.1. The [runner](daisy/run.sh) scans the resolved component
source for CSS. The [test](daisy/check.mjs) serves the result on loopback,
uses keyboard events and checks the **observed** behavior, including the
two bugs below. Change those assertions when evaluating a fix.

Run from the checkout (remove `CARGO_NET_OFFLINE=true` for a cold Cargo cache):

```sh
devenv shell -- bash -eu -c '
  work=$(mktemp -d)
  trap "rm -rf -- \"$work\"" EXIT
  cp -R docs/m2.5/upstream/daisy "$work/app"
  cd "$work/app"
  export CARGO_TARGET_DIR="$work/target" CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true
  export CHROME=/nix/store/b3xq32a3v70bq0w9r7z88d7rrpba7cq7-chromium-157.0.8103.78/bin/chromium
  cargo fmt --check
  sh run.sh
  node check.mjs
'
```

Both runs passed in headless Linux Chromium 157.0.8103.78. One revision covers
both pinned and current. No other engine tested here. The upstream checkout
was read-only; all builds and npm installs ran in disposable consumers.

### Keyboard evidence

`Tab` → `ArrowDown Enter` (Front) → `F2` (external Free) → `ArrowDown Enter`
(Front). Cells are **view / displayed option / cumulative changes and commits**.
`View` is the disabled empty option at index 0. With the shipped CSS, the
computed appearance was `base-select`. Each confirmation returned focus to
the same DOM select; the view and counters were checked after each step.

| Mode | First pick | F2 | Second pick |
| --- | --- | --- | --- |
| Standalone persistent | Front / Front / 1,1 | Free / Front / 1,1 | Free / Front / 1,1 |
| Clear in an effect after every pick | Front / View / 1,1 | Free / View / 1,1 | Front / View / 2,2 |
| Clear when the external change occurs | Front / Front / 1,1 | Free / View / 1,1 | Front / Front / 2,2 |

- No second native change for the same selected option is intentional. The
  documentation gap is when to clear the controlled value. With
  `appearance: auto` on the select and picker, `ArrowDown ArrowDown Tab`
  reached **Side** in persistent and external modes; the effect chose **Front**
  twice. All three produced two changes, two commits and one exit. Prefer
  clearing on external changes where possible; preserve the repeat, focus
  and second-option keyboard checks when replacing the local effect.
- `Button` fired twice for Enter then Space and retained focus. `Menu` allows
  a button in a presentational list. `DropdownMenuItem` fired twice for
  Enter → ArrowDown → Enter, with explicit trigger refocus between attempts:
  after each close focus settled on `body`, a [documented deviation](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/src/components/dropdown_menu/README.md#L145-L153).
  Skip a new command API and any separate menu report.
- **Focus Exit:** Starting fresh, ArrowDown → Enter → Tab gave cumulative
  exits `1,2,3` and one commit. ArrowDown → ArrowDown → Escape → Tab gave
  exits `1,2,3,4` and zero commits. The latter `focusout` targets moved
  select → option → option → select → next select; only the last related
  target was outside. Also compiled upstream's unmodified [form example](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/src/components/native_select/docs/examples/form.rs)
  as a module in the temporary consumer (`use daisy::components;`, launch
  `form::Example`); its hidden exit counter gave the same two traces.
  Existing `selectOption()` coverage bypasses opening the picker.
- **Declined controlled change:** With idle `Fixed`, the signal stays on Side.
  ArrowDown → ArrowUp → Enter changes the DOM value and `FormData` from
  `side` to `front`, persisting through Tab. In a separate build, changing
  the callback to explicitly set `Some("Side")` again restored `side` in
  both places on Enter and through Tab. A rerender can mask this, so the
  isolated example has no callback counter. This is separate from unchanged
  native picks: here the user selected a **different** option.

## Disposition and exact public titles

Filed and verified [#65–67](issues.md). Each linked file contains the public body.

| Classification | Title | Body |
| --- | --- | --- |
| Confirmed bug: logical focus scope | NativeSelect: opening or navigating the base-select picker fires on_focus_exit | [daisy-focus-exit.md](drafts/daisy-focus-exit.md) |
| Confirmed bug: controlled value and native form data diverge | NativeSelect: a declined controlled change leaves the rejected option in FormData | [daisy-controlled-value.md](drafts/daisy-controlled-value.md) |
| Documentation gap: repeatable presets | NativeSelect: show how to clear a preset when the view changes externally | [daisy-repeatable-presets.md](drafts/daisy-repeatable-presets.md) |
