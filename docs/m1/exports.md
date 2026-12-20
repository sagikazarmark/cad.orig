# Exporting a retained job

`job.export(ext, None)` returns the entire design as bytes.
`job.export(ext, Some("lid"))` selects one copy by definition ID, even
when the assembly places several copies. Unknown formats, unknown IDs and
explicit requests for reference parts fail. Reference geometry is excluded
from all artifacts, regardless of viewport visibility.

| `ext` | Coordinates and contents |
|---|---|
| `step` | Exact solids in mm, Z up. Assembly placements are applied to shallow copies, allowing OCCT to share geometry for repeats. A selected definition stays in its local frame. |
| `glb` | Assembled triangles, or one local definition. Positions map from CAD `(x,y,z)` mm to `(x,z,-y) / 1000` metres, Y up. Normals rotate without scaling. Placements are baked into a single glTF mesh with materials grouped by part colour. |
| `stl` | Binary triangles in print position. Select mm on import; STL has no unit field. |
| `3mf` | 3MF Core geometry, mm, Z up. One mesh resource per printable definition and one transformed build item per copy. |
| `json` | Complete versioned design, suitable for reloading. |
| `manifest` | Full job metadata, including preview references and indices, plus `export.units`, `export.glb_axes` and `export.build`. Each printable build item records its part ID, 3MF object ID, manufacturing triangle count and final 12-number print transform. |
| `zip` | `config.json`, `manifest.json`, `assembly.step`, `assembly.glb`, `assembly.3mf`, and `parts/<id>.{step,stl,glb,3mf}` once per selected definition. Request `stl` separately for a single combined STL. |

## Print placement

STL and 3MF share a layout. Start from the definition's `Part.print`
rotation, independent of how each copy was assembled. Set the lowest
mesh vertex on Z = 0. For one copy, preserve the requested XY translation
unless a minimum coordinate would be negative; shift that axis just enough
to reach zero. For multiple copies, align the front edges at Y = 0 and
pack left to right in assembly order with 5 mm between bounding boxes.
An assembly can exceed a printer's bed. Rearrange items or print individual
parts; check supports, clearances and orientation in the slicer.

The package uses the [3MF Core specification](https://github.com/3MFConsortium/spec_core/blob/1.4.0/3MF%20Core%20Specification.md)
StartPart relationship in `_rels/.rels`, `[Content_Types].xml` and
`3D/3dmodel.model`. The rows of each build matrix are the rotated X, Y
and Z basis vectors followed by the translation in mm (§3.3). The writer
welds split face vertices by rounding position keys to a 0.000001 mm grid,
keeping the first coordinate in each cell. It rejects collapsed index
triples, repeated directed edges and missing reverse edges. These checks
do not establish freedom from self-intersections or physical printability.
The supplied v3.4 project also has Bambu Studio profiles and plate metadata;
these exports leave printer, material and support settings to the slicer.

## Implementation and checks

Mesh and manifest exports call `Solid::mesh` once per selected definition
per request at `Quality::Manufacturing` (absolute 0.025 mm, 0.12 rad).
A bundle reuses those meshes across formats and copies. STEP and config
skip meshing. In [cadrum 0.9.3](https://docs.rs/crate/cadrum/0.9.3/source/src/ffi.cpp),
`mesh_shape` calls `BRepTools::Clean` after extracting the triangulation.
The regression test exports a cylinder after interactive meshing, checks
the increase in triangles and compares with a fresh manufacturing mesh.

The [Rust 3MF options](research.md#manufacturing-archives) reviewed include
`threemf` 0.8.1 and `lib3mf` 0.1.7. Both use `zip` 9. `threemf` serializes
the XML into an intermediate string; `lib3mf` offers more extensive model
and extension handling. The small Core writer streams XML into the same
`zip` 4.6.1 Rust Deflate backend used for bundles. Only validated ASCII
part IDs enter XML attributes and archive paths.

Run `scripts/verified.sh cargo test --release -p cad-kit` in the development
shell for the export tests. They cover STEP reimport with repeated and
rotated parts, GLB units and axes, coarse-to-fine meshing, print placement,
resource reuse, bundle contents and invalid requests. See the [CLI](cli.md)
for producing files from catalog models.

## Technical preview experiment

The native [projection example](../../crates/cad-cli/examples/projection.rs)
reads an exported STEP assembly and uses cadrum 0.9.3
[`Mesh::scene`](https://docs.rs/crate/cadrum/0.9.3/source/src/common/mesh.rs)
to classify silhouette edges and occlusion once per invocation. Both outputs
use a fixed isometric view. Use trusted inputs and new paths:

```sh
scripts/verified.sh cargo build --locked --release -p cad-cli --example projection
target/release/examples/projection svg <out/box/assembly.step >out/box-view.svg
target/release/examples/projection png <out/box/assembly.step >out/box-view.png
```

These are illustrations for design review. The contours depend on preview
tessellation. They have no dimension annotations or guaranteed print scale.
The native CLI package already enables cadrum's `png` feature (tiny-skia)
for the legacy gauge. Leave this dependency out of the browser kernel until
there is a need for downloadable illustrations. For a picture of the live
selection and camera, use a browser screenshot as in `scripts/test1.mjs`.
