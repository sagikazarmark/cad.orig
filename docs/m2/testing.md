# Reproducing Part Studio M2

Start with the [local build and tour](../../README.md#local-quickstart).
All checks here are local. Keep CAD downloads, derivatives, screenshots
and benchmark data private. No accounts, model server or original
manufacturer files are required for the release route tests.

## Linux release checks

Use the pinned `devenv shell` at the repository root. Supply a working
container engine and Chromium separately. The [tracker](plan.md) lists
versions. Cargo, npm and the SDK need network access or populated caches.
The worker lint step runs `rustup component add clippy` in a fresh SDK
container, which needs network access with the pinned image.
Use `scripts/verified.sh` for native kernel commands: it checks OCCT
against the pinned SHA-256 before extraction.

```bash
export ENGINE=podman                   # or docker
export CHROME="$(command -v chromium)"
sh scripts/check2.sh
```

For the software profile here, also set `SOFTWARE=1`, `VK_DRIVER_FILES`
and `VK_ICD_FILENAMES` **before** the command. Both ICD variables name
the `vk_swiftshader_icd.json` from Chromium. This enables unsafe software
test flags on loopback. For RTX WebGL2 I unset `SOFTWARE`, pointed both
variables at the NVIDIA ICD and set `NO_GPU=1` for the assembly and timing
scripts. That switch hides the browser WebGPU API; the observed GL adapter
identifies the hardware. Use the actual backend and adapter in the logs.

[check2.sh](../../scripts/check2.sh) extends the [M1 suite](../../scripts/check1.sh).
It exercises native tests with and without the kernel, strict Clippy, CLI
discovery and geometry, release WASM, the pinned worker SDK, application
graphs and Chromium automation. For a single browser test, use an existing
`dist/` and run the corresponding command below. Each starts a loopback
server. Use a fresh `RESULTS` directory per script for archived evidence.

```sh
mkdir -p out
python3 scripts/graphs2.py >out/graphs.json
node scripts/forms1.mjs
node scripts/slices2.mjs
node scripts/routes1.mjs
node scripts/test1.mjs
node scripts/parts1.mjs
node scripts/assembly2.mjs
node scripts/recovery05.mjs
```

The [combined native run](evidence/tests/native.json) passed 58 release
tests across CLI, model, parameters, generators, forms, runtime and kit
before the scheduling follow-up. The [separate runs](evidence/tests/release.json)
include the additional scheduler case, preview tests, local reference
qualification, the SDK worker lint and strict Clippy with separate web
and native feature sets. Test counts overlap; don't sum across profiles.

`graphs2.py` inspects separately resolved release applications; combining
UI and kernel packages in a workspace test can unify optional features.
[The graphs](evidence/graphs.json) exclude the renderer and kernel from
the standalone form application and exclude Dioxus, Dioform, Schemaform
and wgpu from both generation applications. Tailwind and daisyUI run at
build time. For a prefix-hosting check expose only `dist/` at a path
prefix on loopback. I used a temporary document root with a `parts`
symlink to `dist/` and ran `ROOT=http://127.0.0.1:$PORT/parts node scripts/routes1.mjs`.
[All eight URLs passed](evidence/tests/prefix.log), including assembly
with three canvases.

## Browser matrix

| Environment | Backend | Checks and evidence |
|---|---|---|
| Chromium 157.0.8103.78, headless Linux | WebGPU, Google SwiftShader | [M1 catalog](evidence/tests/final-studio.json), [assembly](evidence/assembly/final-webgpu.json), three linked views, editing, exports and width changes. |
| Same Chromium, WebGPU API hidden | WebGL2, ANGLE Vulkan, GeForce RTX 3060 | [Assembly](evidence/assembly/final-webgl.json), [individual parts](evidence/tests/parts.json), three views, visibility, picking, resize, 20 placements and warm reuse; [timed workloads](benchmarks.md). |
| Chromium, GPU API hidden | Forms only | [Planner](evidence/migration/forms.json), [washer and placement](evidence/slices/slices.json), nested edits, keyboard, themes, no CAD worker. |
| Linux Firefox 160.0.1 under Xvfb | WebGL2, reported llvmpipe or similar | [Migration](evidence/compat/compat-firefox.json) and [final](evidence/tests/compat-firefox.json): enclosure and rack, linked selection, resize, JSON and STEP. |
| Linux Playwright WebKit 27.2 (WPE) | WebGL2, masked Apple GPU string | [M1 discrepancy and fix](baseline.md), [migration](evidence/compat/compat-webkit.json) and [final](evidence/tests/compat-webkit.json) with pixel assertions. This is separate from Safari. |

These are functional checks of specific builds and adapters. Physical
display pacing, Safari, mobile devices, WebKitGTK and hardware WebGPU
performance were outside these runs. Narrow layouts used Chromium
viewports. See [the Linux browser setup](baseline.md) for executable
variables and [the comparison method](benchmarks.md) for timing limits.

### What the checks prove

* [Before](baseline.md) and [after](migration.md#checkpoint-verification)
  cover the migration checkpoint `9374003`. Partial-number spellings,
  nested list identity, diagnostics, reordering, hidden-field repair and
  external replacement are tested through the browser. The new
  [authoring check](authoring.md) uses a separate build with one added
  component. The main release rejects that component.
* [Sample](evidence/assembly/mount.png) · [edited and selected](evidence/assembly/edited.png)
  · [360 px layout](evidence/assembly/narrow.png) · [saved edit](evidence/assembly/edited.json).
  `assembly2.mjs` checks stable occurrence IDs, plate styles, instance picks,
  display-only changes with no build, incomplete placement edits and a
  delayed export, shared and independent definitions, reference state,
  coalesced undo/redo, save, reopen, unsupported version and restart.
  Selection is linked via the current scene's revision and instance index.
  The inspector keeps the stable ID after a rebuild; old face hits clear.
* [Recovery](evidence/migration/recovery2.log) injects obsolete and current
  errors, worker loss, malformed messages, traps and timeouts in the lab.
  It exercises actual WebGL context loss and canvas recovery. The scheduler
  also has [independent ticket and draft tests](../../crates/cad-runtime/tests/scheduler.rs).
* The [render lab](evidence/tests/lab.json) passed twelve Chromium cases
  under SwiftShader: separate and dual backends, null adapter, rejected
  device, unavailable graphics, actual WebGPU device destruction and
  recovery, twenty top-view remounts, exports and frame sampling.
  Run `node scripts/test05.mjs` with `auto`, `webgl`, `webgpu` and the
  worker built. This additional check needs WebGPU support.
* [Geometry](geometry.md) covers the original five M1 configurations and
  two assembly configurations with independent readers. [Cache](cache.md)
  covers quality, rollback and eviction. [Rack](rack.md) documents exact
  invalidation keys. Mechanical suitability needs separate review.

For the earlier Studio workload I also ran a short regression check on
the RTX, including picking, orbit, tray, four spacers, downloads, bad
input, injected worker failure and restart:

```sh
ROUNDS=1 EDITS=2 COMPLEX_EDITS=2 PICKS=2 SWITCHES=1 NO_GPU=1 \
  RESULTS=out/bench1-final node scripts/bench1.mjs
python3 scripts/summary1.py out/bench1-final/results.json
```

The [M2 benchmark](benchmarks.md) provides the paired timing evidence.

## Scheduling and draft boundaries

The Studio path for typed numbers and continuous gestures keeps one
150 ms delay in the Rust scheduler. Every edit immediately supersedes
pending downloads. An accepted menu choice, file load, explicit placement
or structural change can use `Scheduler::commit`; this queues the new
revision without waiting for another keystroke. A busy worker still has
one pending design. After a response, only the newest revision can
replace a preview. Both paths use the same headless validators.

For M1 generated panels, a blocked edit projects to an invalid Design
and cancels pending builds. The experimental editor keeps its last accepted
document separately. An invalid parameter or dirty placement inhibits
Save and export; cancellation can restore eligibility without a new
build. A download already in flight is discarded even if the draft is
then cancelled. Choosing a different occurrence discards unapplied input,
announces that change and remounts both editors. Open JSON starts a new
history on success. A rejected file preserves the current document.

History holds up to 64 document snapshots plus the inspector occurrence
ID. Changes to a single field while typing coalesce until focus exit;
pointer release ends a continuous gesture. Applying a placement records
one change, including the name and all coordinates. A new accepted edit
clears redo. Undo/redo use fresh revision tickets. Cameras and preview
visibility stay outside history. Choosing **Clear selection** clears
the viewport highlight; the inspector keeps its active occurrence.

## Clean source replay

**The full [check2 run](evidence/tests/check2.log) passed** in a second
empty directory using the final application sources (`2e156ad` plus the
runner committed in `015b10a`). The combined release profile passed 59
tests; the separate kernel-free profile passed 26, with overlapping cases.
The runner also exercised Clippy, release builds, the CLI, browser flows,
recovery and native reconstruction. The edited STEP had three solids and
a total volume of 8,637.56 mm³. All 14 Studio and worker asset hashes
matched the [timed release](evidence/perf/final.json). The graph report
and saved edit also matched byte for byte. This run reused build and
dependency caches as below, rebuilt project sources and allowed network
access for the SDK lint step.

I archived `65b9454`, the first complete editor, into an empty directory.
The [release log](evidence/tests/clean.log) records the verified SDK inputs,
browser flows and hashes. The run reused the global Cargo cache, release
build cache, copied worker dependency/target caches, cached OCCT archives,
local SDK image and npm cache. I touched project sources in the copy to
force recompilation, ran `npm ci --offline --no-audit`, generated CSS from
the locked kit and built fresh static directories. npm 11 warned about
the unapproved optional `@parcel/watcher` install script. CSS generation
succeeded without approving an install script. The three WASM hashes and
Studio CSS hash matched the corresponding working release. This was an
offline source and integration check with warm dependencies.

To repeat with new build directories, enter `devenv shell`, set the
variables above, then:

```bash
set -euo pipefail
mkdir -p out
work=$(mktemp -d "$PWD/out/m2-source.XXXXXXXX")
git archive HEAD | tar -xf - -C "$work"
export OCCT_CACHE="$PWD/target/occt-cache"
cd "$work"
sh scripts/check2.sh
```

The archive excludes the original assignment, private reference inputs
and ignored build outputs. The later scheduling change (`7fdb9fd`) keeps
the same file format, worker and geometry. Its measurements are reported
separately from the first editor build.
