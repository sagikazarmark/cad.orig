# Geometry exchange · review 2026-12-22

Linux x86_64 NixOS. Release sources consulted via GitHub API and raw
files (latest stable tags on review date):

* [Core 1.4.0](https://github.com/3MFConsortium/spec_core/blob/997b385e06f3181cf9aae0c578e0b45ccd48ccb2/3MF%20Core%20Specification.md)
  §§3–4: OPC relationship to the root model, explicit millimetres,
  right-handed bottom front left, row-vector affine transform
  `x'=x*m00+y*m10+z*m20+tx` etc. Build items are manufacturing requests.
  Line 521 expressly allows rearrangement. Components form an object
  (overlaps united); using a component assembly would invite grouping.
  [Production 1.2.0](https://github.com/3MFConsortium/spec_production/tree/e7b7a5ab7051d1957789ff849233c1a731f1d38f)
  adds cross-part references and mandatory tracking UUIDs when used.
  Neither requires vendor plate mappings, project settings, process or
  printer presets, or sliced data. Omit these and all extensions.
* [lib3mf 2.5.0](https://github.com/3MFConsortium/lib3mf/blob/64bb454d1fcb53effa57d3cef752a10d740d41a2/Source/Model/Reader/v100/NMR_ModelReaderNode100_BuildItem.cpp#L95)
  resolves object and matrix separately, default identity. Python binding
  2.5.0 strict mode, no warnings. [Original controls](../../scripts/fixtures55.py)
  generated and read before writer selection. Shared (2 resources),
  distinct (3), baked (3); each three items. Signed volumes 960/600/600
  mm³. Inside corner at (28,40,0), (69,46,0), (105,65,0); last raised
  tip (109,77,5). Last transform +90° about Z then (110,62,2).
  Direct ZIP/XML reader checks transformed vertices, winding, vertex
  links and offsets independently of lib3mf.
* [Bambu Studio v02.09.02.65](https://github.com/bambulab/BambuStudio/tree/7aff212e8ab491fb29065973e65de5e5fe0918b8)
  Dec 8; [OrcaSlicer v2.5.4](https://github.com/OrcaSlicer/OrcaSlicer/tree/74449c731fb5ebcbb13dd950aa2016feef83a76c)
  Dec 14. Line pairs below Bambu / Orca. `src/slic3r/GUI/Plater.cpp`
  25072 / 16232 project load requests LoadModel | LoadConfig; geometry
  only and Add (25662 / 16716) use LoadModel. Non-vendor input may be
  routed to geometry even through Open (Bambu 26962–27241; Orca
  9260–9280). `src/libslic3r/Model.cpp` 448,515–523 / 472,537–542
  dispatches `load_bbs_3mf` and has a separate `load_3mf` path for
  Prusa format. `Format/bbs_3mf.cpp` 4134 / 3732 reads unit scale,
  `_handle_start_item` 4568 / 4119 resolves transformed instances by ID.
  Names can come from object attributes or fallback/metadata. Both have
  explicit third-party instance splitting (2418 / 2141; Orca excludes
  published files). Don't rely on that conditional behavior or presume
  editing independence. `Model::looks_like_multipart_object` 904 / 898
  considers differing minimum Z. Plater 13417 / 9962 can prompt and
  combine; 13533 / 10004 seats objects, 13553 / 10020 centers a
  non-project 3MF as a group in the one-by-one path. These branches
  predict possible common translation. See [desktop results](#desktop-results)
  for observed behavior.
* Both release trees `resources/profiles/BBL/machine/Bambu Lab A1 0.4 nozzle.json`
  specify 256 height and empty bed_exclude_area. Inherited
  `fdm_bbl_3dp_001_common.json` printable_area corners (0,0), (256,0),
  (256,256), (0,256). Model that nominal cube only. Five mm edge inset
  and five mm gap are study choices. Clips, purge, brims, start routines,
  changed profiles, tool motion and sequential clearance remain unknown.
  See also [Bambu's volume notes](https://wiki.bambulab.com/en/knowledge-sharing/print-volume-limitations)
  and [Orca's import and export guide](https://www.orcaslicer.com/wiki/general_settings/import_export).
  Machine-specific exclusions from another product are not assumed here.

**Writer decision:** distinct named resources and one transformed item
per copy. Avoid dependency on implicit instance splitting, retain local
coordinates and an inspectable transform. Keep internal geometry shared.
One Core file per plate. A centered group reduces recentering risk only
on the matching bed. No vendor project identity or plate claims.

## Desktop results

The [optional suite](testing.md#optional-real-slicer-integration) runs
the release binaries in separate offline profiles. Both GUI saves
confirm `Bambu Lab A1 0.4 nozzle`, 256 × 256 × 256 mm and an empty
`bed_exclude_area`. Selecting the preset matters: the initial unconfigured
default printer showed out-of-bounds warnings for the edited plate.

On Linux x86-64, Bambu Studio 02.09.02.65 and OrcaSlicer 2.5.4 each
opened all seven files via **File → Open Project** and **Add** into
fresh empty projects. Neither required a multipart, repair or scaling
decision. Bambu Studio displayed “The 3mf is not from Bambu Lab, load
geometry data and color data only.” OrcaSlicer loaded the objects without
that notice. Orca's stderr included a GTK warning for a theme icon.

|Source file|Objects|CLI XY shift, both|GUI XY shift, both routes and apps (mm)|
|---|---:|---:|---:|
|Centered A1|5|0, 0|0, 0|
|Edited A1|5|0, 0|0, −5.246|
|150 mm plate 1 on A1|3|0, 0|+53, +53|
|150 mm plate 2 on A1|2|0, 0|+53, +53|
|Distinct, shared and baked keys|3 each|0, 0|+62.5, +71.5|

The CLI and GUI have different placement behavior. With automatic
orientation and arrangement disabled, CLI export kept the edited plate
at its input coordinates. Both GUIs centered the bounding rectangle:
the edited plate moved from center (128, 133.246) to (128, 128).
**Recheck keepouts after import.** An unchanged relative layout can
still cross a fixed bed exclusion after a common translation.

Both GUIs also loaded the edited file at startup. After Save Project As,
the driver selected `part-004` on the canvas, dragged it 40 screen pixels
left and saved another copy. Bambu Studio moved it by (−18.077649,
+0.707107) mm, OrcaSlicer by (−17.655177, −0.000006) mm. In both, all
four other meshes including the identical `part-005` stayed in place.
This tests independent position editing. The different drag distances
reflect screen input; they are not calibrated millimetre commands.

|GUI|Default A1|Edited, selected|After drag|
|---|---|---|---|
|Bambu Studio|[Open](evidence/slicers/bambu/opena1.png)|[Before](evidence/slicers/bambu/selected.png)|[After](evidence/slicers/bambu/moved.png)|
|OrcaSlicer|[Open](evidence/slicers/orca/opena1.png)|[Before](evidence/slicers/orca/selected.png)|[After](evidence/slicers/orca/moved.png)|

[Recorded report](evidence/slicers/report.json) · [Checker](../../scripts/slicers55/check.py).
The CLI reported manifold meshes with the expected facet counts.
The checker resolves build and external component transforms in saved
projects. It compares all world vertices after the stated shifts with
a 0.001 mm tolerance, then checks oriented triangle connectivity,
Z seating, object counts, names for distinct inputs and the GUI plate
assignment. Largest residual: 0.00000526 mm. The three key controls
matched exactly after translation. Both slicers wrote three top-level
objects for the shared control. Bambu repeated `key-2`; Orca omitted
the last object name in its saved metadata. All five distinct PS1
names survived. Retain the distinct-resource writer.

## Manual card

For versions, profiles and edit types beyond the automated test:
Use disposable offline profiles without accounts, printer or network.
Select A1 0.4 mm and an empty plate. Record app version, OS, profile and
screenshots of each route. Open each control separately, then repeat via
Import/Add into a fresh plate. Choose geometry only and **No** to
multipart; decline conversion, scale, repair, split and Arrange. Log
exact messages and stop if forced. Try project-open separately and note
fallback. Check three top-level objects, heights 8/5/5, Z minima zero,
notch positions above. Scale only key-2 by 110% or rotate it 90°; verify
key-3’s dimensions, angle and coordinates remain unchanged. Discard.
Repeat with the five-object A1 file and both singles, comparing world
bounds in the evidence. Classify exact / same translation for all /
relative change / linked edit separately. If poses differ try baked
control, record differences; do not correct them to pass. Never slice.

Use the [local files and hashes](demo.md#local-files-and-cli). For the
edited A1 test, the uncentered group is intentional. Measure each object's
lower-left displacement from [the file](evidence/geometry.json) in mm;
subtract the first displacement from the other four. Record the GUI's
display precision. A common shift preserves relative placement but may
invalidate a keepout. For the 150 mm example choose a matching empty
custom bed if available, or record the different bed used. Test each
plate separately. PrusaSlicer `--info` is an additional parser check;
it prints object-local min/max and cannot verify GUI positioning.
