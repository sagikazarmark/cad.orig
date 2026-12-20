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
- [ ] 01: timebox upstream review of typed parameters, schema and form
  libraries, registry, CAD authoring, configuration, 3MF and licensing.
  Record alternatives, version evidence and choices before implementation.
- [ ] 02/03/11: kernel-free typed parameters with derived schemas, structured
  errors, semantic limits, warnings, versioned JSON, presets and explicit
  registration. Test defaults, missing fields, unknown versions and conflicts.
- [ ] 04: reusable Dioxus form and standalone example with partial edits,
  enums, lists, conditionals, optional groups and reset. No CAD dependency.
- [ ] 06/07: shared part definitions, stable IDs, transformed occurrences,
  print poses, bounds and helpers. Confirm transform consistency across pick,
  draw, serialization and export. Keep the kernel directly accessible.
- [ ] 08/09: model the gauge, v3.4-based tray and split rack, and independent
  enclosure base and lid. Verify dimensions, topology, placement, clearances,
  invalid combinations, assemblies and browser/native parity.
- [ ] 05/12: generic jobs and worker protocol, revision/epoch-safe exports,
  quality policy and phase clocks. Cover stale errors, restart, timeout,
  disabled export on invalid input, exact STEP, fine meshes, GLB, bundle,
  config/manifest and standards-based 3MF. Check with independent readers.
- [ ] 10/13: web studio and CLI on the same catalog. Exercise editing, import,
  exports, selection, visibility, live synchronized views, error recovery,
  size changes, keyboard controls and noninteractive CLI workflows.
- [ ] Developer exercise after both applications: add a minimal model through
  documented registration only. Count changes and test discovery and artifacts.
- [ ] 14: record raw cold/warm, edits, worker phases, quality, transfer,
  upload, interaction, exports, memory, switching, multiple views and recovery.
  Investigate prior phase anomalies. Label adapters and compare against 3 s
  startup, 500 ms common edits, 1 s complex previews and 33 ms orbit p95.
- [ ] 15: verify pinned archive workflow, investigate correspondence, relinking,
  third-party notices and derivative design restrictions independently.
- [ ] Integrate, fmt, lint, test, build release per target, check browsers and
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
