# Checkpoint A — upstream evidence and pin selection

Checked 2026-12-21 around 06:00 UTC against the [M2.5 issue ledger](../m2.5/upstream/issues.md)
and Part Studio `f4940c7178e0fc3cf22cfefe08d85b85d485d7e2`. This is source and
publication evidence. The upstream tests linked below describe what to replay;
they do not establish that the consumer builds or passes its browser tests.

## Recommended pins

| Dependency | M2.5 source | Latest stable / selected source | Default branch `main` at inspection |
|---|---|---|---|
| Dioform, feature `dioxus-field` | crates.io `0.10.0` ([tag][d-old]) | [crates.io `=0.11.0`][d-index], [v0.11.0][d-release] at [`ceb1f2390536bc5dcb4b26b04f48a4c469cebfbc`][d-manifest] | [`6cd1a7dde97c735bb0d6a567db782138cacb657a`][d-tip] |
| Schemaform core and Dioxus adapter | crates.io `0.9.0` ([tag][s-old]) | [schemaform][s-index] and [schemaform-dioxus][sd-index] both `=0.10.0`, [v0.10.0][s-release] | Tag and HEAD coincide: [`29513acb0f05df949b61da38092c5a18336fc44c`][s-manifest] |
| `dioxus-daisyui-components` | Git [`bc4656cef841c87b4483c05aa407de0e34aecf64`][k-old] | Git `rev = "c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615"` | [Same commit][k-manifest]. No tags, [GitHub releases][k-releases] or [crates.io entry][k-index] (HTTP 404). `0.1.0` is the package version in both Git trees. |

Use the registry for the entire form stack. The [only post-release Dioform change][d-tip]
is version inheritance in `crates/dioform-integration-tests/Cargo.toml`. The
kit's [PR #71](https://github.com/sagikazarmark/dioxus-daisyui-components/pull/71)
already requires both released Schemaform crates. A direct Git copy alongside
the kit's registry copies would create distinct Rust types.

### Publication and inclusion checks

* Compared `git ls-remote --symref <url> HEAD 'refs/tags/*'` with GitHub
  `defaultBranchRef`, `latestRelease` and release counts. The [Dioform notes][d-release]
  list #147 and #148; the [Schemaform notes][s-release] list #92. For the kit,
  use the [commit range][k-range]. No separate version migration guide or
  `CHANGELOG` was found for these upgrades. The sections below use the changed
  guides, API docs, examples and tests.
* Read the crates.io sparse indexes, selected the latest non-yanked stable
  entries, downloaded `https://static.crates.io/crates/NAME/NAME-VERSION.crate`,
  and verified SHA-256 against each index `cksum`. Each archive's
  `.cargo_vcs_info.json` named the tag commit above. All 30 packaged `src/`
  files matched their corresponding checkouts byte for byte, including the
  Dioform docs in `lib.rs`. The Dioform release-to-HEAD diff touches no library source.
* Read GitHub GraphQL `Issue.state`, `stateReason`, `closedAt`,
  `closedByPullRequestsReferences`, cross-references and closure events, and
  `PullRequest.state`, `mergedAt`, `mergeCommit.oid`. Ran `git merge-base
  --is-ancestor <merge> <revision>` in each full clone: **all four merges were
  absent from their M2.5 pins and present in the selected revisions and HEADs**.
  Dioform #145's closure event names implementation commit [1a15e2c][d-impl];
  GitHub associates it with merged PR #147.

| Published crate | Index publication (UTC, 2026-12-21) | Verified SHA-256 |
|---|---|---|
| `dioform-core 0.11.0` | 03:36:50 | `115a8f9dd27ddb289f4aa603b0baead3719ccdb310f2fcef243e9101d04625a9` |
| `dioform-derive 0.11.0` | 03:36:51 | `3db51bd584c62000e526b37b253b22540882fbf5b3cac7d461d4fb7bc6fee1b3` |
| `dioform 0.11.0` | 03:36:52 | `8b6abef7ff376470eadefd92540356ebc255bc99df86c4a318cb78ccc87368a6` |
| `schemaform 0.10.0` | 05:17:32 | `e59ff3ab17d7d2e4d5dbead85f96a6a45320a21db62003c408f439778bb3164b` |
| `schemaform-dioxus 0.10.0` | 05:17:33 | `bf9845a638572a50385855262326b5297fad6af1a51d29e50a6192bcc93af06b` |

## Eight issue outcomes

All timestamps below are UTC on 2026-12-21. Each issue was **closed as completed**;
each linked PR was **merged**. The first time is issue closure, the second PR merge.

