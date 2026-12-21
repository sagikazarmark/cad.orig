# Independent assembly export replay

Use the [M2 reader environment](../m2/geometry.md#replay) with assertions
enabled, Python 3.13, OCP 8.0.1.1 and lib3mf 2.5.0. The historical replay
also uses PrusaSlicer 2.9.7. Run from the repository root in `devenv shell`
with `PYTHON` set to the reader interpreter and a current release `cad`
in `${CARGO_TARGET_DIR:-target}/release`. Both scripts consume trusted local
downloads and start a fresh CLI process for each input.

```sh
# After test1.mjs and assembly2.mjs (included in check25.sh):
RESULTS=out/geometry3-legacy sh scripts/geometry25.sh
# With the matching Studio and worker release:
RESULTS=out/m3-browser node scripts/assembly3.mjs
RESULTS=out/geometry3-assemblies sh scripts/geometry3.sh
```

Use separate results directories: both suites include an `edited.json`
report for different workflows. `STUDIO`, `ASSEMBLY` and `M3_BROWSER`
override the download directories `out/studio`, `out/assembly-browser`
and `out/m3-browser`, respectively. Fresh CLI exports stay under unique
`out/geometry25.*` and `out/geometry3.*` directories.

## What the runners verify

* [Seven prior cases](../../scripts/geometry25.sh): retain the five M1
  comparisons against archived reports, both slicer checks and the two
  free mount cases. The CLI still reads `examples/mount.json` as v1.
  For comparison only, the checker maps each v1 angle `z` to `[0,0,z]`
  and treats an omitted v2 attachment like `null`. Each bundle retains its
  original design in the report. The edited base moves +2 mm in X and
  rotates 17° about Z; the free spacers must stay put. Cache, copy counts,
  reference omission and the unchanged print layout are still checked.
* [Attached sample](../../examples/attached.json): the two spacer bores
  must meet the plate at local (−24, 0, 4) and (24, 0, 4) mm.
* [Browser edit](../../scripts/assembly3.mjs): after detach and undo,
  the saved design must have both links, a 52 mm pitch and a 6 mm plate.
  The local contacts are now (±26, 0, 6) mm. The base rotates by
  (23°, −37°, 41°) about fixed XYZ axes and translates by (3, −4, 7) mm.
  The runner passes the saved `edited.json` directly to `cad generate`.
  When `edited.zip` accompanies it, the same geometry checks run on the
  worker bundle. Its preview job must show zero solid builds and three
  mesh hits. The report must show `parity: pass`. A JSON-only run is
  identified by `parity: not requested`.
* [Chain](../../examples/chain.json): base → lower → upper → cap.
  The stack runs along world +X. The three contacts must occur at X = 14,
  16 and 18 mm, Y = −4 mm, Z = 30 mm. The upper spacer turns 90° in its
  parent frame. The cap's right-hole anchor is on the **top** face; a 4 mm
  offset puts the **bottom** rim on the upper spacer. Its origin is
  (18, −4, 6) mm and its local +X points along world +Z.

* [Imported STEP](../../scripts/verify_reference3.py): confirm that the
  clipped wedge is absent from manufactured geometry and its washer
  bottom centre is `(12,24,15)` mm with normal `(0,-1,4)/√17`. With
  `out/reference3` from the browser test (`M3_REFERENCE` overrides),
  separately check its saved configuration and worker bundle against
  the manual frame at `(47,-6,14)` with extrinsic angles `(30,0,90)`.

## Independent measurements

[verify3.py](../../scripts/verify3.py) constructs basis vectors by
trigonometry and walks the saved links by ID. With coincident anchor axes
and local anchor origins `a` and `b`, the child origin is
`parent_world(a + offset(-b))`. Only the rotations act on basis vectors.
The expected poses come from the input JSON. Manifest free poses must
match exactly; attached rotation matrices and translations may differ
by at most 10⁻⁹ per entry to allow equivalent Euler decompositions.

The [bundle reader](../../scripts/verify1.py) checks STEP units, validity,
solid count, volume, centroids, pairwise intersections and inverse-placed
local features. The M3 checks read analytic cylinder axes and circular rim
centres in world coordinates from the assembled STEP. Each direction is
oriented towards local +Z, then compared within 10⁻⁸ per component.
`joint_gap_mm` measures the distance between mating rim centres and must
stay below 10⁻⁵ mm. A negative control rotates the expected plate frame
180° about local Z. Both equal holes still match, but the 9 × 5 mm notch
must fail the +X,+Y wall test specifically.

Every indexed GLB corner is converted from Y-up metres back to Z-up mm
and compared to the independently placed mesh within 5 × 10⁻⁵ mm. The
assembly normals must agree with triangle winding (cosine above 0.99).
The print checks require local orientation, bed contact, 5 mm packing
gaps and one 3MF build item per printable copy. The checker also compares
the combined CLI STL triangle by triangle against this layout, in addition
to the individual STLs in each ZIP. The clearance ring contributes to
scene bounds and stays out of all manufacturing files.

These are digital checks for the supplied fixtures. Axis agreement does
not establish physical fit, load capacity or printer suitability.
