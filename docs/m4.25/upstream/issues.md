# Upstream review · 2026-12-21

No new report. Rechecked GitHub main trees, recent commits, all-state
issue lists (including PRs, paginated, titles filtered for binding,
allocation, memory, retention and leaks), and `gh issue view` on each
existing public reproduction. All three are still **open**:

- [dioxus-field #28](https://github.com/sagikazarmark/dioxus-field/issues/28):
  standalone fallback; 0.9.0, main `26e74aadadf89f92f06369b9c5f0b28126ce9f28`.
- [dioxus-daisyui-components #72](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/72):
  independent checkbox fallback, pinned and main
  `c96d8371c1b8e63e4f001d82fb1f7bd1a4ec5615`.
- [Dioform #152](https://github.com/sagikazarmark/dioform/issues/152):
  conversion on rerender; 0.11.0 `ceb1f2390536bc5dcb4b26b04f48a4c469cebfbc`,
  main `6cd1a7dde97c735bb0d6a567db782138cacb657a` changes test metadata.

Retain the [prior reproducers, owner guidelines and removal gates](../../m3.5/upstream/issues.md).
The UI pins still match those reports. Current Schemaform main
`29513acb0f05df949b61da38092c5a18336fc44c` is the 0.10.0 release.
No component library enters the viewport. Dioxus 0.7.10 logger timing
retention already has [PR 5921](https://github.com/DioxusLabs/dioxus/pull/5921).
The demo explicitly uses `launch_cfg`. Browser scheduling variation, a
test driver reading an SVG before projection settled, an older worker
compiler and a profiler counting attempted allocations do not establish
new independently reproduced upstream defects. No filing, draft or PR.
