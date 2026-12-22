# Verification · 22 December 2026

Start `7ea278f130c9d652f1c594d154eff01cc5bbdb5c`, clean main. No
AGENTS.md. Reviewed README, workspace and member manifests, justfile,
M6 handoff, research, interaction and experiment sources, M3 geometry,
transforms and anchors, M4.5 projects and recovery, M5 registry, Prepare,
follow-ups and M1 distribution. Preserved historical evidence, staged
viewport and existing inputs. Initial geometry run `68669e5` with corpus
`e964082`; `148375b` eliminated the volume query on unchanged synchronous
session hits. Final engine `7cea9aa2c38da8719d0ea8a439ca573286a474d2`
enforces the emitted JSON structure. Final corpus and readers `310f2be`;
evidence `66a768a`. Later commits document and package the results.
The [decision](decision.md) distinguishes bounded acceptance from open gates.

## Replay

Linux x86-64, repository `devenv shell`, Rust/Cargo 1.100.1, just 1.59.0,
Node 24.22.3, Python 3.13.18, rootless Podman 6.1.4, pinned Cadrum 0.9.3
and verified OCCT 8.0.2 rev0 on both targets, wasm-bindgen 0.2.130.
Use the [root quickstart](../../README.md) with locked npm dependencies,
Chromium (tested 157.0.8103.78), `prusa-slicer` 2.9.7 on PATH for **info
only** in the Prepare parent gate. Use the existing [M2 reader environment](../m2/geometry.md),
OCP 8.0.1.1 (`cadquery-ocp-novtk==8.0.1.1.0`) and lib3mf 2.5.0 with
assertions enabled. Expose libstdc++, expat, X11, libGL and zlib on NixOS.
Allow several GiB scratch and network access for uncached toolchains and
the container's ephemeral Clippy installation. Run one build per target.

```sh
export ENGINE=podman CHROME="$(command -v chromium)" SOFTWARE=1
export PYTHON="$PWD/out/check2/bin/python"    # or existing reader interpreter
mkdir -p out
dir=$(mktemp -d "$PWD/out/solid.XXXXXXXX")
# Optional old-reader gates: set PRE_CAD and PRE_DIST to matching preserved
# 7ea278f binary and static distribution outside the rebuild destinations.
just solid-contract project-lint
just solid-replay "$dir"
just solid-native "$dir"
just solid-worker "$dir"
just solid-readers "$dir"
just solid-summary
just solid-bundle "$dir" "$dir/private.zip"
just solid-artifact "$dir/private.zip"
```

`just solid-full NEW_DIRECTORY` runs these live gates plus parent native,
packing, Chromium and offline checks. The workflow runs the headless,
native and offline subset. No remote CI run was requested. `solid-replay`
builds the verified CLI; use its fresh output for `solid-native`, then the
generated plan for `solid-worker`. `PRE_CAD` and `PRE_DIST` were supplied
locally. All browser tests here use disposable profiles. Do not point them
at a user database. The old distribution is absent from the data ZIP.
`just solid-artifact` defaults to the local repository ZIP. It checks
reader sources against this checkout, validates the extracted manifest
and reruns the offline and independent readers. Only use trusted local
archives. The bundle script selects the synthetic filenames explicitly;
never supply a project directory or private data.

## Results and limitations

* **Baseline:** the bare shell lacked the developer tools. With the
  developer profile, `just -f experiments/m6/justfile summary` and
  `just project-summary m5-summary m55-summary follow-summary` passed
  against the archives. Separately, live `just project-native` passed
  (15 runtime, 36 generator, 4 parameters and 4 cad binary tests plus
  project exchange). No baseline code failure found.
* **Contract:** `just solid-contract project-lint` passed, including
  formatting, no-kernel native and wasm32 checks, locked tests and
  target Clippy. The final split runs included 44 headless generator,
  15 scheduler, 10 Dioxus parameter and 63 kernel-enabled generator tests.
  `scripts/verified.sh cargo test --locked --release -p generators -p
  cad-kit -p cad-cli --features generators/kernel` also passed. Checked
  the projects workflow with actionlint 1.7.12. Python jsonschema 4.25.1
  Draft202012Validator checked
  the generated schema, all 24 payloads and negative representation
  controls independently. A later check showed that Serde accepted
  positional arrays for the Design and nested links, and tagged nulls
  for enum strings. The raw scanner and model-specific source check
  now reject those representations. `Command::parse` enforces the same
  encoding rule for commands. Schemaform
  initially rejected the recursive `oneOf`; the auto-form test now
  targets the models using that adapter. The live read-only route,
  catalog defaults and project import were tested separately.
