# M6.3 · private review only

[Plan](plan.md) · [Walkthrough](guide.md). Native and worker through
b89b517; release browser used 60a9a40 host with the updated cache worker.
The host label cleanup at 3467064 passed wasm Clippy; the next release
run includes it. Run `just studio-snapshots DIR` with matched assets.

* Verified 68 kernel-enabled generator tests, including hot/cold scene
  and STL equality, label-only cache hits, pose reuse, shape misses and
  loss of producer. Native and wasm Clippy passed during development.
* Blank Chromium adapter, Arrange, save/reopen, assembly creation, shared
  replacement, undo/redo, fork, local replacement, preview lock, confirm,
  detach and reopen passed. World tool X was 82 mm (copy at 20 plus local
  62). Corrected a test assumption that ignored the duplicate offset.
  CLI rotated case matched (−20,87,29) then (−20,82,29), X→Y. Refused
  cycles, missing frame and nesting. Pre-snapshot CLI refused the component.
  Independently read single-instance browser and native STEP/STL/3MF;
  112862.126849 mm³ expected. The overlapping two-part attachment test
  is a transform control, unsuitable for manufacture.
* Initially the adapter bypassed caching because source exceeded the
  4096-byte key limit. With the scoped signature, 20 warm Duplicate/Undo
  cycles after two warmups all had zero solid builds. Main submitted
  frame from before Playwright click, median/p95 ms: 148.15/314.1 and
  180.6/331.9. Final worker cache one solid, one mesh (122704 B).
* M6.25 deferred editor-ui, faults, storage and readers passed: 63
  successful states per browser/native side. CAS, restart and history
  coverage there uses standalone parts. No claim for concurrent assembly
  authoring, full assembly interferences, physical fit or long-term
  retention of large assembly histories. These remain review items.

**Upstream ledger.** Revisited [prior findings](../m6.25/upstream/issues.md).
Cache bypass and the incorrect coordinate were local. No new issue.
Hold distribution. Preserve v2 snapshots and extracted part JSON; restore
matching e401dfd assets in a fresh profile for earlier projects only.

Subsequent independent checks on the same CLI and browser outputs
confirmed rotated world STEP, signed rows, bed placement, true overlap
and separation. See [final controls](../m6.4/decision.md).
