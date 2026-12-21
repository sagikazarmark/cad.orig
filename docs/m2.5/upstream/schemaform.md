# Schemaform investigation — 2026-12-21

Repository: [sagikazarmark/schemaform](https://github.com/sagikazarmark/schemaform).
Read [the shared ledger](issues.md) first; no prior Schemaform URL. `gh auth status` confirmed `sagikazarmark`; repository metadata confirmed write access, issues enabled, Discussions disabled. The [ledger](issues.md) records the verified submissions. Links below retain the exact bodies.

| Candidate | Disposition | Exact title and body |
|---|---|---|
| Reactive live state | Enhancement: visibility-independent validation status and blocked edits in the same reactive read | [schemaform-dioxus: expose a reactive read of canonical data, blocked edits and validation status](drafts/schemaform-live.md) |
| Optional nullable fixed objects | Enhancement to the documented editing profile; ordinary optional objects work | [Support distinct absent, null and object states for optional fixed-object properties](drafts/schemaform-nullable.md) |
| Fixed-object presentation | Separate enhancement for non-nullable groups. [#9](https://github.com/sagikazarmark/schemaform/issues/9) explicitly puts implementation out of scope until a consumer needs it. | [schemaform-dioxus: add a fixed-object renderer for group layout and presence actions](drafts/schemaform-fixed-object.md) |
| Cargo feature interaction | Local integration error; already documented and addressed by [#31](https://github.com/sagikazarmark/schemaform/issues/31) and [#41](https://github.com/sagikazarmark/schemaform/issues/41). No new issue. | No draft |

## Versions, evidence and reproduction

Both `schemaform` and `schemaform-dioxus` are pinned to **=0.9.0** in M2 (`Cargo.lock`, registry), also the latest crates.io versions and latest [GitHub release v0.9.0](https://github.com/sagikazarmark/schemaform/releases/tag/v0.9.0) (Dec 8). Both packaged `.cargo_vcs_info.json` files match the tag's [b06754b5339202b2aa37660b9ee2f084af1151d3](https://github.com/sagikazarmark/schemaform/commit/b06754b5339202b2aa37660b9ee2f084af1151d3). The M2 source review referenced [dfb76c2e90700e749d54d443bfae66ea5fbf17d3](https://github.com/sagikazarmark/schemaform/commit/dfb76c2e90700e749d54d443bfae66ea5fbf17d3), still `main` (Dec 16). Verified with `gh api`, `cargo search` and `git rev-parse`. The [diff](https://github.com/sagikazarmark/schemaform/compare/v0.9.0...dfb76c2e90700e749d54d443bfae66ea5fbf17d3) includes validator changes: independent consumers resolved `jsonschema` 0.65.0 (published) and 0.66.1 (`main`).

Ran all three binaries on the published pin/latest first and the read-only default-branch checkout via path patches, plus two independent feature controls. Ran the nullable draft's exact Rust block separately with core and `serde_json` alone against both versions. All assertions passed. Rust/Cargo 1.100.1, Linux native, Dioxus/core/hooks/signals 0.7.10, Serde 1.0.230, serde_json 1.0.157. Native Dioxus `VirtualDom` and public handle actions isolate reactivity and binding; no browser keystroke, focus or layout claims. Both packages declare Rust 1.92 minimum, edition 2024; browser CSR is upstream's tested platform.

From the project root (builds and lockfiles stay outside the workspace):

```sh
devenv shell -- bash -eu <<'SH'
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export CARGO_TARGET_DIR="$tmp/target" CARGO_BUILD_JOBS=2
cp -r docs/m2.5/upstream/schemaform "$tmp/consumer"
cp -r docs/m2.5/upstream/schemaform "$tmp/main"
cd "$tmp"
gh repo clone sagikazarmark/schemaform up -- --depth 1
test "$(git -C up rev-parse HEAD)" = dfb76c2e90700e749d54d443bfae66ea5fbf17d3
cat >>main/Cargo.toml <<'TOML'

[patch.crates-io]
schemaform = { path = "../up/crates/schemaform" }
schemaform-dioxus = { path = "../up/crates/schemaform-dioxus" }
TOML
for source in consumer main; do
  for bin in live containers wire; do
    cargo run --manifest-path "$source/Cargo.toml" --bin "$bin"
  done
  cargo tree --manifest-path "$source/Cargo.toml" -e features -i serde_json
done
for mode in '' '--features precision'; do
  cargo run --manifest-path consumer/Cargo.toml --bin wire --no-default-features $mode
  cargo tree --manifest-path consumer/Cargo.toml -e features -i serde_json --no-default-features $mode
done
SH
```

The SHA guard detects a newer default branch. For a historical replay use a checkout at the recorded SHA. The [standalone manifest](schemaform/Cargo.toml) pins the direct dependencies; transitive dependencies resolve afresh.

## Reactive editing

[live.rs](schemaform/live.rs) drives `use_form` in a `VirtualDom`. `use_memo` subscribes via `reader().read()`, clones canonical `form_data()`, then resolves each visible `FindingProjection::Parse` target to a node's current `binding` and `edit_buffer`. The same observations held in both runs. Revisions below are the counters in debug output, scoped to this form.

| Input / action | Canonical `samples` | Blocker | Data / state | Visible validation count |
|---|---|---|---|---|
| Seed | `[5,8]` | — | 0 / 0 | 0 |
| `5.` | `[5,8]` | `/samples/0` = `5.` | 0 / 1 | 0 |
| Move first down | `[8,5]` | `/samples/1` = `5.` (same identity) | 1 / 2 | 0 |
| `5.25` on that row | `[8,5.25]` | — | 2 / 3 | 0 |
| `-1`, minimum 0 | `[8,-1]` | — | 3 / 4 | 0 |
| Immediate validation visibility | `[8,-1]` | — | 3 / 5 | 1 |
| Restore default | `[8,-1]` | — | 3 / 6 | 0 |
| Blur | `[8,-1]` | — | 3 / 7 | 1 |
| Reset | `[5,8]` | — | 4 / 8 | 0 |

`form_data()` alone in a separate memo stayed at `[5,8]` through repair. Both the form and the row hid the minimum violation before blur. Parse blockers remain visible. `prepare_advisory_submission()` set `submission_attempted`; submission also finalizes parseable buffers. Core `FormView::validation_outcome()` works independently of visibility, but [the adapter reader](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform-dioxus/src/handle.rs#L515-L559) exposes the presentation projection and a separate data clone. Node findings are [visibility-filtered too](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform/src/lib.rs#L5594-L5629). There is no single supported adapter read for the requested state. No race or identity loss observed.

Keep the multi-read projection plus independent validation until one subscribed read passes these cases without changing presentation. In `crates/dioxus-parameters/src/live.rs`, `pointer_mut` only substitutes blocked text when a value already exists; callers should retain blocked paths separately for missing optional leaves. Canonical data and a parse blocker answer different questions.

## Containers and renderer scope

[containers.rs](schemaform/containers.rs) exercises trusted Draft 2020-12 with a non-null fixed-object root, optional `options` and optional numeric `n`. Strict `["object","null"]` compilation returns a blocking `validation.type.ambiguous` at `/options`; the standalone public example prints `data schema cannot be represented: validation.type.ambiguous`. Nullable arrays also fail strict compilation; a nullable numeric scalar accepts `set_null` and `remove_value`. This matches the [explicit profile](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/README.md#capability-boundary) and [upstream regression test](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform/tests/generated_scalar_presence_facade.rs#L288-L323). The request limits scope to fixed-object properties.

| Input | Optional `"object"`: validation / submission after reset | Nullable via `analyze()`: validation / submission after reset |
|---|---|---|
| `{}` | valid / ready | valid / blocked |
| `{"options":null}` | invalid / blocked | valid / blocked |
| `{"options":{}}` | valid / ready | valid / blocked |
| `{"options":{"n":3}}` | valid / ready | valid / blocked |

Each seed survived serialization, deserialization, `reinitialize`, a mutation and reset exactly. The ordinary object supported materialize, replace (incompatible null) or remove as applicable. Lenient analysis preserved all four, but capability blocking remained even with valid data; the repro uses a host transaction to change the value before reset. Neither path permitted user `set_null` on that node. Mapping null to absence is lossy for a general host. Keep that translation limited to fields where the domain equates them until native actions and submission retain all four states.

Separately, mounted each ordinary-object seed with a catch-all `ControlMatcher` and `BuiltinControlRenderer`. Only `/options/n` reached the matcher. The adapter binds a [fixed-object group](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform-dioxus/src/render.rs#L2355-L2366); the [two structure slots](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform-dioxus/src/render.rs#L910-L936) cover the shell and collections. CSS can style those buttons but cannot place a component or wrap the children separately. This independent request can ship without expanding the dialect. Retire markup-dependent styling once a renderer can own the group and invoke the adapter's actions.

**Local selector finding (source review):** `web/app.css` uses `.schemaform-fixed-object:has(> [data-materialize])`, but the [built-in presence actions](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform-dioxus/src/lib.rs#L2214-L2227) put that button inside `div.schemaform-presence-actions`. The direct-child condition misses this structure. Test a scoped `:has(> .schemaform-presence-actions > [data-materialize])` locally, including nested groups. No application edits here.

## Cargo feature control

[wire.rs](schemaform/wire.rs) uses a synthetic flattened internally tagged reading. `cargo tree -e features -i serde_json` showed `arbitrary_precision` in both forms builds and the explicit feature control, absent in the stock control.

| Build | `from_str` into buffered `f64`: `1` / `0.1` / `0.10` | via `Value` | direct plain `f64` and buffered `Number` → `as_f64` |
|---|---|---|---|
| No forms, stock | pass / pass / pass | all pass | all pass |
| No forms, precision only | pass / fail / fail | pass / pass / fail | all pass |
| Published forms and `main` | pass / fail / fail | pass / pass / fail | all pass |

Every failure was `invalid type: map, expected f64`. Serde buffers the field through `deserialize_any`; the precision feature exposes the decimal as a map. The application owns this decode. Keep `Number` conversion until the buffered float path passes noncanonical fractional tokens in the real feature graph. The [core README](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform/README.md#serde_jsonarbitrary_precision-is-enabled-for-the-whole-build) covers this exact error, the partial `Value` workaround and `Number`. Root and [adapter README](https://github.com/sagikazarmark/schemaform/blob/dfb76c2e90700e749d54d443bfae66ea5fbf17d3/crates/schemaform-dioxus/README.md#feature-flags) already link it. A second pointer near Quick Start adds little.

## Search and policy record

No repository `CONTRIBUTING`, issue template/form, ADR directory or inherited account template found. Reviewed root and crate READMEs (dual licensing, capability and platform limits), `CONTEXT.md`, manifests, public reader/action and renderer source, generated presence tests, and demo submission examples. Reviewed all nine [release notes](https://github.com/sagikazarmark/schemaform/releases), especially v0.3.0 null presentation, v0.7.0 validator updates and v0.9.0 demo updates. No existing live projection or nullable-object editing example found.

Fetched `gh api --paginate` for `repos/sagikazarmark/schemaform/{issues?state=all,issues/comments,pulls/comments,releases}` with 100 per page. Searched titles, bodies, 131 conversation comments and four inline review comments across all 40 issues and 48 PRs (open and closed). Included `form_data`, `edit.buffer`, `reactive`, `draft`, `snapshot`, `reorder`, `projection`, `nullable`, `presence`, `container`, `structure.renderer`, `explicit.null`, `absen[tc]`, `set_null`, `arbitrary.precision`, `tagged`, `serde_json`, `private.number` and the terms below. Final `gh issue list` and `gh pr list` checks used `--repo sagikazarmark/schemaform --state all --limit 100 --search`:

| Query | Issue hits | PR hits |
|---|---|---|
| `FormReader OR FindingProjection OR "live editing" OR "parse blocker"` | 9, 14 | none |
| `"nullable object" OR "nullable container" OR "optional object" OR FixedObjectRenderer` | 9, 16, 22, 40, 43 | none |
| `arbitrary_precision OR flatten OR deserialize_any` | 31, 35, 41, 82 | 70, 72, 80 |

Closest matches from both passes:

- [#14](https://github.com/sagikazarmark/schemaform/issues/14) covers per-control text hooks; [#30](https://github.com/sagikazarmark/schemaform/issues/30) and [#33](https://github.com/sagikazarmark/schemaform/issues/33) cover explicit advisory submission. Preserve their separation of interaction state and canonical data.
- [PR #27](https://github.com/sagikazarmark/schemaform/pull/27) handles nullable scalar display. [#40](https://github.com/sagikazarmark/schemaform/issues/40) and [#43](https://github.com/sagikazarmark/schemaform/issues/43) seed absent leaf defaults only. [#9](https://github.com/sagikazarmark/schemaform/issues/9) remains open, but excludes implementing `FixedObjectRenderer`; [#16](https://github.com/sagikazarmark/schemaform/issues/16) and [#22](https://github.com/sagikazarmark/schemaform/issues/22) mention future extraction. No dedicated implementation issue found. The renderer draft is a concrete follow-up to that deferral.
- [#31](https://github.com/sagikazarmark/schemaform/issues/31) settled that exact numbers require the feature; [#41](https://github.com/sagikazarmark/schemaform/issues/41) added silent-loss coverage. Open [#82](https://github.com/sagikazarmark/schemaform/issues/82) concerns an older validator pin and dynamic decoding inside another dependency. [PR #87](https://github.com/sagikazarmark/schemaform/pull/87) updates validator dependencies. No new behavior in the flattened case.
