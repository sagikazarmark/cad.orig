# Upstream disposition

No new independently reproduced upstream defect; zero filings, drafts,
PRs or upstream edits. Rechecked the [M3.5 reproducers](../../m3.5/upstream/issues.md),
[M4 ledger](../../m4/upstream/issues.md) and [M4.25 review](../../m4.25/upstream/issues.md).
Queried GitHub via `gh api repos/sagikazarmark/REPO/commits/main` and
`gh api 'repos/sagikazarmark/REPO/issues?state=all&per_page=100'`
(issues and PRs, open and closed, first page, binding/allocation titles).
The relevant existing reports are open:

* [dioxus-field #28](https://github.com/sagikazarmark/dioxus-field/issues/28)
  0.9.0, main `26e74aaa`. Keep explicit mounted bindings.
* [dioxus-daisyui-components #72](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/72)
  pin and main `c96d8371`. Keep controlled visibility inputs.
* [Dioform #152](https://github.com/sagikazarmark/dioform/issues/152)
  0.11.0, main `6cd1a7dd`. Keep keyed conversions.

Schemaform main `29513acb` matches the earlier 0.10.0 review. The startup
race was local: a list refresh invalidated the pending restore in Studio.
Delaying the same callback reproduced the Firefox symptom on Chromium.
The project panel uses native buttons with the existing DaisyUI styles.
The injected IDB exceptions, intentionally damaged input, browser
download throttling during automation and variable browser storage
usage provide no new minimal upstream reproducer. No private inputs
or diagnostics were sent.
