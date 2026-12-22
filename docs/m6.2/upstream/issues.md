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
* Offline SDK Clippy component fetch failure is environmental. Headless
  Firefox also refused WebGL. The same browser under Xvfb with software
  rendering presented the matching frame. Neither required upstream edits.

## Repeated operand in an intersection

The explicit replacement test changed `Intersection(shifted, box)` to
`Intersection(box, box)`. The release worker reported `build.kernel`.
Undo recovered. A second replacement by a distinct, overlapping feature
gave 800 mm³. No kernel changes or special evaluation paths.

Isolated [two-cube probe](alias.rs) on x86-64 Linux, Rust 1.100.1, verified
OCCT 8.0.2 rev0 and Cadrum 0.9.3 (default features off). The public
`https://index.crates.io/ca/dr/cadrum` also ended at 0.9.3. In a disposable
copy with locked dependencies:

```sh
cp docs/m6.2/upstream/alias.rs crates/generators/examples/
scripts/verified.sh cargo run --release --locked -p generators --features kernel --example alias
```

```text
alias: Err(Boolean("BOPAlgo_CellsBuilder reported errors"))
distinct: Ok(999.9999999999998)
```

Searched `lzpel/cadrum` for `"same solid"`, `"same operand"`,
`"CellsBuilder"` and `"duplicate" "boolean"` including closed issues
and PRs. Inspected [PR 170](https://github.com/lzpel/cadrum/pull/170),
`src/common/boolean.rs`, `src/common/error.rs` and `builder_cells` in
`src/ffi.cpp` on the pin. The expression collects borrowed operands; the
builder has a special case for one literal. The result type explicitly
allows a Boolean error. No documented guarantee found that the same shape
handle can occupy multiple slots successfully. Treat this as a reproducible
limitation with an unresolved contract. No public filing. Use distinct
operands with effective overlap; keep both the failure and recovery tests.
