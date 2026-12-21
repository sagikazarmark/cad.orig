# Upstream investigation ledger

Initial check: no prior M2.5 ledger or submitted URLs in the checkout.
GitHub CLI active account verified as `sagikazarmark`.

## Filed and verified

2026-12-21, GitHub CLI 2.105.0. All eight submissions used `gh issue create
--repo … --title … --body-file …` after reading the exact local body,
checking its digest and rechecking all-state issues **and** PRs. Each URL
was recorded immediately and verified with `gh issue view` (repository,
author, number, title, body, open state). The `drafts/` copies are the
public text. No blocked drafts, comments, labels, pushes or pull requests.
The [verification record](verified.json) includes a second read of all
eight issues and checksums of the matched body files.

The linked investigations contain versions, standalone consumers, test
commands, prior art, searches, classifications and details for each row.

| Repository and evidence | Pin / latest release → tested main | Disposition |
|---|---|---|
| [Schemaform](schemaform.md) · [repro](schemaform/) | 0.9.0 `b06754b` → `dfb76c2` | Enhancements #89–91. Presentation visibility hides some invalid states; explicit null needs different semantics from absence; group layout needs its own slot even for ordinary objects. #9 explicitly deferred that slot until a concrete need. |
| [DaisyUI components](daisy.md) · [repro](daisy/) | `bc4656c` → same, no release | Bugs #65–66: internal focus transitions and controlled value divergence. Docs #67: native reselection behavior is expected; resetting on external changes allows repeat picks and classic keyboard navigation. |
| [Dioform](dioform.md) · [repro](dioform/) | 0.10.0 `b756aaf` → `3dc22c5` | Enhancement #145 preserves successful text opt-in; documentation #146 distinguishes typed validation and actual submission. |

Final issue and PR searches included `“blocked edits” “canonical data”`,
`“nullable” “object” in:title`, `“fixed-object” “renderer” in:title`,
`“NativeSelect”` plus `focus`, `controlled` or `preset` in titles,
`“use_number” “decimal”` and `“validate_for_submit” in:title`. Broader
queries also found [Schemaform PR 68](https://github.com/sagikazarmark/schemaform/pull/68)
(read-only presentation) and [Dioform 28](https://github.com/sagikazarmark/dioform/issues/28)
(ownership of handles). Neither implements the requested behavior.

### Public submissions

- [schemaform-dioxus: expose a reactive read of canonical data, blocked edits and validation status](https://github.com/sagikazarmark/schemaform/issues/89) · [submitted body](drafts/schemaform-live.md)

- [Support distinct absent, null and object states for optional fixed-object properties](https://github.com/sagikazarmark/schemaform/issues/90) · [submitted body](drafts/schemaform-nullable.md)

- [schemaform-dioxus: add a fixed-object renderer for group layout and presence actions](https://github.com/sagikazarmark/schemaform/issues/91) · [submitted body](drafts/schemaform-fixed-object.md)

- [NativeSelect: opening or navigating the base-select picker fires on_focus_exit](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/65) · [submitted body](drafts/daisy-focus-exit.md)

- [NativeSelect: a declined controlled change leaves the rejected option in FormData](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/66) · [submitted body](drafts/daisy-controlled-value.md)

- [NativeSelect: show how to clear a preset when the view changes externally](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/67) · [submitted body](drafts/daisy-repeatable-presets.md)

- [Allow use_number to preserve decimal text until Focus Exit](https://github.com/sagikazarmark/dioform/issues/145) · [submitted body](drafts/dioform-spelling.md)

- [Document why validate_for_submit() can return true with a parse blocker](https://github.com/sagikazarmark/dioform/issues/146) · [submitted body](drafts/dioform-submit.md)

## Other dispositions

* **Already documented / local decoder.** [Schemaform #31](https://github.com/sagikazarmark/schemaform/issues/31)
  and [#41](https://github.com/sagikazarmark/schemaform/issues/41) cover
  `serde_json/arbitrary_precision`. [wire.rs](schemaform/wire.rs) reproduced
  flattened `f64` failure without Schemaform; the versions and controls
  are in [the investigation](schemaform.md). Keep the `Number` adapter.
* **Supported.** [Dioform](dioform.md) has reactive dirty and parse readers.
  The pending predicate needs both; #146 addresses interpretation of the
  submit API. There is no separate pending-edits API request.
* **Intentional.** [DaisyUI](daisy.md) selection does not commit the same
  value twice. Clear a controlled value on an external change; #67 covers
  the example. No command-mode API request. No proposed change to the
  behavior of a native select.
* **Local integration.** The IME arrow handler and optional group CSS
  selector belonged to this application. The probes in [testing](../testing.md)
  exercise the fixes.
* **Insufficient evidence for an upstream size defect.** The [held-feature
  probes](../attribution.md) separate validator, rendering and kit usage.
  They establish costs, without demonstrating a redundant shipped dependency
  that a supported upstream change could safely eliminate. The plain shell's
  missing `web-sys/Location` feature is outside the three repositories.

No unresolved drafts or ambiguous submissions. For a rerun, check these
URLs and the linked investigation records before any new search.
