# Independent export verification

Seven native/worker pairs passed on Linux x86-64 on 2026-12-20. Each
report lists the CLI ZIP first and browser ZIP second, with SHA-256 for
both. All 36 assembly and individual 3MF packages passed the strict
lib3mf reader without warnings. ZIPs and toolpaths stay out of the evidence.

## M1 designs at the UI migration checkpoint

The five CLI builds used the saved [M1 designs](../m1/evidence/). The
worker downloads came from the [migrated Studio run](evidence/migration/browser.json)
in Chromium 157 on SwiftShader WebGPU. After removing the two input ZIP
hashes, **each parsed report exactly matched its archived M1 report**,
including job quality, measurements, copy counts and vertex deltas.
The largest native/worker vertex separation was 3.08 × 10⁻⁷ mm on the
right rack half. The [M1 checks and tolerances](../m1/verification.md#scope-and-tolerances)
still apply.

| Report | STEP solids | STEP volume (mm³) | Worker job triangles | Manufacturing triangles |
|---|---:|---:|---:|---:|
| [NUC7 + NUC8 rack](evidence/geometry/rack.json) | 2 | 191699.605 | 30832 | 137012 |
| [Enclosure](evidence/geometry/enclosure.json) | 2 | 53092.225 | 4604 | 11212 |
| [Washer](evidence/geometry/washer.json) | 1 | 180.390 | 336 | 840 |
| [NUC7 gauge](evidence/geometry/nuc-gauge.json) | 1 | 32999.772 | 1744 | 1744 |
| [NUC8 gauge](evidence/geometry/nuc8.json) | 1 | 33539.772 | 1744 | 1744 |

## Assembly and edited document

Both producers reproduced [the sample](../../examples/mount.json) and
the browser's saved edit. Each assembly contains three printable STEP
solids totalling 8637.562816 mm³. One 868-triangle plate and **two copies
of one 840-triangle spacer resource** give 2548 manufacturing triangles.
The reference ring extends the scene to Z = 10 mm. It contributes to the
job counts (3388 native, 1372 preview) and has no exported geometry.

* [Sample](evidence/geometry/assembly.json): the 72 × 30 × 4 mm plate has a
  9 × 5 mm notch at +X,+Y and two Ø5.4 mm through holes on 48 mm centres.
  The Ø12 × 2 mm spacers have matching bores, start at Z = 4 mm and share
  the hole axes at X = ±24 mm, Y = 0.
* [Edited](evidence/geometry/edited.json): `base` was renamed `Rotated base`,
  rotated +17° about local Z, then translated +2 mm in X. Its STEP centroid
  moved from (−0.685049, −0.271845, 2) to (1.424364, −0.460255, 2) mm.
  Both spacers stayed in place, including the one hidden before download.
  **The edited holes no longer align with the spacers.** This exercises
  independent placement. The editor does not constrain the parts together.

The edited worker manifest reports three solid hits, zero builds and three
mesh hits. The CLI built all three definitions from the saved JSON in a
fresh process. The maximum matched vertex delta was below 10⁻¹⁵ mm for
both pairs. Within each producer, the sample and edit had byte-identical
`assembly.3mf` and per-part files in this run. The assembly STEP and GLB
changed. Print transforms retained the two 5 mm gaps and bed contact.

[`verify1.py`](../../scripts/verify1.py) checks definition order, IDs,
reference flags, occurrence names, IDs, links and exact XYZ poses against
the document. It measures the plate walls, notch, bores, annulus and
analytic volumes in local STEP, then undoes each placement on the matching
assembly STEP solid and repeats the feature checks. The independent GLB
check compares every indexed corner in CAD coordinates. Expected printable
copies determine the ZIP contents, STEP count, GLB and 3MF resources and
build list. The checker retains the pairwise solid intersection test;
an overlapping user assembly can fail it even if the document is valid.

In-memory negative controls rejected a changed occurrence ID, name,
definition index, reference flag, +360° pose, 10⁻¹⁰ mm translation change,
missing spacer, extra reference files, wrong bore and wrong pitch. Changing
both the document and manifest to claim a 17° rotation while leaving the
sample geometry untouched also failed. A separate OCP plate probe rejected
the notch in the diagonally opposite corner.

## Local slicer smoke test

PrusaSlicer 2.9.7 read the worker's standard Core `assembly.3mf` with a
temporary data directory and CLI defaults, automatic arrangement and bed
lifting disabled, and zero skirt loops. It reported each copy as manifold,
with facet counts matching the verifier. The runner checks for multiple
layers and XY moves with an extrusion field under each distinct object
label, then deletes the temporary files.

| Slicer evidence | Layers | XY moves with E by copy |
|---|---:|---|
| [Enclosure](evidence/geometry/enclosure-slicer.json) | 99 | Base 103578, inverted lid 22183 |
| [Mount](evidence/geometry/assembly-slicer.json) | 13 | Plate 6345, spacers 2192 and 2178 |

The files contain geometry only. The slicer's object labels are local
G-code comments. No printer connection, physical test, publishing or
slicer-specific project export was involved. Check orientation, supports,
material, bed capacity and mechanical suitability separately.

## Replay

From the repository root with release `cad`, Studio, worker and the
[browser test environment](migration.md#checkpoint-verification) available,
use trusted exports and Python 3.13 with assertions enabled. The recorded
readers were Python 3.13.18, OCP 8.0.1.1 and lib3mf 2.5.0. See the
[native library prerequisites](../m1/testing.md#evidence-regeneration).
Put `prusa-slicer` 2.9.7 on `PATH` or set `PRUSA_SLICER` to its absolute
executable path.

```sh
mkdir -p out
python3 -m venv out/check2
out/check2/bin/pip install cadquery-ocp-novtk==8.0.1.1.0 lib3mf==2.5.0
export PYTHON=out/check2/bin/python
run=$(mktemp -d out/geometry2.XXXXXXXX)
cad="${CARGO_TARGET_DIR:-target}/release/cad"
for id in rack enclosure washer nuc-gauge nuc8; do
    "$cad" generate "docs/m1/evidence/$id-config.json" --format zip --out "$run/$id"
done
RESULTS="$run/studio" node scripts/test1.mjs
RESULTS="$run/mount" node scripts/assembly2.mjs
"$cad" generate examples/mount.json --format zip --out "$run/sample"
"$cad" generate "$run/mount/edited.json" --format zip --out "$run/edited"
RESULTS="$run/reports" sh scripts/geometry2.sh "$run" "$run/studio" \
    "$run/sample/bundle.zip" "$run/mount/mount.zip" \
    "$run/edited/bundle.zip" "$run/mount/edited.zip"
```

The [runner](../../scripts/geometry2.sh) accepts the first two directories
alone for the five M1 comparisons and enclosure slice. Append the sample
pair to include the mount slice, then the edited pair for the cache and
placement checks. For an arbitrary pair, use `"$PYTHON" scripts/verify1.py
--require-lib3mf native.zip worker.zip` directly. The runner additionally
requires exact archived M1 report equality except for hashes; platform or
reader changes may affect that comparison.

Recorded runner arguments, in order: `out/m2-m1-geometry`, `out/portal2c`,
`out/assembly-native/bundle.zip`, `out/assembly-browser/mount.zip`,
`out/edited-native/bundle.zip`, `out/assembly-browser/edited.zip`.

I repeated all seven pairs with the cached worker from the `65b9454`
source archive, the five original M1 JSON inputs and a fresh CLI process
per ZIP. All measurements again matched M1, and both slices passed
([replay log](evidence/tests/geometry.log)). The browser's edited JSON
was byte-identical across the two runs.

After the scheduling change I repeated the seven checks using new Studio
downloads on SwiftShader WebGPU. The parsed reports matched the linked
reports above after excluding the input ZIP hashes. The [final hashes](evidence/tests/final-zips.json)
are in CLI, browser order. PrusaSlicer again produced the same layer and
extrusion-move counts for [the mount](evidence/tests/assembly-slicer.json)
and [the enclosure](evidence/tests/enclosure-slicer.json).
