# Assembly v2: transforms and migration

The [Design envelope](../m1/configuration.md) stays at `format_version: 1`.
For `model: "assembly"` the catalog now offers `model_version: 2`.
`cad defaults assembly` produces the four free occurrences from
[mount.json](../../examples/mount.json), upgraded to v2. The
[attached sample](../../examples/attached.json) starts at the same world
positions with two parent links. Edit the hole spacing to see the difference.

## Coordinates

All part and assembly frames are right-handed, Z up, in millimetres. Use
column vectors. A placement has a `translation` triple `[tx, ty, tz]` and a
`rotation` triple `[rx, ry, rz]` in **degrees**. Positive angles follow the
right-hand rule. Apply extrinsic rotations about the fixed X, Y and Z axes
of the receiving frame in that order, then translate:

```text
R = Rz(rz) Ry(ry) Rx(rx)
point(p)  = R p + t
vector(v) = R v
A.compose(B) = (Ra Rb, Ra tb + ta)     # B first, then A
inverse(A)   = (Raᵀ, -Raᵀ ta)
```

For example, `[90, 0, 90]` maps `(1, 2, 3)` to `(3, 1, 2)` before
translation. Reversing the rotation order gives `(-2, -3, 1)`. A free
occurrence maps part-local coordinates to world coordinates. An attached
occurrence stores the [anchor offset](relationships.md) in these same two
fields. Each coordinate must be finite and in `[-1000, 1000]`; each angle
must be finite and in `[-360, 360]`. The resolved world origin also has
to fit the coordinate range so a child can be detached in place.

[`parameters::Rigid`](../../crates/parameters/src/rigid.rs) is kernel-free.
Its default is the identity. `from_xyz` rejects nonfinite inputs; the
document validator enforces the application limits. Internally it uses an
f64 unit quaternion and an f64 translation. Composition renormalizes the
rotation. Scale, shear and reflection have no representation. Resolve a
chain in quaternion space. Call `degrees()` only when a consumer needs
Euler angles, e.g. to detach or construct an attached `cad_kit::Pose`.

Euler coordinates are nonunique. `degrees()` returns Y in `[-90, 90]`
and X and Z in `[-180, 180]`. It extracts half-sums and half-differences
of X and Z directly from the quaternion. At Y = ±90° the well-determined
combination is retained with Z set to zero. Compare transformed points
and basis vectors when testing equivalent representations. A free pose
retains the input Euler values in the manifest, including complete turns.

## Loading and saving

* `generators::validate` and `generate` dispatch assembly v1 to the
  original `assembly::Document` schema. The CLI preserves the input version
  in exported `config.json` and `manifest.configuration`.
* [`assembly::v2::migrate`](../../crates/generators/src/assembly/v2.rs)
  checks the envelope, schema and mechanical rules before upgrading. The
  scalar legacy rotation `z` becomes `[0, 0, z]` without conversion through
  radians. IDs, order, definitions, names and translations carry over.
  Migration infers no links from coincident positions. A valid v2 input
  returns unchanged. Studio can save either input as v2 after migration.
* Other assembly versions fail at `/model_version` (`model.version`);
  other envelope versions fail at `/format_version` (`format.version`).
  Nested component models use their own versions. Unknown fields fail
  validation. Standalone recipes keep their own contracts.

## Preview and exports

`Document::resolve()` returns one effective world pose per occurrence in
document order. The generator keeps local solids and meshes reusable across
placement changes. `cad_kit::Pose` uses the shared rigid transform for
points and basis vectors. Solid placement applies the same fixed-axis
sequence through OCCT's axis-angle operations.

| Consumer | Placement and units |
|---|---|
| Manifest `instances[i].pose` | Effective world translation in mm and extrinsic XYZ degrees. `part` indexes `parts`; `id` and `name` identify the occurrence. Source offsets stay in `configuration`. |
| Preview `Body` | Local packet, f32 world translation and three f32 rotation **columns**. Scene encoding preserves these values. Bounds use transformed mesh vertices; picking inverts the displayed matrix and translation to test local triangles. |
| Assembly STEP | One placed solid per printable occurrence in world mm. |
| Assembly GLB | World vertices converted to Y-up metres as `(x, z, -y) / 1000`; rotate normals without translation or length scaling. |
| Individual STEP / GLB | One local copy of the selected printable definition. |
| STL / 3MF and manifest `export.build` | Definition print poses, packed on the bed in mm. One copy per printable occurrence for a full build. 3MF shares mesh resources and records row-vector transforms. |

Reference definitions participate in resolution and preview. Geometry
exports omit them. See the [print layout rules](../m1/exports.md).
The [kernel regression](../../crates/generators/src/assembly/v2/tests/kernel.rs)
checks both spacer bores and the asymmetric plate notch after rotation.
The notch distinguishes otherwise plausible mirrored or reversed placements.
It also checks encoded scene picks, STEP readback, GLB vertex coordinates,
and unchanged STL and 3MF output after moving the assembly.
