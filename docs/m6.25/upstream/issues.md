# Upstream · 2026-12-22

Read M6.2, M6.1, M6, M5 follow-ups and M2.5 ledgers. Rebuilt the
[two-cube probe](../../m6.2/upstream/alias.rs) in an isolated source
copy with verified OCCT 8.0.2 rev0 and locked release Cadrum 0.9.3
(pin and latest non-yanked sparse index release). Same reference:
`Err(Boolean("BOPAlgo_CellsBuilder reported errors"))`; independent
operands: `Ok(999.9999999999998)`. Checked borrowing PR 352 and builder
PR 170, `common/boolean.rs`, GitHub issue and PR searches across states
for same solid, same operand, CellsBuilder, alias, duplicate operands,
same shape and self-intersection. Only discussion #235 was about licensing.
CONTRIBUTING prefers Issues. Filed [clarification #362](https://github.com/lzpel/cadrum/issues/362)
with [this text](alias.md); verified title and OPEN via `gh issue view 362 -R lzpel/cadrum`.
No established guarantee, cause or regression range.

Separately rebuilt the [cap example](../../m6/upstream/issues.md);
10 faces / 9 IDs, [#317](https://github.com/lzpel/cadrum/issues/317)
still open. No duplicate. Both builds used `scripts/verified.sh cargo run
--release --locked -p generators --features kernel --example NAME` with
the reproducer in the temporary examples directory. Missing wasm-opt,
reader libraries and the original plate-specific frame assertion were
local setup/test issues. No other reproduced upstream defect.
