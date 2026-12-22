# Replaying Prepare

Use the [developer shell](../../README.md#local-quickstart) and
[M4 geometry reader environment](../m4/testing.md). `CHROME` is a
Chromium binary; `PYTHON` must run OCP and the lib3mf 2.5.0 binding.
Use Python 3.13 with assertions enabled and PrusaSlicer 2.9.7 on PATH.
The only slicer model operation is `--info` in a temporary data
directory. Do not slice, connect a printer or load private designs.
Use the existing pinned OCCT archives and SDK through `verified.sh` and
`worker.sh`. Browser runs use loopback and disposable persistent
profiles. Do not commit entire results trees.

```sh
export ENGINE=podman CHROME="$(command -v chromium)"
export OCCT_CACHE="$PWD/target/occt-cache" SLICER_INFO_ONLY=1
mkdir -p out
just summary project-summary m5-summary m55-summary
npm ci
just project-native m5-native m55-native
just m55-packing
just project-build
just m55-check
just m5-check project-browser
RESULTS=out/prepare-handoff just m55-fixtures
```

`m55-summary` checks [recorded evidence](measurements.md) offline. The
read-only [projects workflow](../../.github/workflows/projects.yaml)
uses `just` for the native, WASM packing and offline checks. The browser, container
and geometry reader campaigns remain local. `m55-check` builds `cad`
and runs `m55-browser` against matching `dist/studio` and `dist/cad`.
`m55-fixtures` uses that native executable and writes the private files
listed in [the demo](demo.md). Specify a new empty `RESULTS` for each
workflow or allow the script to choose one. Verify the generated
`SHA256SUMS` inside the handoff directory. Retain the three tracked
projects, scripts and hashes as the portable reproduction path.

## Optional real slicer integration

The [desktop checks](3mf-compatibility.md#desktop-results) are local and
opt-in. On x86-64 NixOS with graphics enabled and unprivileged user
namespaces, use the separate [shell](../../scripts/slicers55/shell.nix).
It takes GTK, WebKit, Mesa, Xvfb, xdotool, ImageMagick, Bubblewrap and
Python from the host Nix environment. The AppImages are pinned separately
by URL and SHA-256 in [run.py](../../scripts/slicers55/run.py).

```sh
# From the project shell with the reader set up, if the handoff is missing:
just m5-cli
RESULTS=out/prepare-handoff just m55-fixtures

# From the repository root, enter the optional shell:
nix-shell scripts/slicers55/shell.nix
export HANDOFF="$PWD/out/prepare-handoff"
just m55-slicers-fetch
RESULTS=out/slicer-run just m55-slicers
python3 scripts/slicers55/check.py out/slicer-run
```

`fetch` downloads only the two official Ubuntu 24.04 x86-64 releases
into `SLICER_CACHE` (default `out/slicers`); it also works offline with
both files cached. The test rechecks both hashes. Provide a **nonexistent**
`RESULTS` path. `HANDOFF` defaults to `out/m55/private`. Only the seven
individual 3MF inputs matching the recorded SHA-256s are accepted. Set
`SLICER_TMP` to a directory with room for an expanded AppImage and
disposable presets, about 1 GiB. Both it and the cache need executable
mounts. No system installation, account, network plugin or printer.

The runner extracts each verified AppImage, then invokes its bundled
binary directly inside `bwrap --unshare-all` with a dedicated writable
directory, cleared environment, read-only runtime and no host home.
Each GUI uses a fresh 1600 × 1000, 96 dpi Xvfb display without a window
manager. The seeded English profile selects the bundled BBL A1, 0.4 mm
nozzle, 0.20 mm Standard and PLA Basic. The separate CLI test uses
`--arrange 0 --orient 0 --info --export-3mf output.3mf input.3mf`
with default CLI settings. It does not exercise the A1 preset.

Run the entry point via `just`; `desktop.py` is an internal Xvfb
driver. It uses window titles and fixed coordinates. Font, GTK,
display or version changes can require recalibration. Inspect
`gui/failure.png` and `gui/app.log` on timeout. A dialog that blocks
the route fails the check. The suite never authorizes repair, upload,
slicing or printing. Keep the results directory local: Save Project As
creates vendor projects with settings, including built-in machine
templates and source filenames. Never substitute them for the original
geometry-only files. The checker rejects G-code file members.

Two local runs (`out/slicers/suite1` and `out/slicers/nix1`) produced
identical JSON reports. The latter used the optional shell with
Nixpkgs `26.11pre1125864.2786a2a72088` and Python 3.13.18. Other
distributions are untested. `just m55-summary` includes the archived
route checks and negative controls for changed position, reversed
winding, vertex loss and sliced content. It requires Python 3.12+
and runs without desktop packages.

## Full replay and rollback

Before switching from M5, freeze the **pair** `dist/studio` and
`dist/cad` built from `17e7bd66f55105991e8f1e7f56cce6f70081dee4`
with `npm ci` and `just project-build`. Copy the matching CLI from
`just m5-cli`. If recreating from a tracked archive, use a separate
compiler target and run archive builds serially. Avoid writing over any
previous release fixture, `dist` or profile used for comparison.

```sh
export M5_DIST=/absolute/path/to/frozen-m5
just m55-full
```

This runs project and generator tests, lint and release builds, packing
replay, `sh scripts/check55.sh full`, M5 smoke and project smoke. The full
checker requires the frozen pair, measures payload, runs the CLI/browser
and independent readers, regenerates the handoff, times native phases and
browser actions, builds a separate allocator version and runs the soak.
For a prepared distribution use the checker directly. Individual stages:

```sh
RESULTS=out/prepare-timing just m55-bench
sh scripts/profile35.sh out/prepare-profile dist
PROFILE_DIST=out/prepare-profile RESULTS=out/prepare-memory just m55-soak
scripts/verified.sh cargo run --locked --release -p generators --features kernel --example prepare55
python3 scripts/payload55.py "$M5_DIST" dist
```

With `M5_DIST`, the tour opens the stored v2 project through the frozen
browser at the same origin. It checks refusal and the entire unchanged
IDB project row, then restarts the new browser and compares all poses.
Without that variable the optional old-reader step is skipped. The
frozen `cad project validate examples/prepare-a1.cadproject.json --json`
should return nonzero at `/documents/0/plan`. Never use a real user's
origin for rollback tests. No automatic downgrade.

For the ordinary export regression run each CLI with
`generate examples/gridfinity-layout.json --format 3mf,stl,zip --out DIR`
in different fresh directories. The two native `assembly.3mf` files
both hashed to `3f723394c39a41317ae881c7150eeffb23cb2269deb71f29ca216dc756c9b64b`.
Assembly STL, all four individual STL/3MF pairs, BOM and configuration
also matched byte for byte. The ZIP entry lists matched in order and
only `manifest.json` differed; the only changed field was `timings_ms`.

Run `just configurator` for the extended rack and M3.5 exercises. Run
`just legacy-release` **only inside a fresh tracked archive** as in
[M4 testing](../m4/testing.md), with `SLICER_INFO_ONLY=1`, no hardware
Vulkan driver overrides, fresh local output paths, and the M3 browser,
Xvfb and independent reader prerequisites. Archive scripts have fixed
output paths. The old strict-CSP and injected failure controls intentionally
report failures to test recovery.

## What the checks prove

* [Rust](../../crates/generators/src/prepare/tests.rs): 176.5 × 130.5 mm
  placement witness independent of the solver, reversed order, conservation,
  exact gap versus a 1 µm shortfall, pin, exclusion, partial plate,
  rotation-only fit, asymmetric negative-origin pose, height, bounds,
  source review and invalid numeric controls. Project tests cover v1/v2,
  document isolation, revision rollback, variants, trash and restoration.
  Runtime tests inject late A → B → A replies for all three new requests
  and exercise both real threaded prepared downloads.
* [Packing](../../scripts/packing55/src/lib.rs): isolated native release
  50 runs per case and four stripped WASM builds. Node asserts 34, 51,
  51 and 68 replayed case/method pairs. [Policy and limitations](packing-research.md).
* [CLI](../../scripts/native55.py): arrange, inspect, validate and export,
  edited and two-plate projects, added quantity, selected partial,
  wrong document, revision, duplicate/deleted roots, tampered geometry,
  overlap, reordering, recipe replacement, overflow and future version.
  Negative controls must fail without creating the requested export.
  Check assembly references, restricted field/fork, four-only coupon,
  prohibited split and duplicate, and synthetic privacy markers in
  the report and decompressed nested ZIP including a STEP header,
  definition, occurrence label, inactive document and project identity.
* [Studio](../../scripts/prepare55.mjs): import, arrange, drag/cancel,
  collision/undo, independent copies, invalid draft cancellation, custom
  bounds, angle restriction, lock, current plate, redo, numeric edit and
  rotation. Check worker request count, geometry uploads and capacity
  during moves. Restart a persistent profile, compare source design and
  revision, replay browser backup through native export. Change c's height,
  [review stale source](evidence/browser/review.png), require exactly
  four retained IDs and one new root. Import the native two-plate project,
  switch, move and undo. Check [390 px](evidence/browser/narrow.png)
  and [restricted rail](evidence/browser/oversize.png). Download the
  coupon, then open the synthetic marked project and hide a spacer.
  Expect all three print occurrences, no STEP, and no private markers
  in the decompressed plate. No human usability,
  touch or assistive technology qualification.
* [Files](../../scripts/verify55.py): strict lib3mf and separate ZIP/XML
  traversal, positive manifold volume, connected vertex links, exact
  resource/item counts and sequential safe names. Compare all local PS1
  vertices rounded to 1e-6 mm against ordinary 354 mm row output. Check
  transformed bounds and matrix within 1e-6, proper quarter turns,
  Z seating, 5 mm margin/gaps and centered A1 group. Compare volumes
  against solid controls within 0.2%, native/browser within 0.001 mm³.
  Verify both ZIP members individually, compare native and browser
  selected plate 2 with the second ZIP member, and check the one-object
  partial export on a 10 mm high bed. Check the edited save versus CLI
  replay, additional independent copies, mount and coupon. Check manifold and
  facet count with PrusaSlicer `--info`. Use [original keyed controls](../../scripts/fixtures55.py)
  for shared, distinct and baked encodings and [manual GUI checks](3mf-compatibility.md).
