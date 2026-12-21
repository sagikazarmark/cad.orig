# M5 replay

Read the [plan](plan.md) and [profile gates](profile.md). Use a developer
shell with the [M4 reader, browser and container setup](../m4/testing.md).
Tested with Chromium 157.0.8103.78, Firefox 160.0.1, WPE WebKit 27.2,
OCP 8.0.1.1, lib3mf 2.5.0 and PrusaSlicer 2.9.7. Enable Python assertions.
Set `PYTHON` to the reader interpreter and put `prusa-slicer` on PATH.
Both native and SDK builds use the pinned, SHA-256 verified OCCT 8.0.2
archives. The reader calls the slicer with `--info` only. Keep all private
inputs out of replay. Use synthetic fixtures in disposable browser profiles.

```sh
export ENGINE=podman CHROME="$(command -v chromium)"
export OCCT_CACHE="$PWD/target/occt-cache" SLICER_INFO_ONLY=1
mkdir -p out
just summary project-summary m5-summary       # offline historical checks
npm ci
just m5-native project-native project-build
just m5-examples                             # CLI only
just m5-check                                # CLI, Chromium, readers and sample
just m5-sample                               # only the portable project in Chromium
just m5-storage                              # only the packaged IDB bridge
just m5-cross                                # Firefox/Geckodriver and WPE, Xvfb
just m5-third                                # tracked HEAD, separate compiler targets
```

For comparison, prepare a tracked checkout of `3d240594e773acc33e6f9e454ea0556c885ea5c1`
with `npm ci` and `just project-build`. Copy the matching `dist/studio`
and `dist/cad` directories together. Retain the old `cad` executable and
disposable synthetic fixtures separately. Never point `M45_DIST` at the
directory being rebuilt. For M4.5 regression `BASE_DIST` is the earlier
[pre-project build](../m4.5/testing.md) at `2da8921`, a different baseline.

```sh
export M45_DIST=/absolute/path/to/frozen-m45
export BASE_DIST=/absolute/path/to/pre-project
just project-full
M45_CLI=/path/to/frozen/cad M45_SMOKE=/path/to/m45/smoke just m5-compat
just m5-rollback
just m5-full
```

`m5-full` rebuilds, runs `scripts/check5.sh full` with fresh outputs,
then verifies the results offline. It includes both timing controls, the
portable project, bridge checks, mixed-version race and an allocator
build. With matching artifacts,
`DIST` selects a release, `PROFILE_DIST` selects a separate build made
with `sh scripts/profile35.sh "$dest" "$DIST"`. `just m5-browser`,
`m5-bench` and `m5-soak` run the individual Chromium stages. Specify
a new `RESULTS` directory per workflow. Run timing suites serially on
an idle system. Avoid simultaneous builds sharing a Cargo target, especially
between archives. Build the disposable third family separately; allow
space for fresh Rust and worker targets. Legacy release must run in a
[disposable tracked archive](../m4/testing.md) with `just legacy-release`.
Use `sh scripts/check4.sh smoke` for rack geometry and coupon regression,
`just configurator` for its extended workload. Do not copy entire result
trees into evidence: they can contain IDB profiles, downloads, credentials
from local tooling or source-bearing project files.

The existing read-only projects workflow runs native kernel tests,
the example CLI workflow and offline evidence checks through `just`.
CI does not run the browser, container SDK or slicer campaigns. No CI
job uploads the designs. To reuse a local Rust cache in the third-family
exercise only, set `THIRD_TARGET` to an absolute path and rebuild the
normal CLI afterward. Always give its container a separate worker target.

## What the assertions cover

* `m5-native`: defaults, presets, missing capabilities, unknown revisions,
  extreme bin dimensions, ordered comparisons, mixed project history,
  overlap and integer limits, all quarter turns, cache reuse and a
  single-recipe change. `native5.py`: discovery, extraction, materialization,
  counts, STEP, interference, invalid placement and penetration controls.
* `grid5.mjs tour`: Create all three designs, local project, hover and
  focus, invalid keyboard moves, remove, drag by the second cell, undo
  twice, keyboard rotation, duplication of a turned double, shared and
  single edits, variant, comparison, restart, fork, separate documents,
  copies of saved bins and plates, inactive synthetic STEP, narrow dark
  mode and downloads. Hold a real height preview through Undo and release
  it late. The active design and saved copy must match the final revision;
  neither export button may accept stale geometry.
  The existing `project-full` tests cover deferred IDB and generation,
  failure, abrupt termination and rescue. See [storage](storage.md).
