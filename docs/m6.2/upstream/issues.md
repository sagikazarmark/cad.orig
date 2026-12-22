# Upstream review · 22 December 2026

No new confirmed public defect or pending submission. No external writes.
Read the [M6.1 ledger](../../m6.1/upstream/issues.md), [M6 cap
reproduction](../../m6/upstream/issues.md), [forms ledger](../../m2.5/upstream/issues.md)
and [Prepare follow-ups](../../m5-followups/upstream/issues.md). Rechecked
with `gh api -X GET search/issues -f 'q=repo:OWNER/PROJECT TERMS'` without
state or type filters (targeted results, including PRs).

* `lzpel/cadrum caps`: [#317](https://github.com/lzpel/cadrum/issues/317)
  remains open; [#325](https://github.com/lzpel/cadrum/pull/325) closed.
  Keep the existing pin, use analytic frames and never identify historical
  features by mesh face. The expected disjoint common failure follows the
  [single-result contract](https://github.com/lzpel/cadrum/blob/eec78062bae679cbf4b6645b507fda57005c6253/src/common/boolean.rs).
* `DioxusLabs/dioxus composition input`: reviewed search hits including
  [beforeinput](https://github.com/DioxusLabs/dioxus/pull/5581). A local
  ambiguity between Dioxus Action and the solid action enum, key placement
  and signal borrowing errors were application code.
* `sagikazarmark/dioxus-daisyui-components NativeSelect`: #65–67 closed,
  [PR 68](https://github.com/sagikazarmark/dioxus-daisyui-components/pull/68).
  `sagikazarmark/dioform validate_for_submit`: [#146](https://github.com/sagikazarmark/dioform/issues/146)
  closed. `sagikazarmark/schemaform canonical data`: [#89](https://github.com/sagikazarmark/schemaform/issues/89)
  closed. Preserve the existing bindings. Recursive expressions, explicit
  command submission and port rewiring remain application responsibilities.
* Offline SDK Clippy component fetch failure is environmental. No new
  upstream contract violation to isolate on pin and latest, file or draft.
