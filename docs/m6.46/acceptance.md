# M6.46 · Manual acceptance

> **Archived checklist.** The physical platform checks still apply to
> [current Studio](../viewport.md). The component recipes refer to the
> [historical checkout](../viewport.md#historical-checkouts).

Candidate `1bd0a963286da67bb9b18b9eebfc40f5e483b0e6`. All four decisions
are **HOLD**. This list covers evidence that requires equipment, a participant,
or an accountable owner. The [decision](decision.md) and [ledger](ledger.md)
track outstanding engineering work. Record the reviewer role, date,
artifact hash, result and private evidence reference for each item.
An unresolved requirement keeps the affected decision on hold.

## Physical platforms and accessibility · component, Studio and demo

- [ ] On physical hosts, verify Chromium WebGL2 and hardware WebGPU,
  Firefox WebGL2 and actual Safari/Metal on macOS. Record OS, browser,
  adapter, driver, scale, refresh, VRR, power and load. Include native
  backend coverage for any supported native target.
- [ ] Use two displays with different pixel densities. Move the window
  between them, resize, hide, restore and resume input. Check backing
  resolution, pointer alignment, picking, overlays, clipping, linked
  cameras, lighting, edges, shadows, AA and constrained quality.
- [ ] Capture actual presentation and missed frames with platform tools.
  At 60 Hz check ≥300 active intervals per condition and surface and
  p95 ≤33 ms. Report other refresh rates separately. Check GPU memory
  through remount, cancellation, loss and recovery, including after idle.
- [ ] With consent, spend ≥30 minutes per applicable session. Use only
  synthetic data, anonymous observations and disposable browser profiles.
  Test Tab/Shift+Tab, visible focus, keyboard selection and manipulation,
  screen-reader names and announcements, contrast, reduced motion,
  narrow touch, pen, two-finger pinch and each lift order. Interrupt
  gestures, lose focus, retry after graphics loss and verify no stale
  selection, stuck capture or late change. Record failures and time to recover.
- [ ] From `projects/dioxus-viewport` (see its `RELEASE.md`),
  run `just attended` after building the exact candidate. In a separate
  terminal use `just blank-card > "$run/card.json"` with a new private
  directory per platform/backend/task. Record the printed bundle hash and
  the raw trace's SHA-256. Run
  `just verify-card "$run/card.json" "$run/trace" "$revision"` against
  the same build. A reviewer must inspect observations and trace content
  and sign off. Keep raw traces private.

## Rights and ownership · publication and public demo

- [ ] Obtain written rights for inherited Rust, WGSL and assets. Resolve
  the [notice gaps](decision.md#distribution-review) against the exact
  artifacts, including generated JS, bindgen snippets, styles and any
  applicable attribution or source obligations. Approve public notices.
- [ ] Review current advisories, supported dependency versions, actual
  hosted CI and docs receipts. For publication, verify names and confusing
  variants, team access, repository and canonical URLs. Approve each
  version and digest, publication order, interruption and rollback plan.

## Separate changes of service

- [ ] **Studio owner:** review matched performance, retained memory,
  compatibility, recovery and export evidence. Verify a rollback to the
  original host, dependency paths, worker and lock together. Authorize a
  separately reviewed migration only after the blockers close.
- [ ] **Demo owner:** approve the exact production bundle, protected
  environment, domain, route, fallback, MIME types, security headers,
  caching and invalidation. Verify a rollback to a known-good bundle.
  Require separate authorization before enabling any deployment.

No public write, registry operation, migration or deployment is part of
this checklist.
