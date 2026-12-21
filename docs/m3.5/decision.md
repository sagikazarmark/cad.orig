# M3.5 decision: conditional go for M4

Proceed with **private, experimental development within the current
assembly limits**. Sustained editing, generation, source disclosure and
independently read manufacturing geometry passed the checks below. Keep
the current renderer defaults. The major open performance question is
WebGPU pacing on a physical desktop. This checkpoint does not approve
distribution, expand the document model or start M4.

| Gate | Finding |
|---|---|
| Live editing | **Pass.** The 5,000-edit repeat plateaued with full history. No recurring live allocation slope or User Timing buildup was observed. |
| One-bay generation | **Pass.** Worst directional p95 813 ms in three quiet candidate runs, 0/120 above 1 s. The same M3 revision also passed; no demonstrated UI speedup. |
| Motion | **Mixed.** WebGL2 ≤17.5 ms p95 on headless and Xvfb. NVIDIA WebGPU missed on Xvfb (52.9 ms with three views, 48.9 ms with one). SwiftShader missed three of four action/view cases. No motion builds, new geometry uploads or measured drift. |
| Geometry, source and recovery | **Pass on public cases.** No incorrect manufacturing, unexpected sentinel disclosure or data loss observed. Source-bearing artifacts still require care. |
| Physical presentation, vendor STEP, attended usability | **Unverified.** See below. |

Before making a hardware responsiveness claim, changing backend defaults
or increasing limits, run the [physical replay](testing.md#physical-display-replay-and-capture)
and record input, submissions and presented frames together. If WebGPU
misses there, isolate the single-view case first. Complete the attended
review before treating the warning and recovery flow as user-validated.
Reopen the decision for any reproducible data loss, incorrect manufacturing,
unannounced source disclosure or unbounded routine retention.
See [timing samples and interpretation](benchmarks.md).

## Scope and reproducibility

Start: `973d7608325a55e2a2b87afb2b01a58aca849523` on main. The
[plan](plan.md) predates the changes. Tested application and clean
release archive: **`7d27c97bb158ff4bd90f8fed9f386d6298f4eb9a`**.
`be4bb52` extends STEP tests. `92b8fd5` adds offline assertions,
replacement profiling and a single emulation command for the resize
test. Later changes record evidence, documentation and offline checks.
The [offline replay](testing.md) passed from an isolated archive of
`a34c3ba9f70b937291d5e10d5efc466f08ec2452`, with output identical to
the working checkout. From the tested release to that archive six
scripts changed (+166/−33); the application and dependency diff is empty.
The decision and README links follow in a documentation-only commit.

```sh
git diff --stat 973d760 7d27c97 -- crates
git diff --exit-code 7d27c97 HEAD -- crates web Cargo.toml Cargo.lock package.json package-lock.json
git diff --stat 7d27c97 HEAD -- scripts
sh scripts/check35.sh summary
```

Eight application files changed (+226/−35), all in Studio and the
Dioxus parameter adapter. `9cd1d7e` changes field lifetimes, STEP
history and warnings; `53897bf` keeps Dioform conversions stable during
cancellation; `7d27c97` removes the automatic browser timing recorder
from Studio startup. See [retention evidence](memory.md) and
[upstream ledger](upstream/issues.md). No dependency upgrade, change
to the kernel, CLI, worker protocol, drawing backends, renderer defaults,
export formats or document versions. The single-parent graph and named
anchors retain their semantics. Keep the 16-definition/32-occurrence
limits and [distribution restrictions](../m1/distribution.md). Nothing
here establishes print strength, dimensional fit or permission to share.

## Correctness and sharing

* **Release gate passed:** [clean check3](evidence/gate/gate35.log),
  both independent geometry suites and Chromium, Firefox and Linux WPE.
  The separate [smoke and hardware procedures](testing.md) distinguish
  functional tests from measurements.
* **Sustained editing passed the declared bound:** all three 1,000-edit
  sessions, the independent 5,000-edit repeat, 1,000 consecutive
  cancellations and 500 replacement cycles. M3 held 58,249,585 live
  bytes after 5,000 attached edits; the candidate held 2,119,875.
  Across the last 4,800 edits it gained 119 bytes and zero blocks.
  The [profiles](memory.md) distinguish bounded history, spare WASM
  pages and browser timing entries. Keep the local workarounds until
  the linked removal tests pass.
* **Scale passed at current limits:** 16- and 32-occurrence chains and
  sibling groups could be picked, moved, undone, saved, reopened and
  exported. The [32-occurrence chain](evidence/scale.json) release p95 reached
  56.70 ms. No new geometry uploads during movement. The CLI accepted
  the inclusive limits and rejected one beyond either.
* **Plate workflow:** the [desktop and narrow tour](evidence/tour/assembly.json)
  opens v1, attaches both spacers, verifies (±26, 0, 6), measures 52 mm,
  checks the separate mesh estimate, moves, undoes, applies rotations
  (23°, −37°, 41°) and translation (3, −4, 7), detaches, undoes, saves,
  redoes and reopens. The release save matches the existing
  [M3 public example](../m3/evidence/tests/edited.json). The independent
  [native and worker comparison](evidence/gate/assembly-reports/edited.json)
  checks world-space bores and the asymmetric notch, including rejection
  of a reversed plate. [Replay](testing.md).
* **Source disclosure:** [STEP checks](references.md) passed for the
  wedge and generated drilled bracket. Save, per-part and full manifests
  and ZIP preserve source. Visible warnings and accessible descriptions
  precede those Studio actions, even with the reference hidden. CLI
  config, manifest, archive and JSON output must be kept private. Share
  only reviewed loose geometry with permission. The three-solid
  manufacturing case excludes references while keeping the attached
  washer at the expected pose. Contact, overlap, separation and unknown
  are distinct. Treat unknown as unresolved.
* **Upstream:** filed and verified [dioxus-field #28](https://github.com/sagikazarmark/dioxus-field/issues/28),
  [dioxus-daisyui-components #72](https://github.com/sagikazarmark/dioxus-daisyui-components/issues/72)
  and [Dioform #152](https://github.com/sagikazarmark/dioform/issues/152).
  Existing Dioxus work covers related signal lifetime and timing issues.
  No outstanding drafts. No upstream code changes.

## Unverified

* No authorised real STEP was available, including the optional 85115.
  Single-solid synthetic evidence cannot establish arbitrary vendor-file
  compatibility. Keep the [private replay limits](references.md).
* No attached physical screen, native Wayland desktop, Safari/Metal or
  human participant. The [capture instructions, results template and
  timed 30-minute review](testing.md#physical-display-replay-and-capture)
  remain open. Linux WPE does not establish Safari compatibility.
* The live allocator covers UI Rust only. Page heap snapshots, worker
  capacity and app cache counters cannot rule out every process, driver
  or OCCT allocation. No test establishes indefinite stability.
