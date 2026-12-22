# Defect review · 22–23 December 2026

Checked the [prior ledger](../../m6.25/upstream/issues.md) and its earlier
references, then repeated both small synthetic controls in the isolated
checkout. Locked Cadrum 0.9.3 with verified native OCCT 8.0.2 rev0.
Use `scripts/verified.sh cargo run --locked --release -p generators
--features kernel --example NAME` in a disposable copy with the indicated
source in `crates/generators/examples/NAME.rs`.

| Control | Observed | Disposition |
|---|---|---|
| [alias](../../m6.2/upstream/alias.rs) | Same reference: CellsBuilder error; independent coincident cubes: 999.9999999999998 | Existing [#362](https://github.com/lzpel/cadrum/issues/362), clarification open. |
| [cap](../../m6/upstream/issues.md) | 10 faces, 9 IDs | Existing [#317](https://github.com/lzpel/cadrum/issues/317), item 14, open. Keep construction frames. |

Verified both by `gh issue view NUMBER -R lzpel/cadrum --json title,state,url,updatedAt`.
No new public filing or upstream changes. No private payload or ZIP was sent.

* Local: the assembly timing probe raced initial mount; it now waits for
  the accepted frame. A comparison capture included variable timing text;
  the pixel assertion hides that text. Old test assumptions about tree
  order and scope were corrected using occurrence IDs. The reader's mesh
  integrals differed by less than 0.000000001 mm³; compare rounded reports
  only after checking each mesh and exact volume independently.
* Local: two display stress loops hit timeouts during repeated worker
  creation. The browser, worker and page were all under test; that evidence
  cannot assign cause to a dependency. See the [decision](../decision.md).
* Environment: pinned worker Clippy needed a toolchain component absent
  from the offline image. Expat ABI and headless Firefox graphics support
  are host issues. The strict CSP control reproduces the known eval
  restriction; the existing forms/IME control runs under the compatible
  policy. No weakened CSP was shipped.
