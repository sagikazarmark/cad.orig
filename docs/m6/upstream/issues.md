# Upstream dispositions · 2026-12-22

No new public filing. One **already reported** identity problem was
reproduced; the other observations do not establish new upstream defects.
Searched the earlier `docs/*/upstream/issues.md` ledgers (including
[M5](../../m5/upstream/issues.md), [M5.5](../../m5.5/upstream/issues.md)
and [follow-ups](../../m5-followups/upstream/issues.md)). Searched both
states including PRs via GitHub `gh api -X GET search/issues -f
'q=repo:lzpel/cadrum history'` and separately `boolean`, `wasm`, `"caps"`
(37, 61, 72 and 9 hits respectively at lookup, targeted review of top
results). Inspected #317 body and #325 PR state via `gh api`.

* **Duplicate:** [lzpel/cadrum #317 item 14](https://github.com/lzpel/cadrum/issues/317)
  open. On MIT Cadrum `=0.9.3`, default features off, verified OCCT
  8.0.2 rev0, extrusion gives distinct located caps but a shared face ID,
  including on `Mesh::face_ids`. This is the binding's choice of identity.
  OCCT's shared TShape is expected. [PR #325](https://github.com/lzpel/cadrum/pull/325)
  discussed changing identity, failure handling and history; closed,
  `merged_at:null`. Items 5, 10, 15 and 20 already discuss missing
  builder lineage, queries and Boolean ancestry. Avoid a duplicate or
  assuming unmerged functionality. [Execution](../evidence/run.txt)
  and [source](https://github.com/lzpel/cadrum/blob/eec78062bae679cbf4b6645b507fda57005c6253/src/ffi.cpp#L787-L804).
* **Expected/limited:** `NotOne(0)` for disjoint common follows
  [build](https://github.com/lzpel/cadrum/blob/eec78062bae679cbf4b6645b507fda57005c6253/src/common/boolean.rs);
  split/merge ambiguity, no STEP history, no general public validity API
  and no empty-selection error guarantee. No independent new loss of
  documented lineage established. No OCCT defect isolated.
* **Local:** missing explicit static constructors in the early disposable
  worker, empty bindgen scaffold, storage exhaustion and corner reader
  classification. All resolved locally. No report to a compiler project.

Minimal synthetic native reproduction of the existing cap report, in a
scratch binary using the same dependency and verified wrapper; the
executed [probe](../../../experiments/m6/src/kernel.rs) also checks
triangles on both Z levels in Chromium. Desired for picking: ten distinct
keys for ten faces. Observed: nine. No private model or project payload.

```rust
use cadrum::{DVec3 as V, Edge, Solid};
use std::collections::BTreeSet;
fn main() -> Result<(), cadrum::Error> {
    let c = V::new(46.,26.,0.);
    let mut wire = vec![];
    for pair in [V::X,V::Y,-V::X,-V::Y,V::X].windows(2) {
        let (a,b) = (pair[0],pair[1]);
        let o = (a+b)*c;
        wire.push(Edge::line((a-b)*c+a*4.,o+a*4.)?);
        wire.push(Edge::arc_3pts(o+a*4.,o+(a+b).normalize()*4.,o+b*4.)?);
    }
    let s = Solid::extrude(&wire,V::Z*5.)?;
    let ids:BTreeSet<_> = s.iter_face().map(|f| f.id()).collect();
    println!("{} {}",s.iter_face().count(),ids.len());
    Ok(())
}
```
