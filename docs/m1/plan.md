# M1 plan · parametric CAD applications

Baseline `0091218`. Work locally, keep the original evidence and supplied
designs unchanged, and do not start M2. Record failures separately from
untested and blocked checks. Checkmarks indicate executed work.

## Assessment and direction

M0.5 has a reusable indexed wgpu pipeline, kernel-free preview packets,
translated instances with two-level BVHs, a mounted Dioxus viewport and
a one-flight Rust scheduler. The scheduler, job, worker and CLI still know
gauge fields and formats. Native custom paint and the old browser hosts
are experiments. Keep them as regression targets. Avoid shipping their
debug UI as the generator UI.

The new v3.4 ZIP (SHA-256 `28ec4724c65b35ed5650e3ffd57a0f583208c343ada9751763819352e9168a0d`)
is authoritative for rack dimensions. Inspect its source, STEP, STL,
project and audits. Retain the v2 calibration gauge only as a distinct
model. Document departures from v3.4, unavailable blank/fixture use, and
fit, load, cooling and manufacturing uncertainties. No private inputs in Git.

```text
typed parameter recipes -> schema + validation + configuration -> forms
        |                                                    -> web app
        v                                                        |
typed builders -> parts + occurrences -> retained job <- runtime + worker
                       |                     |          <- CLI
                       v                     v
                 preview Scene          manufacturing + manifest + bundle
                       |
                  wgpu -> viewport -> web app
```

## Sequence, dependencies and acceptance

- [x] Read the two milestones, environment, sources, tests, scripts and
  samples. Repeat native baseline and browser checks before replacing APIs.
- [x] 01: timebox upstream review of typed parameters, schema and form
  libraries, registry, CAD authoring, configuration, 3MF and licensing.
  Record alternatives, version evidence and choices before implementation.
- [x] 02/03/11: kernel-free typed parameters with derived schemas, structured
  errors, semantic limits, warnings, versioned JSON, presets and explicit
  registration. Test defaults, missing fields, unknown versions and conflicts.
- [x] 04: reusable Dioxus form and standalone example with partial edits,
  enums, lists, conditionals, optional groups and reset. No CAD dependency.
- [x] 06/07: shared part definitions, stable IDs, transformed occurrences,
  print poses, bounds and helpers. Confirm transform consistency across pick,
  draw, serialization and export. Keep the kernel directly accessible.
- [x] 08/09: model the gauge, v3.4-based tray and split rack, and independent
  enclosure base and lid. Verify dimensions, topology, placement, clearances,
  invalid combinations, assemblies and browser/native parity.
- [x] 05/12: generic jobs and worker protocol, revision/epoch-safe exports,
  quality policy and phase clocks. Cover stale errors, restart, timeout,
  disabled export on invalid input, exact STEP, fine meshes, GLB, bundle,
  config/manifest and standards-based 3MF. Check with independent readers.
- [x] 10/13: web studio and CLI on the same catalog. Exercise editing, import,
  exports, selection, visibility, live synchronized views, error recovery,
  size changes, keyboard controls and noninteractive CLI workflows.
- [x] Developer exercise after both applications: add a minimal model through
  documented registration only. Count changes and test discovery and artifacts.
- [x] 14: record raw cold/warm, edits, worker phases, quality, transfer,
  upload, interaction, exports, memory, switching, multiple views and recovery.
  Investigate prior phase anomalies. Label adapters and compare against 3 s
  startup, 500 ms common edits, 1 s complex previews and 33 ms orbit p95.
- [x] 15: verify pinned archive workflow, investigate correspondence, relinking,
  third-party notices and derivative design restrictions independently.
- [x] Integrate, fmt, lint, test, build release per target, check browsers and
  screenshots, reproduce from isolated source, document commands, evidence
  and twenty decision answers. No remote pushes or distribution.

## Risks

Schema generation cannot replace semantic validation. Boolean kernels can
fail or stall; preserve last good previews and gate artifacts by ticket.
OCCT may cache coarse tessellation; verify fine exports independently.
Legacy payload and frame timing comparisons need identical boundaries.
Xvfb and physical displays differ. Repeated parts should share geometry.
Private v3.4 dependency and OCCT release clearance must not leak into
independently usable forms or rendering libraries.

## Integration log

- Baseline: verified release tests (`preview`, `model`, `cad-cli`,
  `cad-runtime/native`) passed, 33 tests. Chromium SwiftShader 12/12.
- [Research](research.md) and [shared signatures](model-api.md) informed
  parallel work. Chose separate typed recipes and optional kernel builds.
  Keep the old v2 gauge at its original 1,744 triangles for comparisons.
- The first integrated native run exposed `/extra/extra` on an unknown
  field. Serde already reports the offending key; only missing-field errors
  need it appended. Fixed the diagnostic path. Both main models generated
  native STEP assemblies through the common CLI.
- Added the flat washer via two files. No protocol or UI changes were needed.
  The first Studio build exposed the workspace default-member restriction;
  `ui.sh` now selects the owning package explicitly. The legacy gauge now
  has a nonnegative print origin like the other models. `verify.py --packed`
  checks the new STL placement separately from unchanged reference origins.
- Passed real worker generation, exports, partial edits, obsolete export
  suppression, selection across three views and GPU-independent restart.
  [Five native/browser pairs](verification.md) and 28 3MF packages passed.
  No slicing or physical testing. [Relinking](distribution.md) succeeded
  for the baseline binaries; distribution remains on hold.
- [Measured](benchmarks.md) four cold/warm pairs on each NVIDIA path.
  The repeated rack exceeded one second; headed WebGPU under Xvfb exceeded
  33 ms orbit p95. No idle frames or selection uploads in the measured
  checks. The old timing inconsistency was caused by independent medians.
- Disabled irrelevant coupon fields through generic metadata. Rechecked
  geometry, browsers and the [isolated release workflow](testing.md).
  Chromium and Firefox passed; WPE's stale selection screenshot reproduced
  twice. GTK was unavailable. The 54-test local and 39-test source-only
  selections passed. The private archive and all v2 fixture hashes match.
- [Decision and acceptance matrix](decision.md): private M2 planning is
  reasonable after review. Keep distribution and physical use on hold.
  No M2, publication, deployment or remote push performed.
