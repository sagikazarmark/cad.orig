# Independent bundle checks

[`scripts/verify1.py`](../../scripts/verify1.py) reads one full [export bundle](exports.md)
from either producer. With two paths it verifies each, requires the same
versioned Design, then compares the measurements. Success writes JSON to
stdout. A failed check exits nonzero. Use trusted project outputs: OCP and
lib3mf parse native geometry in the Python process.

## Results · 20 December 2026

All five `out/first-studio` downloads passed against native builds generated
from their bundled designs. The linked JSON lists native first, browser
second. Volumes are sums of the imported assembly solids. The worker's
preview count can be lower than the exported count.

| Design and evidence | STEP solids | Volume (mm³) | Worker job triangles | Export triangles, both producers |
|---|---:|---:|---:|---:|
| [NUC7 left + NUC8 right](evidence/verification-rack.json) | 2 | 191699.605 | 30832 | 137012 |
| [Enclosure](evidence/verification-enclosure.json) | 2 | 53092.225 | 4604 | 11212 |
| [Washer](evidence/verification-washer.json) | 1 | 180.390 | 336 | 840 |
| [NUC7 gauge](evidence/verification-nuc-gauge.json) | 1 | 32999.772 | 1744 | 1744 |
| [NUC8 gauge](evidence/verification-nuc8.json) | 1 | 33539.772 | 1744 | 1744 |

The largest matched vertex separation was 3.08 × 10⁻⁷ mm on the right rack
half. STEP solid volumes agreed at six decimal places. The largest relative
mesh volume error was 0.060% on the Ø12 × 2 mm washer with Ø5.4 bore. The
rack spans 482.6 mm assembled and 487.6 mm packed. Check bed size before
printing; each half is 241.3 mm wide. The enclosure's 0.25 mm lip clearance,
four pairs of holes and nine slots passed. The lid is inverted for printing.

An [extra native case](evidence/verification-spacers.json) used the
`Dual NUC8 with spacers` preset with `show_devices=true`. Two reference
occurrences were excluded from exports. One spacer resource served four
build items, making six printable solids across three definitions. All
28 assembly and individual 3MF packages across the eleven ZIPs passed
lib3mf's strict reader. PrusaSlicer, OrcaSlicer, Slic3r and CuraEngine were
unavailable. Slicing, physical fit and self-intersection testing remain
unverified.

After the final form and rack validation changes (`8babf16`), I ran the
same five comparisons again with the NVIDIA WebGPU downloads and native
CLI built from the same source. Each report matched its earlier report
exactly after removing the two input ZIP hashes. The [new hashes](evidence/recheck.json)
identify those inputs. The earlier totals above count each case once.

Negative controls: pairing the two gauges failed the same-Design check.
In-memory changes to the configuration, 3MF unit, build translation, GLB
position and STL winding were each rejected. A single open triangle failed
the connectivity test.

## Reproduce

Use Python 3.13 with `cadquery-ocp-novtk==8.0.1.1.0` and `lib3mf==2.5.0`.
OCP reports version 8.0.1.1. This is a separate OCCT build from the generator's
8.0.2. The XML and mesh checks always run. The additional lib3mf pass runs
when installed; `--require-lib3mf` makes its absence an error. Leave Python
assertions enabled.

```sh
python scripts/verify1.py out/first-studio/washer.zip
python scripts/verify1.py --require-lib3mf out/native/washer/bundle.zip out/first-studio/washer.zip
```