| Issue · closed | PR · merged | Merge commit included in selected source | Evidence and consumer implication |
|---|---|---|---|
| [Dioform #145][i145] · 01:18:49 | [#147][p147] · 01:18:48 | [6120152][m147] | [Parsed editing tests][d-tests] cover decimal suffixes, signs, commit, focus exit, equal writes and reset. Opt into `.format_on_focus_exit()`; the default still formats each successful input. |
| [Dioform #146][i146] · 01:45:55 | [#148][p148] · 01:45:54 | [747a651][m148] | [Rustdoc and executable example][d-submit] clarify existing behavior. `validate_for_submit()` can succeed while `begin_submission()` reports `ParseErrors`. Keep the parse guard. |
| [Schemaform #89][i89] · 04:30:41 | [#92][p92] · 04:30:40 | [ede8270][m92] | [Snapshot regression][s-test] retains `5.` separately from JSON `5`, tracks the same target from `/samples/0` to `/samples/1`, and checks hidden validation and external findings. Replace the visible-findings walk. |
| [Schemaform #90][i90] · 04:30:41 | [#92][p92] · 04:30:40 | [ede8270][m92] | [Round-trip test][s-roundtrip] compiles an optional `["object","null"]` property and preserves absence, null, `{}` and populated objects through reset, submit and JSON reload. Remove lossy form translations. |
| [Schemaform #91][i91] · 04:30:42 | [#92][p92] · 04:30:40 | [ede8270][m92] | [Browser cases][s-browser] cover a custom fixed group, child findings, summary focus and distinct presence buttons. Replace CSS that depends on the built-in fieldset structure. |
| [Kit #65][i65] · 01:44:44 | [#68][p68] · 01:44:43 | [6720069][m68] | [NativeSelect implementation][k-select] defers exit by one timer turn; an internal `focusin` invalidates the ticket. [Picker tests][k-focus] exercise Chromium `base-select` and Tab. Wait for confirmed exit in tests. |
| [Kit #66][i66] · 01:44:45 | [#68][p68] · 01:44:43 | [6720069][m68] | `schedule_update()` reapplies the owner's volatile `select.value` after commit, even if rejection changes no signal. [Controlled test][k-tests] checks focus, event counts, DOM and `FormData` after reconciliation. |
| [Kit #67][i67] · 01:44:45 | [#68][p68] · 01:44:43 | [6720069][m68] | [Preset example][k-presets] and [focus regression][k-tests] document the owner clearing the selection on external view change. Same-value picks retain native semantics. Keep the mounted select and placeholder. |

## Integration notes

**Dioform.** The [workspace][d-manifest] moves its family together to 0.11.0;
the [facade][d-facade] still has empty defaults and an optional `dioxus-field`
feature. Follow the [parsed input demo][d-demo], [helper guide][d-guide] and
[ADR 0056][d-adr]: use a text input with decimal input mode and forward focus
exit. Successful input updates the typed draft immediately. Commit alone
preserves `1.0`; blur formats it. A failed `-` survives blur. Cancel should
reset or replace the draft. A related replacement, even of the same value,
discards preserved spelling. Check caret behavior in the actual browser.
Keep `form.is_dirty() || !form.parse_errors().is_empty()` for pending edits;
only consume a started submission's snapshot. A spelling that parses to the
baseline alone does not make the typed draft dirty.

**Schemaform.** The [Dioxus quickstart][s-quick] shows binding and submission;
the [live preview example][s-preview] uses `use_memo` with
`form.reader().snapshot()`. [The implementation][s-snapshot] reads one form
borrow and clones JSON and retained validation findings. `state_revision` can
change without `data_revision`. Preserve blocked text, target and current
pointer even for missing optional values. Gate on `has_blocking_findings`;
schema validity alone misses parse, capability and external blockers. Keep
CAD diagnostics tied to their data revision and keep independent mechanical
validation. Arrow stepping and the IME composition guard remain host concerns.

Use the original nullable property schema and seed JSON. Avoid stripping nulls
on load or recreating absent members from defaults. [Core semantics][s-presence]:
`materialize` creates an object from absence or null, `set_null` discards
descendant edits, and `remove_value` requires an optional member. Nullable
arrays and nullable object items remain [unsupported][s-limits]. Add
`.with_fixed_object(...)` to the [kit structure][k-structure] alongside shell
and collection. The [official renderer example][s-render] preserves the supplied
focus target, ARIA, authorized actions, help, findings and bound children once.

**Kit and build requirements.** All three manifests declare edition 2024 and
Rust 1.92 minimum. The [kit manifest][k-manifest] retains `dioxus` 0.7 with
`lib`, `dioxus-field` 0.9.0 and [`dioxus-primitives` 0.0.1][primitives] at
`8db95e8d6e024f3181547100ba74724db0793780` with `router`. Its defaults are
empty; `web` and `desktop` opt into the preview. Keep the host renderer's
`Document` provider for [Schemaform DOM operations][s-adapter] and the kit's
deferred exit. [PR #70](https://github.com/sagikazarmark/dioxus-daisyui-components/pull/70)
also adds native submission for listbox `Select` and single-thumb `Slider`.
#71 removes the component install manifest's `ahash` workaround; the M2.5
workspace already locked `ahash` 0.8.17.

* Keep registry [Dioxus 0.7.10][dx-index] and [dioxus-field 0.9.0][field-index],
  latest non-yanked stable versions at inspection. Dioxus 0.8.0-alpha.4 is a
  prerelease. Verify a single source per shared type in the locked WASM tree.
* [Schemaform's workspace][s-manifest] moves `jsonschema` and `referencing`
  from exactly 0.65.0 to exactly 0.66.1. `serde_json/arbitrary_precision` is
  still enabled. Keep the `Number` timing adapter and [wire control](../m2.5/upstream/schemaform/wire.rs).
* The [kit preview][k-npm] allows Tailwind and its CLI `^4.3`, daisyUI
  `^5.8.3`; its [lock][k-lock] uses 4.3.3 and 5.8.3. Studio's existing
  [Tailwind][tw] and [CLI][cli] 4.3.5 and [daisyUI][daisy] 5.8.3 match npm
  `latest` and satisfy those ranges. Keep `npm ci`. [CSS staging](../../scripts/css.py)
  discovers the locked kit through Cargo metadata and copies `src/components`
  to the [Tailwind scan root](../../web/app.css); the directory is unchanged.

[d-old]: https://github.com/sagikazarmark/dioform/commit/b756aafe48f513be56f55700df3752035e1f0609
[d-index]: https://index.crates.io/di/of/dioform
[d-release]: https://github.com/sagikazarmark/dioform/releases/tag/v0.11.0
[d-manifest]: https://github.com/sagikazarmark/dioform/blob/ceb1f2390536bc5dcb4b26b04f48a4c469cebfbc/Cargo.toml
[d-tip]: https://github.com/sagikazarmark/dioform/commit/6cd1a7dde97c735bb0d6a567db782138cacb657a
[d-impl]: https://github.com/sagikazarmark/dioform/commit/1a15e2c221ba1115bce3c532b054e4f8cdc8fffd
[s-old]: https://github.com/sagikazarmark/schemaform/commit/b06754b5339202b2aa37660b9ee2f084af1151d3
[s-index]: https://index.crates.io/sc/he/schemaform
[sd-index]: https://index.crates.io/sc/he/schemaform-dioxus
[s-release]: https://github.com/sagikazarmark/schemaform/releases/tag/v0.10.0
[s-manifest]: https://github.com/sagikazarmark/schemaform/blob/29513acb0f05df949b61da38092c5a18336fc44c/Cargo.toml
[k-old]: https://github.com/sagikazarmark/dioxus-daisyui-components/commit/bc4656cef841c87b4483c05aa407de0e34aecf64
[k-manifest]: https://github.com/sagikazarmark/dioxus-daisyui-components/blob/c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615/Cargo.toml
[k-releases]: https://github.com/sagikazarmark/dioxus-daisyui-components/releases
[k-index]: https://index.crates.io/di/ox/dioxus-daisyui-components
[k-range]: https://github.com/sagikazarmark/dioxus-daisyui-components/compare/bc4656cef841c87b4483c05aa407de0e34aecf64...c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615
[i145]: https://github.com/sagikazarmark/dioform/issues/145
[i146]: https://github.com/sagikazarmark/dioform/issues/146
[p147]: https://github.com/sagikazarmark/dioform/pull/147
[p148]: https://github.com/sagikazarmark/dioform/pull/148
[m147]: https://github.com/sagikazarmark/dioform/commit/6120152d8ea102fd83e9282404b592ca9e62b792
[m148]: https://github.com/sagikazarmark/dioform/commit/747a65199a8e9ccf9542b711d567fa02d4cedf16
[i89]: https://github.com/sagikazarmark/schemaform/issues/89
[i90]: https://github.com/sagikazarmark/schemaform/issues/90
[i91]: https://github.com/sagikazarmark/schemaform/issues/91
[p92]: https://github.com/sagikazarmark/schemaform/pull/92
[m92]: https://github.com/sagikazarmark/schemaform/commit/ede82700719be99e399429e7a00ed614c4e2c305
[i65]: https://github.com/sagikazarmark/dioxus-daisyui-components/issues/65
[i66]: https://github.com/sagikazarmark/dioxus-daisyui-components/issues/66
[i67]: https://github.com/sagikazarmark/dioxus-daisyui-components/issues/67
[p68]: https://github.com/sagikazarmark/dioxus-daisyui-components/pull/68
[m68]: https://github.com/sagikazarmark/dioxus-daisyui-components/commit/672006923a0ac974610a74ceeaac5ba9471ee304
[d-facade]: https://github.com/sagikazarmark/dioform/blob/v0.11.0/crates/dioform/Cargo.toml#L13-L28
[d-demo]: https://github.com/sagikazarmark/dioform/blob/v0.11.0/demo/src/examples/parsed_inputs.rs#L44-L85
[d-guide]: https://github.com/sagikazarmark/dioform/blob/v0.11.0/docs/input-helpers.md#formatting-on-focus-exit
[d-adr]: https://github.com/sagikazarmark/dioform/blob/v0.11.0/docs/adr/0056-preserve-successful-edits-until-focus-exit.md
[d-tests]: https://github.com/sagikazarmark/dioform/blob/v0.11.0/crates/dioform/tests/parsed_editing.rs#L15-L90
[d-submit]: https://github.com/sagikazarmark/dioform/blob/v0.11.0/crates/dioform/src/lib.rs#L10590-L10631
[s-quick]: https://github.com/sagikazarmark/schemaform/blob/v0.10.0/crates/schemaform-dioxus/examples/dioxus_quickstart.rs
[s-preview]: https://github.com/sagikazarmark/schemaform/blob/v0.10.0/crates/schemaform-dioxus/README.md#live-previews
[s-snapshot]: https://github.com/sagikazarmark/schemaform/blob/v0.10.0/crates/schemaform-dioxus/src/handle.rs#L547-L641
[s-test]: https://github.com/sagikazarmark/schemaform/blob/v0.10.0/crates/schemaform-dioxus/src/handle.rs#L1508-L1599
[s-roundtrip]: https://github.com/sagikazarmark/schemaform/blob/v0.10.0/crates/schemaform/tests/optional_fixed_object_facade.rs#L174-L233
[s-presence]: https://github.com/sagikazarmark/schemaform/blob/v0.10.0/crates/schemaform/README.md#L252-L257
[s-limits]: https://github.com/sagikazarmark/schemaform/blob/v0.10.0/README.md#capability-boundary
[s-render]: https://github.com/sagikazarmark/schemaform/blob/v0.10.0/crates/schemaform-dioxus/README.md#L651-L692
[s-browser]: https://github.com/sagikazarmark/schemaform/blob/v0.10.0/crates/schemaform-dioxus/tests/browser_csr.rs#L8664-L8772
[s-adapter]: https://github.com/sagikazarmark/schemaform/blob/v0.10.0/crates/schemaform-dioxus/Cargo.toml#L10-L20
[k-select]: https://github.com/sagikazarmark/dioxus-daisyui-components/blob/c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615/src/components/native_select/component.rs#L268-L351
[k-focus]: https://github.com/sagikazarmark/dioxus-daisyui-components/blob/c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615/tests/browser/native_select.spec.ts#L186-L233
[k-tests]: https://github.com/sagikazarmark/dioxus-daisyui-components/blob/c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615/tests/browser/native_select.spec.ts#L98-L146
[k-presets]: https://github.com/sagikazarmark/dioxus-daisyui-components/blob/c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615/src/components/native_select/docs/examples/presets.rs
[k-structure]: https://github.com/sagikazarmark/dioxus-daisyui-components/blob/c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615/src/components/schemaform_daisyui/component.rs#L149-L166
[k-npm]: https://github.com/sagikazarmark/dioxus-daisyui-components/blob/c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615/package.json
[k-lock]: https://github.com/sagikazarmark/dioxus-daisyui-components/blob/c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615/package-lock.json
[primitives]: https://github.com/DioxusLabs/components/tree/8db95e8d6e024f3181547100ba74724db0793780
[dx-index]: https://index.crates.io/di/ox/dioxus
[field-index]: https://index.crates.io/di/ox/dioxus-field
[tw]: https://registry.npmjs.org/tailwindcss/latest
[cli]: https://registry.npmjs.org/@tailwindcss/cli/latest
[daisy]: https://registry.npmjs.org/daisyui/latest