* **Execution:** the public command paths rebuilt six sources and
  replayed increasing transcript prefixes in fresh processes. Checked
  revision rejection, undo branch, dangling deletion, symbols, signature,
  inactive validation, checked nested counts and inclusive boundaries.
  CLI and actual worker emitted 24 sets each, plus one prepared file
  per target. Includes x/y/z rotations, 2×1 and nested patterns, shared
  cutters, unchanged common and a 32-feature active history. The 26
  [controls](evidence/errors.json) and [native diagnostics](evidence/diagnostics.json)
  include bad dimensions, huge and
  fractional counts, collapsed cavity, excessive transforms, disjoint,
  tangent, split, vanished and ineffective results, alternate JSON
  encodings, wrong roles, wrong units, an unsupported bypass, a missing
  root and an inactive cycle. Real failing Booleans
  leave the source repairable and the worker without an exportable job.
  Additional [native boundary sweeps](evidence/limits.json) cover adjacent
  f64 values and byte, array, nesting and duplicate-member rejection.
* **Readers:** `scripts/verify61.py` uses M1 OCP optimal bounds, mm unit,
  BRepCheck and mass/analytic surface readers, shell count and solid
  classifier probes. It checks full axial spans and material at multiple
  section levels around floor and wall transitions. Core XML and strict
  lib3mf check names, object count, placement and manifold orientation.
  Checked mesh connectivity, closed vertex links, signed volume, rims,
  enclosure floor, four XY sections through the side walls and
  STL triangles in print pose. Checked geometry-only membership and
  metadata. Worst relative mesh volume error about 0.060%. Six wrong
  comparisons rejected per target: mirrored and shifted key, stale
  diameter, each against STEP and mesh. OCP is separately distributed
  but shares OCCT ancestry. See [measurements](measurements.md).
* **Storage and recovery:** v1 and v2 backup, import and close/reopen,
  independent variant, invalid inactive/trash, failed-intent extraction,
  real empty result, injected worker trap notification, explicit restart
  and pre-feature refusal preserving the entire indexed project record.
  The scheduler tests simulate late delivery, invalid edits, A→B→A
  artifacts, timeout and worker replacement. The injected notification
  simulates a trap; no deliberately crashing native call. Recenter
  acceptance is transient in the existing Prepare editor. Source edits
  and undo block stale plan files even with `--accept-recentering`.
  Reconciliation leaves changed geometry unplaced.
* **Parent regression:** ran `just project-native m5-native m55-native
  follow-packing`, `just m5-examples`, `just project-browser`,
  `just m5-browser m5-storage`, `just m55-browser` and `just follow-risk`.
  Includes 15 strict storage transactions and seven CAS conflicts. The
  Prepare browser tour ran; its external checker initially lacked
  `prusa-slicer`. Reran `scripts/verify55.py` on those native and browser
  outputs with 2.9.7 on PATH successfully. A fresh full `m55-browser`
  also passed with its output directed to scratch. Worker Clippy failed offline
  on the missing SDK component and passed with network enabled. The
  first local test harness read rejection JSON from stdout instead of
  stderr, missed project consent and checked the old launcher too early;
  corrected and replayed. Arc checks restrict a corner to its outer
  quadrant to avoid adjacent drill vertices on the extended circle.
* The combined `solid-full` retries hit ENOSPC during native Clippy,
  first in rustc and then clang. A temporary-directory override alone
  left Cargo's build outputs on the full volume. Use a disposable executable
  scratch volume for the workspace and Cargo target together. An in-place
  CLI rebuild and local Prepare output also exhausted the disk. Installed
  the verified release CLI built from the identical scratch sources.
  Another run lacked lib3mf inside the shell; forward the reader environment
  after entering `devenv shell`. Copying files with preserved modification
  times over an earlier scratch build left a stale wasm32 trait artifact;
  refreshing the modified sources fixed the build inputs.
  Podman also exhausted disk during a Clippy install. Removed that
  run's stopped container and reran the verified worker and its lint.
* [Selected log lines](evidence/gates.txt) cover the strict engine,
  verified archives and parent regressions. The initial strict run had
  23 states. Added the Ø24 ring edit and reran both geometry producers,
  Chromium timings and independent readers on 24 states. Kept the same
  native 40-cycle measurement: the 12 timed inputs were byte-identical.
  Replayed the tutorial including its intentional failure. Separately
  verified that `--evaluate` saved failed intent, Undo restored the source,
  and stale, dangling and positional commands wrote no files.
* **Combined run:** the final 24-state `just solid-full` passed through
  `project-browser` on a disposable copy with identical Rust sources.
  Playback stopped when Playwright reported `download.saveAs: canceled`
  on the parent Gridfinity tour's post-fork backup. Restarted at the
  failed recipe with the same build and fresh outputs: `just m5-browser
  m5-storage m55-browser`, `RESULTS=… just follow-risk`, then `just
  project-summary m5-summary m55-summary follow-summary solid-summary`
  all passed. All constituent gates passed; the uninterrupted invocation
  remains unconfirmed. The independent geometry report, replay traces,
  failure codes, diagnostics, limits and plan agreed with the evidence.
  A one-byte change to an extracted STEP failed the checksum control.
* Skipped historical frozen-distribution performance comparisons, desktop slicer
  trials, physical tests, Firefox/WebKit, long allocator-instrumented
  endurance and cross-platform qualification. No guarantee for arbitrary
  Boolean near-coincidence, native exception containment or self-intersecting
  results. No general validity API on this pin.