In the recorded Nix environment, use the [existing OCP environment](reference.md#reproduce-privately).
The following replays the comparisons with fresh CLI outputs, using each
download's own `config.json` (including the NUC8 switch):

```bash
set -eu
source out/env
export LD_LIBRARY_PATH=$(ls -d /nix/store/{myhwfd*,nz6yl*,p3sfb*,mm4v6*,kp68n*}/lib | paste -sd:)
py=out/check05/bin/python
run=$(mktemp -d out/verification.XXXXXXXX)
"$py" -m pip install --only-binary=:all: --target "$run/deps" lib3mf==2.5.0
export PYTHONPATH="$run/deps"
cp target/m1-check/release/cad "$run/cad"
cad="$run/cad"
for id in rack enclosure washer nuc-gauge nuc8; do
    worker=out/first-studio/$id.zip
    "$py" -c 'import sys,zipfile; sys.stdout.buffer.write(zipfile.ZipFile(sys.argv[1]).read("config.json"))' \
        "$worker" > "$run/$id.json"
    "$cad" generate --config "$run/$id.json" --format zip --out "$run/$id"
    "$py" scripts/verify1.py --require-lib3mf "$run/$id/bundle.zip" "$worker" \
        > "$run/verification-$id.json"
done
"$cad" defaults nuc-rackmount --preset "Dual NUC8 with spacers" |
    "$py" -c 'import json,sys; d=json.load(sys.stdin); d["parameters"]["show_devices"]=True; json.dump(d,sys.stdout)' \
    > "$run/spacers.json"
"$cad" generate --config "$run/spacers.json" --format zip --out "$run/spacers"
"$py" scripts/verify1.py --require-lib3mf "$run/spacers/bundle.zip" > "$run/verification-spacers.json"
```

The [browser test](../../scripts/test1.mjs) saved these downloads with
`RESULTS=out/first-studio`. For a new [CLI build](cli.md), copy the new
binary instead. Recorded `target/m1-check/release/cad` SHA-256:
`4c87f4ea5d5aec707e7e7b1bd0f678f19edf732d797c35d466b7e659d79e1b75`.
The reports identify input ZIPs by SHA-256 in argument order. Job timings,
revision and STEP headers can change on each run.

## Scope and tolerances

- **ZIP and manifest.** Check the exact file list, printable part IDs,
  configuration, units, occurrence indices, preview count, manufacturing
  settings, build IDs, triangle counts and transforms. The assembly STEP,
  GLB and 3MF and all four per-part formats are read. The separate combined
  STL is outside the ZIP contract.
- **STEP.** Transfer the roots in millimetres, run `BRepCheck_Analyzer`,
  count solids, require positive volumes and test all assembled solid pairs
  for solid intersections. Match local and assembled solids by transformed
  centroid, face count and volume. Use optimal bounds and analytic surfaces
  for dimensions. Coordinates use 0.00001 mm tolerance or six-place rounding.
  The rack's conservative part bounds in the manifest extend 0.164785 mm
  beyond the measured rear face; the checker allows 0.25 mm for this metadata
  and records the difference. Preview bounds use the declared linear
  deflection plus 0.001 mm and include visible reference envelopes.
- **Mechanics.** For the [rack](reference.md), test case clearance with a
  solid intersection, guides, stops, post height, shifted foot rows, deck
  thickness, eight vent profiles, hold-down paths, ear slots, joint bores and
  seats. The right slot heights use the generator's symmetric nominal values.
  The gauge has its own v2 guide spacing, hole diameter and pitch. Check
  [enclosure](generators/enclosure.md) wall and lip offsets from concentric
  arcs, lip depth, paired post and hole positions, vents, optional window,
  lid seating and print flip. Check washer radii, thickness and analytic
  annulus volume. Unknown models receive format checks only.
- **Meshes.** Check nondegenerate triangles, one closed fan per vertex, one
  connected component and positive signed volume. Use 3MF indices directly
  and exact float positions for STL connectivity. Require local mesh bounds
  within 0.03 mm of STEP and mesh volume within 0.1%; STL volume must agree
  with 3MF within 0.001%. Compare every binary STL triangle corner with its
  transformed single-item 3MF position within 0.00005 mm.
- **3MF.** Check OPC content types and StartPart relationship, Core namespace,
  explicit millimetres, distinct model resources, index ranges, references,
  repeated copies, row-vector transforms, print orientation, bed contact and
  5 mm row gaps. Individual resources must match the assembly's local meshes.
  lib3mf also reads each package in strict mode with zero warnings and checks
  units, counts, manifoldness, orientation and build transforms.
- **GLB.** Decode both chunks, the active scene, packed accessors, normals,
  indices and material groups. Convert Y-up metres back to Z-up millimetres
  and compare every indexed corner to the 3MF local mesh in its CAD pose
  within 0.00005 mm. These checks target this exporter's layout.
- **Two bundles.** Compare IDs and copies, measurements, poses, packing,
  STEP face counts and mesh counts. Match manufacturing vertices one-to-one
  within 0.00001 mm. Compare part volumes within 0.01 mm³ and assembled solid
  volumes within 0.001 mm³. Equivalent tessellations can have different
  diagonals and triangle order. Parity does not require byte identity.
