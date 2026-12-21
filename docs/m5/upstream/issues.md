# M5 upstream ledger · 2026-12-21

Filed and verified [eftech93/dioxus-storage #26](https://github.com/eftech93/dioxus-storage/issues/26)
(OPEN), [standalone repro and environment](abort.md). The package manifest
identifies that repository. `gh api repos/eftech93/dioxus-storage` showed
main, last push May 3; `issues?state=all&per_page=100` included all 25
prior issues and PRs, no abort report. The bug template and main's
`dioxus-indexeddb/src/transaction.rs` still matched this case. Latest indexed
release 0.0.3. Tested twice on isolated origins/contexts. Only the generic
example went upstream.

```
gh issue create --repo eftech93/dioxus-storage --title '[BUG] Transaction::abort succeeds but a write through transaction.collection persists' --body-file docs/m5/upstream/abort.md
gh issue view 26 --repo eftech93/dioxus-storage --json state,url,title
```

See [prior review](../../m4.5/upstream/issues.md) for existing binding
reports. Missing strict options or an incompatible major version alone
doesn't establish a defect.

The mismatched Studio during the comparison change involved shared local
compiler outputs from different archives. No standalone upstream compiler
failure established. The first invalid rack move during mixed-version
testing selected the wrong bay; specifying B in both tabs resolved it.
No new viewport, form, OCCT or slicer defect was demonstrated. Keep the
existing controlled inputs and explicit bindings until their prior removal
tests pass. No upstream code changes.
