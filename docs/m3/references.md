# Local STEP references

Open [reference.json](../../examples/reference.json) in Studio. The amber
`fixture-base` is a reference. Move or rotate it and the washer follows.
Select **Edit manual anchor** to change where the washer sits on the wedge.
This edits the frame for every copy of the `fixture` definition. **Edit
placement** returns to the occurrence's pose.

## Recreate the attachment

1. In an assembly with a printable component, choose **+ STEP reference**
   and select [asymmetric.step](../../examples/asymmetric.step). This is
   an original, hand-authored seven-face wedge, 40 × 24 × 14 mm overall.
   The clipped corner is at +X, +Y. Its top plane is `z = 9 + x/4` mm.
2. Set the reference's world translation to `[10, 20, 5]` mm and rotation
   to `[0, 0, 90]` degrees. In **Edit manual anchor**, set the local
   translation to `[4, -2, 10]` and rotation to `[0, -14.03624346792648, 0]`.
   The pitch is `−atan(1/4)`, so the anchor's +Z points out of the slope.
   Both rotations use [extrinsic XYZ](transforms.md).
3. Attach a default **Flat washer** by `bottom_center` to the reference's
   `manual` frame with zero offset. Its bottom centre should be at
   `[12, 24, 15]` mm in world coordinates, with axis `[0, -1, 4] / √17`.
   The [attachment solver](relationships.md) uses the frame as entered.
   It does not project the origin onto a face or verify physical fit.

## Storage, privacy and exports

Assembly v2 accepts a `step-reference` v1 component with `reference: true`.
`component.parameters.step` holds the entire ASCII source. Its content
address, `sha256`, is the lowercase hexadecimal SHA-256 of that text after
JSON decoding, **including line endings**. `translation` and `rotation`
define the independent `manual` anchor, initially at the part origin with
identity orientation. Changing either leaves the source digest intact.

Studio reads the selected file locally. The CLI and worker verify the
digest and pass the embedded bytes to the same in-memory reader. They
neither upload the file nor search a directory, URL or machine-specific
path. The STEP header's file name is metadata. Moving the JSON alone is
sufficient. A matching digest checks consistency; import only trusted files.

References contribute to preview bounds and job metadata. Manufacturing
STEP, GLB, STL, 3MF, per-part geometry and the manifest's `export.build`
omit them. The attached washer remains printable, with its own print
orientation. **Saved designs, `config.json`, `manifest.json` and ZIP
bundles contain the source STEP**, including any private header metadata.
Review them before sharing. Send only the required geometry if the source
must remain private.

## Limits and recovery

- One plain ISO 10303-21 text file per reference definition: printable
  ASCII, tab, CR and LF, up to 256 KiB. The assembly allows 384 KiB of
  embedded sources in total. Studio limits opened design JSON to 1 MiB.
  Reuse one definition for linked copies.
- One `HEADER` and one `DATA` section. Up to 4,096 entity records, numeric
  labels and references up to 65,535, and at most 32 nested parentheses.
  Export self-contained geometry without comments, external document or
  file entities, or separate anchor/reference sections.
- Declare the length unit. Cadrum's OCCT reader converts supported units
  into millimetres. Keep the solid's local bounds within ±1,000 mm per
  axis. The manual origin has the same limit and each rotation is within
  ±360°. The kernel requires **exactly one** returned solid with finite,
  positive volume and at most 256 faces. Export a single part separately
  for multi-solid inputs. The reader can sew faces and discard unsupported
  items; verify the dimensions and orientation after import.
- `cad validate` checks the document, source envelope, digest and frame.
  `cad generate` also reads and meshes the solid. These limits cannot
  guarantee a bound on OCCT memory or processing time for complex inputs.
  Simplify the source if import or meshing fails.
- A missing `step` or `sha256`, changed source or invalid frame fails
  validation. Restore the original saved JSON or re-import the source and
  reapply the frame. Undo a failed addition or reopen the last working
  design. Detach children before removing an existing reference. There is
  no automatic replacement or download of missing geometry.

## CLI replay

From the repository root, copy only the design to a fresh directory:

```sh
devenv shell -- scripts/verified.sh cargo build --locked --release -p cad-cli
cad=$(realpath "${CARGO_TARGET_DIR:-target}/release/cad")
run=$(mktemp -d)
cp examples/reference.json "$run/design.json"
(
  set -e
  cd "$run" || exit 1
  "$cad" validate design.json
  "$cad" generate design.json --out first
  "$cad" inspect first/assembly.step --json
  "$cad" generate first/config.json --out second
  for ext in stl 3mf glb; do cmp "first/assembly.$ext" "second/assembly.$ext"; done
)
devenv shell -- scripts/verified.sh cargo test --locked --release -p generators --features kernel assembly::reference
```

Expect one STEP solid of about **180.39025 mm³**, one `washer` build
item and only `washer.*` under `parts/`. The source wedge alone measures
8,266.66667 mm³. The [tests](../../crates/generators/src/assembly/reference.rs)
also exercise inch conversion, rejected multi-solid input, source and
frame failures, and the washer's transformed axis and centre.

On the native replay, STL, 3MF and GLB each matched byte for byte between
the two runs. As a separate check, I read the original wedge and the
exported washer with Python OCP, validated both with `BRepCheck_Analyzer`,
then applied the sample's world placement to the wedge. The minimum
distance (`BRepExtrema_DistShapeShape`) was 0 mm and the common volume
(`BRepAlgoAPI_Common` and `BRepGProp`) was 0 mm³, consistent with contact.