* `grid5.mjs sample`: import the portable four-document project as a
  separate local copy, place a divided bin, open its source and the plate,
  enter invalid values in each Schemaform and check that backups retain
  the last accepted values. Correct both inputs, switch back and restart.
  The layout must retain its own original plate and copied bin parameters.
  The CLI extracts each of the four documents and compares to loose JSON.
* `verify5.py` uses OCP on actual ZIP members from separate native and
  worker executions. It transfers all roots, checks millimetres, topology,
  solid count, world bounds and positive-volume intersection, shoots rays
  through trimmed faces, and classifies material on either side. Independent
  drawing gauges use full widths, arcs and through-sections. The independent
  reader and production kernel both use Open Cascade. This checks separate
  constructions and serialized output and carries a shared-kernel risk.
* Mesh checks follow `verify1.py`: directed edges, vertex links, connectivity,
  orientation, nonzero triangles, volume within 0.2% of STEP, STL records,
  strict lib3mf and ZIP/XML transforms, GLB corner positions and normals
  for all four part files as well as the world assembly.
  The turned 2×1 case exchanges world axes while preserving the original
  bed orientation. The divided part has four sampled voids and continuous
  crossed walls to z=18. Selected browser 3MF matches the bundle. A synthetic
  private marker must survive backup and be absent in every active ZIP member.
* `summary5.py` rechecks [sanitized observations](evidence/) and calculates
  median and nearest-rank p95. It cannot regenerate CAD or catch a visual
  regression. Use the actual browser and reader stages for that.

## Compatibility results

The frozen pre-edit CLI matched all six historical discovery records
after filtering additive fields, plus each schema, default, preset and
description. Rack materialization was equal. `m5-compat` compared 18
non-trashed document extractions across four actual synthetic M4.5
backups (`portable`, `mixed`, `pair`, `reimported`) and confirmed that
the old CLI rejects the new model IDs. The independent reimport
[fork and coupon report](evidence/project/geometry.json) was identical
before and after. The M4 reader also passed rack field, fit, swap,
coupon, fork, 32-occurrence control and coupon privacy checks.

`just legacy-release` completed in a disposable tracked archive, including
the route and prefix checks, synthetic preview suite, native and worker
geometry, reference exclusions and browser compatibility. The archive had
no private STL fixtures, so the existing script omitted the private unit
tests and picking example. `SLICER_INFO_ONLY=1` skipped toolpaths.

One shared-cache build returned an old Studio with array-index comparison
despite current Rust tests. The browser comparison assertion caught it.
Another overlapping build lost a dependency during rustdoc. Rebuild the
affected targets if reusing archives; keep separate output paths and
avoid sharing writable caches across concurrent builds. Use a fresh
profile and keep the baseline binaries immutable.

## Which build passed which checks

* The baseline CLI and both sides of the browser pair were frozen before
  implementation. `project-full` used the distinct `2da8921` control.
  The M4 smoke, `project-full` and isolated legacy runs covered the first
  implementation. The full M5 replay used the ordered-comparison build.
* After the multi-cell drag and inspector changes, the disposable
  [third-family run](evidence/grid-third.json) reused the native compiler
  cache serially and compiled the container worker in its own directory.
  The normal rebuild restored all nine public catalog entries and excluded
  Test stand. The Studio and worker fingerprints are in
  [payload.json](evidence/payload.json).
* The final `m5-check` ran all current CLI, reader, [tour](evidence/grid-tour.json),
  [sample](evidence/grid-sample.json) and storage checks. `project-browser`
  and `m5-compat` passed again. Both independent geometry reports matched
  the preceding run. `m5-rollback` and `m5-cross` passed on the rebuilt
  pair. Firefox under Xvfb logged DRI3 and debug renderer warnings and an
  internal URL-classifier message. Its storage and editing assertions
  passed. The browser checks have different coverage: Chromium checks
  manufacturing downloads, Firefox and WebKit check project editing,
  saves and recovery.
* The full command gained the separate sample and bridge checks after the
  timed run. In the first replay the allocator script reused the tour's
  `backup.json` path after verification. A separate `soak-backup.json`
  now keeps the synthetic sentinel backup available for reader replays.
  No baseline or application project was overwritten.
* Final `m5-native`: 29 headless and 46 kernel-enabled tests passed.
  The M4 smoke replay again passed native/worker parity, prototype
  checks and slicer import. `just summary project-summary m5-summary`
  passed with [all three grid runs](measurements.md#final-grid).
