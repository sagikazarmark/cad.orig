# Part Studio · Rust parametric CAD

**[Local quickstart](#local-quickstart)** · Configure a design in **Customizer**
or author a solid in **CAD Studio** with `?parts`. Both apps support assembly
editing, inspection, Prepare, export and private project backups. The apps
run independently. Private evaluation only; the release hold remains in place.

**M7–M10 roadmap** · [Start here](docs/roadmap/README.md)
· [Accepted decisions](docs/roadmap/decisions.md)
· [Coding agent runbook](docs/roadmap/execution.md)
· [Progress](docs/roadmap/status.md)
· [Application boundaries, routes and rollback](docs/roadmap/separation.md)

**Viewport integration** · [Dioxus Viewport 0.1.0](https://github.com/sagikazarmark/dioxus-viewport/releases/tag/v0.1.0)
· [CAD checks and rollback](docs/viewport.md) · [Archived extraction work](docs/viewport.md#historical-checkouts)

**M6.45 · private evaluation, release held** · [Build and inspect a plate](docs/m6.45/guide.md)
· [Gate](docs/m6.45/plan.md) · [Decision and commands](docs/m6.45/decision.md)
· [Rack studies](docs/m6.45/laboratory.md) · [Study card](docs/m6.45/study.md)
· [Upstream](docs/m6.45/upstream/issues.md) · [Local evidence ZIP](Part-Studio-M6.45.zip)
· [Extraction and hashes](docs/m6.45/archive.md)

Use an empty profile. Keep backups before opting into a
[surface cutter](docs/m6.45/holes.md): previous readers reject its variant.

**M6.4 · private analytic tools** · [Walkthrough](docs/m6.4/guide.md)
· [Gate](docs/m6.4/plan.md) · [Decision](docs/m6.4/decision.md)
· [Local evidence ZIP](Part-Studio-M6.4.zip) · [Checks](docs/m6.4/archive.md)

**M6.3 · private assembly snapshots** · [Walkthrough](docs/m6.3/guide.md)
· [Gate](docs/m6.3/plan.md) · [Decision](docs/m6.3/decision.md)

**M6.25 · private editor and viewport** · [Walkthrough](docs/m6.25/guide.md)
· [Gate](docs/m6.25/plan.md) · [Decision](docs/m6.25/decision.md)
· [Study card](docs/m6.25/card.md) · [Upstream](docs/m6.25/upstream/issues.md)

**M6.2 · private opt-in editor** · [Build a plate from blank](docs/m6.2/tutorial.md)
· [Editor](docs/m6.2/editor.md) · [Verification](docs/m6.2/testing.md)
· [Decision](docs/m6.2/decision.md) · [Local evidence ZIP](Part-Studio-M6.2.zip)
· [Checksum and extraction results](docs/m6.2/archive.md)

After the local build below open [New Part](http://127.0.0.1:8785/cad-studio/?parts&new)
or [return to your projects](http://127.0.0.1:8785/cad-studio/?parts).
Use `?parts` to enable editing [solid-part v2](docs/roadmap/solid-v2.md).
Omit it for read-only access. The current reader rejects v1 solids, including
those inside assemblies and projects. Keep originals and use a separate
profile with the complete M8.3 build to open old copies.
Work stays in the tab until you create a local project or download a copy.

Try the [dimensioned plate](examples/sketch/mount.json) in CAD Studio.
Change `width` to `100mm` and check that the bore stays 12 mm from the
right edge. The [profile guide](docs/roadmap/solid-v2.md#use-a-named-profile)
also covers creating the stock, a blind pocket and a boss. These operations
require an M9.4 or later reader. See the [local Cadrum binding](vendor/cadrum/LOCAL.md)
for the geometry checks used before accepting a profile edit.

On the same plate, choose **Select edge**, **Back right · c**, then
**Apply**. Change `width` and reopen the saved selection in History.
The [selection guide](docs/roadmap/solid-v2.md#save-an-edge-or-side-face)
explains how to replace a reference and recover from a blocked edit.
Keep an original copy: saved selections require an M9.6 reader or later.

Open the [stepped bushing](examples/sketch/bushing.json) to try
[Revolve](docs/roadmap/solid-v2.md#revolve-a-stepped-bushing) with an
M9.5 reader or later. Set `sweep` to `90deg` to expose the section,
then change `radius` to `8mm`. The bore stays at Ø8 mm.

Historical M6.1: [Solid part · five-minute CLI tutorial](docs/m6.1/tutorial.md) ·
[Modeling contract](docs/m6.1/document.md) · [Commands](docs/m6.1/commands.md) ·
[Verification](docs/m6.1/testing.md) · [M6.1 decision](docs/m6.1/decision.md) ·
[Local synthetic examples and geometry (ZIP)](Part-Studio-M6.1.zip)

Author a plate, open case, bracket or another single solid with the same
linked operations. Both apps can preview and export these designs. Use
`cad solid` for command-line editing.

Compose a [mounting plate and spacers](docs/m3/relationships.md), configure
a [split NUC rack](docs/m1/generators/nuc-rackmount.md) or an
[electronics enclosure](docs/m1/generators/enclosure.md) in a browser or
from the command line. Models run locally. **Private development only**:
review [design attribution and redistribution blockers](docs/m1/distribution.md)
before sharing. These are unqualified mechanical designs. Check the fit tray,
clearance coupon and fasteners before committing to a full print.

[Prepare plates and export 3MF](docs/m5-followups/testing.md#five-minute-replay) ·
[Import risk](docs/m5-followups/compatibility.md) ·
[Stabilization decision](docs/m5-followups/decision.md) ·
[Original M5.5 demo](docs/m5.5/demo.md) ·
[M5.5 decisions](docs/m5.5/decision.md) · [Verification](docs/m5.5/testing.md) ·
[Gridfinity bin, baseplate and layout](docs/m5/demo.md) ·
[M5 decision](docs/m5/decision.md) · [PS1 dimensions](docs/m5/profile.md) ·
[Compiled generators](docs/m5/architecture.md) · [Replay](docs/m5/testing.md) ·
[Local projects · five-minute demo](docs/m4.5/demo.md) ·
[Crash recovery](docs/m4.5/recovery.md) ·
[Project files and CLI](docs/m4.5/format.md) ·
[M4.5 decision](docs/m4.5/decision.md) ·
[Dioxus Viewport · archived M4.25 decision](docs/m4.25/decision.md) ·
[Modular subrack · private M4 study](docs/m4/demo.md) · [M4 decision](docs/m4/decision.md) ·
[M4 replay](docs/m4/testing.md) · [Fit test card](docs/m4/test-card.md) ·
[M3.5 decision](docs/m3.5/decision.md) · [Replay](docs/m3.5/testing.md) ·
[Memory](docs/m3.5/memory.md) · [Benchmarks](docs/m3.5/benchmarks.md) ·
[Upstream issues](docs/m3.5/upstream/issues.md) ·
[M3 decision](docs/m3/decision.md) · [UI upgrades](docs/m3/upgrades.md) ·
[Editor](docs/m3/editor.md) · [Measured performance](docs/m3/benchmarks.md) ·
[Verification](docs/m3/testing.md) · [Add a component](docs/m2/authoring.md) ·
[M1 architecture](docs/m1/architecture.md)

## Local quickstart

From the repository root, enter `devenv shell`. The pinned shell supplies
Rust 1.100.1, the WASM target, wasm-bindgen 0.2.130, Python and Node 24.
Install Docker or rootless Podman separately for the CAD worker. First
builds need network access and a C++ toolchain. Linux x86-64 is the tested
host. Neither app requires the private design ZIP or historical fixtures.

```sh
export ENGINE=podman             # omit for Docker
npm ci                           # locked Tailwind + daisyUI
sh scripts/ui.sh customizer cad-studio forms auto
sh scripts/worker.sh
python3 -m http.server 8785 --bind 127.0.0.1 --directory dist
```

For just one application, replace the two `sh` commands with `just customizer-build`
or `just cad-studio-build`. Serve `dist/customizer/` or `dist/cad-studio/`
alongside the matching `dist/cad/` worker. Start with a fresh output directory;
builds leave unrelated files in place. `just apps-build` builds both apps, the
worker and the CLI. The forms demo needs only `sh scripts/ui.sh forms`.
Set `WASM_NAMES=1` on a build command to keep debug names.
The current form adapters need JavaScript evaluation. Review the
[CSP test and deployment limits](docs/m2.5/testing.md#content-security-policy)
before hosting.

|Open on localhost|Try|
|---|---|
|[Component library](http://127.0.0.1:8785/customizer/)|Search for “case” or “spacer”, choose a preset and start a design. The last saved local project resumes automatically when available. Model links skip the library.|
|[New Part · opt-in](http://127.0.0.1:8785/cad-studio/?parts&new)|Choose **Box** and apply the dimensions. Open **Prepare → Arrange all** to inspect the plate.|
|[Prepare · experimental](http://127.0.0.1:8785/customizer/?model=gridfinity-layout)|**Prepare → Arrange all** puts the five PS1 objects on one nominal A1 bed. [Two-plate project](examples/prepare-small.cadproject.json). **Save plan** requires project v2 or newer. Back up v1 first. **Preview import** estimates [slicer recentering](docs/m5-followups/compatibility.md).|
|[Gridfinity layout · experimental](http://127.0.0.1:8785/customizer/?model=gridfinity-layout)|Remove c, move d left, undo twice. Try **Library** for a standalone bin or plate. [Example project](examples/gridfinity.cadproject.json) · [Quantities](examples/gridfinity-bom.json).|
|[Modular subrack · experimental](http://127.0.0.1:8785/customizer/?model=modular-subrack)|Move B by 5 mm, swap and repack, change the fit, then select **Fit coupon** for the short test plate. Full-width parts exceed A1.|
|[Assembly · experimental](http://127.0.0.1:8785/cad-studio/?model=assembly&multi)|Select the left spacer, change its thickness and watch both copies update. Choose **Make independent** to change one.|
|[Forms](http://127.0.0.1:8785/forms/)|Edit a nested practice plan without loading OCCT or the renderer.|
|[Washer and placement](http://127.0.0.1:8785/forms/?washer)|Compare a live Schemaform editor with the typed Dioform placement editor. [Migration](docs/m2/migration.md).|
|[Rack](http://127.0.0.1:8785/customizer/?model=nuc-rackmount)|Choose a fit tray, change the side clearance, then choose a pair.|
|[Enclosure](http://127.0.0.1:8785/customizer/?model=enclosure)|Check an 80 × 48 × 18 mm hardware envelope against the screw posts. Reduce the width to 60 mm and check again.|
|[Three live views](http://127.0.0.1:8785/customizer/?model=enclosure&multi)|Click a face, orbit just one camera, then change the width.|
|[Washer](http://127.0.0.1:8785/customizer/?model=washer)|Try a bore of 11 mm with the default 12 mm outside diameter, then correct it.|
|[Calibration gauge](http://127.0.0.1:8785/customizer/?model=nuc-gauge)|Compare NUC7 and NUC8 clearance. This is the v2 gauge.|
|[Customizer diagnostics](http://127.0.0.1:8785/customizer/?model=enclosure&debug) · [render lab](http://127.0.0.1:8785/auto/?bench)|Inspect worker phases and viewport behaviour separately.|

Use **Download design JSON** and **Open JSON** for the editable design.
From a read-only preview, **Open saved project** continues work on the
same local document in its editor. **Edit private document copy** starts
an independent session with just the active document, saved hardware,
printer and quantities. Arrange the copies again before printing.
The **geometry only** option leaves hardware checks and print plans behind.
Allow the new tab and leave the source tab open until it loads.
Solid editing is a private evaluation. If the handoff fails, open the
design JSON in the editor. For a multi-part design, select a part in
**Export** for one bed-flat mesh. Check its size against your bed.
Full layout STL and 3MF exports can exceed the bed in a single row.
Use **Prepare** to arrange the copies. **All files · ZIP** includes the
configuration, manifest, assembly and individual files. See [coordinates
and formats](docs/m1/exports.md) before placing prints.

Use **Projects → New local project** to retain independent copies in this
browser. Wait for **Saved locally**. Return via
[Customizer](http://127.0.0.1:8785/customizer/) or
[CAD Studio](http://127.0.0.1:8785/cad-studio/) on the same origin and profile.
Each can preview documents edited by the other. To edit a solid, open
[CAD Studio with editing enabled](http://127.0.0.1:8785/cad-studio/?parts).
Save or download session work before leaving the page.
Model links start a standalone session. Browser data can be cleared.
**Download private backup** includes all documents, trash and original
STEP headers. To avoid persistence use **New session**. See the
[project replay](docs/m4.5/testing.md) and
[sample](examples/rack.cadproject.json).

**Duplicate document** creates a named variant without a print plan.
**Duplicate with quantities and printer** keeps the requested quantities
and clears placements, rotations and locks. An enclosure check stays in
the tab unless you select **Include hardware** when creating the project or
**Keep in document** in the fit panel. Project v3 stores those three
measurements in millimetres as `hardware_mm` on the enclosure document.
Back up the project before using a new format: older readers reject v3.
Without hardware measurements, projects still use v1, or v2 with plans.
Changed or unavailable local records prompt a check before manufacturing
from an older tab. **Reload saved** replaces this tab's work; download a
private backup first to retain both versions. Switching documents preserves
the previous saved contents. A pending configuration stays out of project
backups until the worker accepts it. Save changed hardware with Ctrl/Cmd+S
and confirm the measurements, or discard the changes in **Projects**.
The first plan save also offers to keep a complete hardware measurement.
Incomplete measurements pause plan saves and private backups. Finish the
three dimensions in Prepare, or return to Design to restore or clear them.
If you opened a project while measuring a standalone enclosure, use
**Projects → Add enclosure with private measurements** to recover it.
Confirm the source before copying from a tab with an older save.

In Prepare, enter **Complete sets** to repeat every source occurrence or
choose **Selected part only** to override a single quantity. Press Enter or
**Set quantity** before arranging, saving or downloading. Escape cancels the
draft. **Placement checked** covers rectangular bounds; check the imported
plate, brim and tool clearance in the slicer. Plate filenames include the
copy count and a short layout identifier. Browser exports include a short
design fingerprint, plus the bore for a washer. Project downloads also
identify the project, document and revision. `unverified` flags a saved
revision that could not be confirmed. A direct single-part 3MF contains one piece;
use **Prepare** for saved quantities. **Zoom to copy** follows the selected
copy on the bed.
After arranging, Tab from **Arrange all** to **Go to download**. The
Geometry selector applies to the direct download. ZIP and Prepare start
from the whole design, including hidden production parts.

When adding an assembly component, choose a project snapshot to reuse
configured dimensions or a standard part for defaults. Check the amber
preview and confirm its position in millimetres. The browser checks up to
eight assembly instances for interference. For larger assemblies choose
**Check all assembly pairs** in Export or Prepare, or run `cad interference
DESIGN.json`. A known overlap or enclosure fit conflict requires confirmation
to download a test prototype (`-fit-override`). For incomplete checks, finish
the measurements or explicitly accept an unchecked prototype (`-fit-unchecked`).
Any known dimension that cannot fit still counts as a conflict.

`cad prepare` reports `fit` separately from placement and slicer recentering.
It checks saved hardware and runs the full assembly check. `cad prepare export`
refuses conflicts unless you pass `--accept-fit-conflict`, and inconclusive
results unless you pass `--accept-unchecked-fit`. Both mark the output
filename and the geometry files inside a ZIP. Neither flag allows invalid
placements or accepts recentering risk.

`cad prepare arrange PROJECT --review --out DIR` preserves quantities for
unambiguous matching parts and repacks changed ones. Review the `review`
counts in `--json` output. If copies would be lost, inspect the changes
in Prepare. Add `--reset-changed` only to deliberately discard superseded
copies and start changed parts at one each.

`cad generate` produces raw geometry. For assemblies, it runs the full fit
check and requires the same fit flags for conflicting or unchecked output
except GLB-only previews. `manifest.json` reports `fit`, `export.layout`
and the print mesh bounds in `export.print_size_mm` (XYZ). A multi-part
row can exceed the bed. Use `cad prepare` to check and arrange plates.

In CAD Studio, enter a length as `40` or `40mm`. Formulas still require
consistent units. **Drill hole** starts on the top or bottom XY face of
supported stock and follows the height through compatible cuts. For a
rectangular or circular XY extrusion it starts at the solved profile centre.
The footprint shows the original stock envelope. Preview the draft before
confirming the M6.45 reader requirement at Apply. For other
stock, check thickness and underside Z in **Construction settings**.
Apply checks the actual shaft, remaining floor and recess at subtraction.
Later operations can add material back. For an intentional notch, subtract
a cylinder. Select the drill in History for its dimensions, **Edit position**
to move it, or **Construction** for individual features. Switch between
blind and through, or change the recess type, without losing the values
entered in the current draft. On compact screens, **Go to Apply** jumps to
the effects of the edit and the Apply button. When editing a shared value,
press Enter to review the affected features. Expand **Dependent dimensions**
to see which values will change, then choose **Apply**.

On phones, drag the handle beneath the model up or down to resize it,
or tap to switch between two heights. This also works during a draft.
Open **Views** for perspective, edges or three views. In Customizer,
switch between **Design**, **Inspect** and **Export**. In Prepare, **Save plan**
keeps placements locally. Open **Plan tools** for undo and session projects. In CAD Studio
use `/` for the operation search, arrow keys in history, and F6 for the
viewport. **Measure → Enter a point** accepts world coordinates from the
keyboard. For linked dimensions choose the shared parameter or a local
copy before applying. Escape leaves the drawing tool first. Confirming
discard loses the sketch changes.

After building both apps and their worker, run `node scripts/checked-output.mjs RESULTS_DIR`
and `python scripts/verify_checked_output.py RESULTS_DIR` (requires OCP)
for the drill, assembly, coupon and hardware checks. Run `node scripts/manufacture-ui.mjs RESULTS_DIR`
for output and project checks, `node scripts/workspace-ui.mjs`
and `node scripts/revision-ui.mjs` to check the [editing and manufacturing
workflows](docs/roadmap/workspace-review.md) in Chromium. Set `CHROME` to the browser
executable and `SOFTWARE=1` for software rendering when necessary.
An optional directory argument writes screenshots.

For the [modular subrack](docs/m4/demo.md), the field export includes
oversize study solids. Keep the compact configuration, materialized
assembly, BOMs and All files ZIP private. **Coupon ZIP** is a separate
geometry-only package for the four [fit specimens](docs/m4/mechanics.md).
The designs have no physical validation.

**STEP privacy:** Design JSON, Manifest (including per-part downloads) and
ZIP contain the original STEP text and headers even when the reference is
hidden. For printing share only a reviewed, authorised loose 3MF or STL.
See [safe sharing and CLI output](docs/m3.5/references.md).

### Five-minute assembly tour

1. In [Assembly](http://127.0.0.1:8785/cad-studio/?model=assembly&multi), use
   **Open JSON** with `examples/mount.json`. Select **Left spacer**, then
   **Attach**. Choose **Bottom center**, **Mounting plate** and **Left hole**.
   **Preview alignment** shows the coincident frame. Confirm and repeat
   with **Right spacer** and **Right hole**. Or open `examples/attached.json`.
2. Select the plate. Change **Spacing** from 48 to 52 and **Thickness**
   from 4 to 6. The spacers follow the holes from X = ±24 to ±26 mm,
   Z = 6. Use **Measure**, **Left hole**, **Right hole** to check the distance.
   End measurement before dragging.
3. Choose **Move / rotate**. Drag an arrow, then a ring. Try **Local axes**
   and **Snap**. All three views follow the assembly. Escape cancels a
   gesture. For keyboard placement enter world XYZ and angles and **Apply**.
4. Select a spacer. **Detach in place** keeps its current pose. **Undo**
   restores the attachment. Hide a copy, **Download design JSON**, then reopen it.
   Visibility resets. Choose **Full assembly** and **All files · ZIP**.
   The amber ring stays out of manufacturing geometry. Editable JSON and
   bundles include any [embedded reference](docs/m3/references.md).
5. Substitute the saved JSON for `examples/attached.json` in the CLI commands
   below. Try `examples/chain.json` for a rotated four-level assembly.

## CLI and verification

Use another developer shell. The native CLI requires neither the worker
container nor a graphics adapter. Give `generate` a fresh output directory.

```sh
scripts/verified.sh cargo build --locked --release -p cad-cli --bin cad
mkdir -p out
cad=target/release/cad
"$cad" list
"$cad" validate examples/mount.json --json
"$cad" generate examples/attached.json --out out/mount
"$cad" interference examples/attached.json --json
"$cad" inspect out/mount/assembly.step --json
"$cad" describe enclosure --json
"$cad" schema enclosure
"$cad" presets enclosure
"$cad" defaults enclosure >out/design.json
"$cad" validate out/design.json --json
"$cad" generate out/design.json --out out/box
"$cad" inspect out/box/assembly.step --json
```

For browser automation install Chromium separately. The M3 check
rebuilds release files and runs unit tests, Clippy, CLI, form, Studio and
worker recovery tests. `npm ci` installs the locked test dependencies.

```sh
export ENGINE=podman
export CHROME="$(command -v chromium)"
SOFTWARE=1 sh scripts/check3.sh
NO_GPU=1 node scripts/gestures3.mjs   # WebGL2, record the reported adapter
```

For the archived comparisons, no browser or rebuild is needed:

```sh
python3 scripts/summary3.py              # M2.5 → upgraded baseline → M3 and gestures
d=docs/m2.5/evidence/perf
node scripts/bench2.mjs summary "$d/m2.json" "$d/m2.5.json"
python3 scripts/summary25.py "$d"
```

[Test matrix, hardware WebGPU and evidence regeneration](docs/m2.5/testing.md) ·
[WASM attribution](docs/m2.5/attribution.md) · [Upstream issues](docs/m2.5/upstream/issues.md) ·
[Independent geometry checks](docs/m2/geometry.md) · [CLI reference](docs/m1/cli.md).
Check actual adapter fields before interpreting timings as hardware results.

## Rust CAD experiments · M0.5

[Decision](docs/m0.5/decision.md) · [Architecture](docs/m0.5/architecture.md) ·
[Compatibility and verification](docs/m0.5/compatibility.md) · [Benchmarks](docs/m0.5/benchmarks.md) ·
[Distribution review](docs/m0.5/distribution.md). Private research only.

Run `devenv shell` in this directory, or install the Rust and bindgen versions
below. A static server is sufficient. The UI and worker are separate WASM
modules. Commands assume Docker; set `export ENGINE=podman` for rootless Podman.

```sh
sh scripts/ui.sh auto
sh scripts/worker.sh    # needed for ?cad and ?bench&gauges
python3 -m http.server 8785 --bind 127.0.0.1 --directory dist
```

* [Standalone viewer](http://127.0.0.1:8785/auto/?mesh): inspect the wedge or open a local binary STL. No worker starts.
* [Three views](http://127.0.0.1:8785/auto/?multi): change spacing, hide a body, link selection and remount Top.
* [CAD generator](http://127.0.0.1:8785/auto/?cad): edit the gauge, inspect edges, download STEP/STL/GLB.
* [Rendering benchmark](http://127.0.0.1:8785/auto/?bench): choose complexity and organization, or open [64 real gauges](http://127.0.0.1:8785/auto/?bench&gauges) with the worker. `sh scripts/ui.sh a shell webgpu webgl auto` builds all comparison routes. With Node 24, Chromium and the build prerequisites, `HEADED=1 sh scripts/bench.sh` builds and runs the suite and saves `out/bench05/results.json` and `summary.md`. See [local hardware instructions](docs/m0.5/benchmarks.md).
* **Dioxus Native:** `scripts/verified.sh cargo run --locked --release -p native` in a graphical session. [Requirements](docs/m0.5/native.md).
* **CLI:** `scripts/verified.sh cargo run --locked --release -p cad-cli -- generate --model nuc7 --gap-mm 0.30 --out out/nuc7`.

Use the verified wrapper for native kernel commands. Plain Cargo permits
cadrum's unverified download path. See [provisioning](docs/m0.5/distribution.md).
Fixtures are optional for these demos; keep models, derivatives and screenshots private.

## M0 · Fit Lab (historical reproduction)

Use an isolated copy at the historical revision for evidence regeneration
below. Its scripts write directly into `docs/m0/evidence/`. The M1 worker
places STL meshes in positive print coordinates. In a current checkout
use [the M1 verification commands](docs/m1/testing.md), including the
`--packed` option for comparing worker STLs with the original gauges.

For the [original assignment](M0-rust-cad-dioxus/M0.md) and the commands
below, use revision `ca9c001` for the exact old implementation.
On this branch A retains three-d, B uses the new wgpu renderer, and Native
uses live CAD in two panels. The legacy measurement scripts below **write
into docs/m0**; use an isolated copy for those runs.

Two Dioxus Web viewports, an OCCT worker, a native generator and two desktop experiments. See the [decision](docs/m0/decision.md), [A–F matrix and integration notes](docs/m0/integrations.md), [measurements](docs/m0/evidence/summary.md) and [assignment](M0-rust-cad-dioxus/M0.md). Private feasibility experiment; keep the fixtures and derivatives local.

Retain the original private handoff at `M0-rust-cad-dioxus/` beside `Cargo.toml`. A source-only checkout needs this directory restored separately for fixture tests, reference comparisons and Native E. Web and CLI builds do not depend on fixture files.

## Five-minute tour after prerequisites

Run from the repository root. You need stable Rust 1.100.1 with the wasm target, a C/C++ toolchain, pkg-config, CMake, curl/network access on first build, wasm-bindgen-cli **0.2.130**, Docker or Podman for the CAD worker and a static file server. No Nix or Dioxus CLI required. Cold downloads and compilation can take longer. Linux x86-64 tested. The pinned cross image is Linux; on an ARM Mac you may need amd64 emulation. macOS untested.

```sh
rustup toolchain install 1.100.1 --target wasm32-unknown-unknown --component rustfmt,clippy
cargo install --locked wasm-bindgen-cli --version 0.2.130
(cd M0-rust-cad-dioxus/fixtures/nuc-v2 && sha256sum -c SHA256SUMS)
sh scripts/ui.sh a b shell
sh scripts/worker.sh    # or ENGINE=podman sh scripts/worker.sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory dist
```

* [A · three-d/WebGL2](http://127.0.0.1:8765/a/) and [B · wgpu/WebGPU](http://127.0.0.1:8765/b/) start CAD automatically. `sh scripts/ui.sh a` or `sh scripts/ui.sh b` builds just one. Append `?fixed` to test the renderer without CAD. Click **Load live gauge** to start CAD and remove `?fixed` from the URL. [Shell](http://127.0.0.1:8765/shell/) is the payload baseline.
* Pick NUC8 and type `0.60`. Check the **126.20 × 118 × 10 mm** readout. Drag to orbit, Shift-drag to pan, scroll to zoom, fit, click a strip or cylindrical wall and click the background to clear. The selected key belongs to that revision. Reset restores NUC7 and 0.30. Try a download, toggle the viewport and restart CAD. On a browser without WebGPU use A for viewing; B still exports.
* Static hosting: keep `a/` or `b/` and `cad/` as siblings under any prefix. Serve JS modules as JavaScript and WASM as `application/wasm`, over loopback or HTTPS. No special isolation headers. The worker starts immediately unless `?fixed`. No CAD server. Python only serves static files.

## Native generator (independent of browsers and containers)

```sh
cargo run --release -p cad-cli -- generate --model nuc7 --gap-mm 0.30 --out out/nuc7
cargo run --release -p cad-cli -- generate --model nuc8 --gap-mm 0.30 --out out/nuc8
cargo run --release -p cad-cli -- inspect out/nuc8/gauge.step --json
```

Outputs: `gauge.step` from the solid, `gauge.stl` (unitless, **import as mm**), `gauge.glb` (metres, Y up), `views.png` and `manifest.json`. Gap is mm per side, 0 through 1 inclusive; this is a test range. Use a fresh output directory. First build downloads target-specific OCCT into the Cargo target tree.

## Desktop spikes

```sh
cargo run --release -p native
# In a separate run, after building A and the worker above:
cargo run --release -p webview
```

E needs system fonts, a graphical session, winit and a supported wgpu driver (Linux: Vulkan loader/ICD, X11 or Wayland, xkbcommon). Resize and press **Switch gauge**. The private fixture STL files are embedded in this binary. F needs GTK3, WebKitGTK 4.1 and libxdo development packages on Linux (e.g. `libgtk-3-dev libwebkit2gtk-4.1-dev libxdo-dev`); run in this directory with `dist/` present. It serves the local A build through a WebView protocol, without the Python server.

## Verification

```sh
cargo fmt --all --check
cargo test --locked --release -p cad-runtime -p model -p cad-cli
cargo clippy --locked --release -p cad-runtime -p model -p cad-cli --all-targets
for f in a b ''; do cargo clippy --locked --release --target wasm32-unknown-unknown -p demo --features "$f"; done
ACTION=clippy sh scripts/worker.sh
cargo clippy --locked --release -p native
cargo clippy --locked --release -p webview
python3 scripts/inventory.py > docs/m0/evidence/licenses.tsv
```

With both builds served as above and native outputs generated, in another shell (Node 24, Chromium, Python 3.13 for OCP):

```sh
npm ci
export CHROME="$(command -v chromium)"   # or set an absolute Chromium executable path
# Linux: set both to your Chromium installation's absolute vk_swiftshader_icd.json
# when ANGLE otherwise selects Mesa. Check the adapter fields in a.json and b.json.
# export VK_DRIVER_FILES=/path/to/vk_swiftshader_icd.json
# export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
node scripts/browser.mjs startup
node scripts/browser.mjs fixed
node scripts/recovery.mjs
node scripts/browser.mjs
python3 -m venv out/check
out/check/bin/pip install cadquery-ocp-novtk==8.0.1.1.0
out/check/bin/python scripts/verify.py a b > docs/m0/evidence/geometry.json
python3 scripts/summary.py > docs/m0/evidence/summary.md
```

The benchmark runs for several minutes and rewrites raw evidence. Use `BUILD=a` or `BUILD=b` to test one. SwiftShader flags are for an isolated automation browser only. `node scripts/probe.mjs` diagnoses WebGPU availability and device loss on Linux. For the Firefox smoke test run `geckodriver` on port 4444 with a display, then `FIREFOX="$(command -v firefox)" python3 scripts/firefox.py`. OCP requires shared GL, X11, expat, zlib and C++ runtime libraries. `scripts/verify.py` without arguments checks just CLI and references. No rack rebuild is involved.

To clean generated files, stop the server, run `cargo clean` and remove `dist/`, `node_modules/` and any disposable `out/` subdirectories. The container writes its cache in `target/worker/`; rootful Docker may require container-owner cleanup. No caches or generated binaries belong in source control.
