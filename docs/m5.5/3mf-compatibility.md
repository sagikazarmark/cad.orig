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
  predict possible common translation. Actual naming, grouping, auto
  repair, relative poses and prompts remain unobserved.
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

## Manual card · both GUIs unverified

No installed executable found on PATH, Nix store, user downloads or
Flatpak app roots. No GUI session or prompt responses to report.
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

|Record separately for each file and route|Bambu Studio|OrcaSlicer|
|---|---|---|
|Release source inspected|v02.09.02.65|v2.5.4|
|Observed OS, binary build, nozzle and plate|Unverified|Unverified|
|Open / geometry import / project dialog and prompts|Unverified|Unverified|
|Object tree, grouping, units, seating and repairs|Unverified|Unverified|
|Bounds, common translation, relative vectors, angle|Unverified|Unverified|
|Edit one of the identical bins; check the other|Unverified|Unverified|
|Screenshots before/after, input SHA-256|Pending|Pending|

Use the [local files and hashes](demo.md#local-files-and-cli). For the
edited A1 test, the uncentered group is intentional. Measure each object's
lower-left displacement from [the file](evidence/geometry.json) in mm;
subtract the first displacement from the other four. Record the GUI's
display precision. A common shift preserves relative placement but may
invalidate a keepout. For the 150 mm example choose a matching empty
custom bed if available, or record the different bed used. Test each
plate separately. PrusaSlicer `--info` is an additional parser check;
it prints object-local min/max and cannot verify GUI positioning.
