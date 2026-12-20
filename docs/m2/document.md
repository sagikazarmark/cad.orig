# Experimental assembly document v1

Open [examples/mount.json](../../examples/mount.json) in Studio or start
with `?model=assembly`. The file is also the compiled default for
`cad defaults assembly`. It uses the [Design v1 envelope](../m1/configuration.md)
with `format_version: 1`, `model: "assembly"` and `model_version: 1`.
Existing standalone designs keep their original envelopes.

## Reproduce the sample

In `devenv shell`, from the repository root, use a fresh output directory:

```sh
scripts/verified.sh cargo build --release --locked -p cad-cli --bin cad
cad=target/release/cad
"$cad" validate examples/mount.json --json
"$cad" generate examples/mount.json --out out/mount
"$cad" inspect out/mount/assembly.step --json
```

Expect three solids in STEP, with overall dimensions **72 × 30 × 6 mm**.
The preview also shows an amber clearance ring. `manifest.json` preserves
all four occurrences; `export.build` lists `plate`, `spacer`, `spacer`.
Open `out/mount/config.json` to edit the same design again.

| Instance ID | Definition ID | Component | Translation (mm) | Export |
|---|---|---|---|---|
| `base` | `plate` | `plate` | 0, 0, 0 | Yes |
| `spacer-left` | `spacer` | `washer` | −24, 0, 4 | Yes |
| `spacer-right` | `spacer` | `washer` | 24, 0, 4 | Yes |
| `keepout` | `clearance` | `washer` | 0, 0, 4 | Reference only |

All rotations start at zero. Try editing **Thickness** on the left spacer:
both spacers change. **Duplicate** adds another occurrence of the same
definition. **Make independent** copies the definition under a new ID and
redirects only the selected occurrence. Renaming, moving and rotating affect
one occurrence. **Reference only** applies to every copy of a definition.
Hiding an occurrence affects the view alone. Removing the last occurrence of
a definition also removes that definition.

## File contract

`parameters` has exactly two ordered arrays. All fields are required.
Imports reject unknown fields. Save full values, including zero angles
and `reference: false`. Visibility, cameras, selection, history and unfinished
edits stay in the editor.

* `definitions` contains **1–16** objects. Each has an `id`, a `component`
  (a complete nested Design) and a boolean `reference`. Every definition
  must have at least one occurrence. At least one must be printable.
* `instances` contains **1–32** objects. Each has an `id`, a `definition`
  matching a definition ID, a `name`, a `translation` array and a `rotation`
  number. Names are trimmed strings of 1–64 Unicode scalar values with no
  control characters. Names may repeat.
* IDs are stable, unique within their own array and 1–64 characters long.
  Use `[a-z0-9]+(-[a-z0-9]+)*` for the whole ID. Keep IDs when changing
  display names. Definition IDs also name individual export files.
* `translation` holds exactly three finite coordinates `[x, y, z]`, each in
  **[−1000, 1000] mm**. `rotation` is finite and in **[−360, 360] degrees**.
  Rotate about the local Z axis first, then translate. At +90°, local
  `(1, 0, 0)` goes to `(x, y + 1, z)`. Both recipes have their bottom on
  Z = 0 and use the centre of their rectangular or circular blank as XY origin.

The manifest's `parts` and `instances` arrays follow document order.
`instances[i].part` is a zero-based index into `parts`. The catalog adds
the occurrence ID and name to each manifest instance. Use the IDs for
identity across revisions; scene indices and picked faces can change.

## Approved component designs

Both use `format_version: 1` and `model_version: 1`. All dimensions below
are in mm. Ranges include both limits.

| Model | Parameters: default (range) | Geometry |
|---|---|---|
| `plate` | `width` 72 (36–200), `depth` 30 (24–120), `thickness` 4 (1–12), `spacing` 48 (12–190), `bore` 5.4 (2–10) | Through holes at X = ±`spacing`/2, Y = 0. A 9 × 5 notch marks the +X, +Y corner. Leave at least 2 mm at both ends: `spacing + bore + 4 ≤ width`. |
| `washer` | `outside_diameter` 12 (3–80), `bore` 5.4 (1–75), `thickness` 2 (0.4–15) | Reuses the standalone washer with at least 1 mm radial wall. The sample's `clearance` uses diameters 18 and 12 and thickness 6. |

`plate` is available inside assemblies. `washer` also remains a standalone
catalog entry. To change the sample's hole spacing to 52, set the two
spacer X positions to −26 and 26 separately. Placements are explicit:
the editor has no mating constraints, interference checks or fit guarantee.

`cad validate` applies the document schema, resolves each approved recipe
and checks its own schema and mechanical rules, including reference parts.
The outer schema alone cannot express this dispatch. Unknown component
models, including nested `assembly`, give `assembly.component`. Unsupported
versions give `format.version` or `model.version`, with no migration.
Parameter diagnostics use JSON Pointers relative to the outer `parameters`,
for example `/definitions/1/component/parameters/bore` (`washer.wall`) or
`/definitions/0/component/model_version` (`model.version`).

## Construction and export

The [component registry](../../crates/generators/src/assembly.rs) supplies
`assembly::components()` for form discovery and the same typed validators
for headless use. To add a recipe, implement `Parameters` with a complete
default and schema, implement `Build` under `kernel` returning
`Assembly::single(part)` in local coordinates, and add `component::<T>()`
to `COMPONENTS`. Use a unique model ID, version incompatible changes and
test the new default, invalid inputs and geometry. Keep this list separate
from the top-level catalog to prevent recursion.

Each definition requests one local solid from `BuildCache` using the
assembly recipe revision and full component Design, including model version.
IDs, names, reference flags and placements are applied after lookup. Moving
a copy reuses a warm solid. Editing a shared component builds one new solid
for all its occurrences. Mesh reuse also depends on tessellation quality.

Assembled STEP and GLB apply occurrence poses. Individual STEP and GLB
contain one local copy. STL and 3MF use print poses and automatic packing;
the sample's two spacers share a 3MF mesh resource. Reference geometry
is excluded from all four formats. See [export coordinates and packing](../m1/exports.md).

Run the [document and geometry tests](../../crates/generators/src/assembly/tests.rs)
in the development shell:

```sh
cargo test --release --locked -p generators assembly
scripts/verified.sh cargo test --release --locked -p generators --features kernel assembly
```
