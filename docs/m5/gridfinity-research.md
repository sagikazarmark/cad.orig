# Gridfinity sources and product scope

Retrieved 2026-12-21. Zack Freedman's [launch](https://www.youtube.com/watch?v=ra_9zU-mnl8),
[Divider Bins 60721](https://thangs.com/designer/ZackFreedman/3d-model/Gridfinity%20Divider%20Bins-60721)
and [Baseplates 60925](https://thangs.com/designer/ZackFreedman/3d-model/Gridfinity%20Baseplates-60925)
establish the family: interchangeable storage blocks on a common foundation.
The [divider](https://a360.co/3vbu9B5), [frame](https://a360.co/3ccHbsg)
and [weighted plate](https://a360.co/3uCJ2gR) source links redirected to
Autodesk shares returning 403 here. No inspection or license inference from
those files. [Community directory](https://gridfinity.xyz/) credits Chappel
as inspiration, states 42 × 42 × 7 and calls the original MIT. Its
[specification](https://gridfinity.xyz/specification/) explicitly calls
willtree8's sheet a draft and describes optional 6 × 2 magnets and M3 screws.

|Source inspected (Git HEAD where applicable)|Workflow and decisions|
|---|---|
|[Stu142](https://stu142.com/Gridfinity-Documentation/), [drawing_svg](https://github.com/Stu142/Gridfinity-Documentation/tree/e9d737dae9bd546b419e34ed338972a5df79a275/drawing_svg), FreeCAD drawings V1|Dimensioned baseplate_profile, baseplate_radius, bin_bottom_profile, bin_radius, bin_total_height and bin_sharp_stacking_lip_profile. Use the sections as an independent nominal reference. Sharp and rounded lip variants differ.|
|[Rebuilt](https://github.com/kennetek/gridfinity-rebuilt-openscad/tree/910e22d8607fd7f5f51ad5e5cbc5287a76810bfd), gridfinity-rebuilt-bins.scad, src/core/{standard,gridfinity-baseplate}.scad|Ground-up OpenSCAD port, acknowledges small fillet differences. Customizer defaults 3 × 2 × 6, height in units excluding lip; also inner/outer mm modes, tabs, magnet and screw variants, vase and skeleton options. Render/export meshes. Adopt explicit height semantics, avoid mixed unit input.|
|[Extended](https://github.com/ostat/gridfinity_extended_openscad/tree/94d5a3e2d39e0b90894c042a255fc487cfcc9197), gridfinity_basic_cup.scad and modules/gridfinity_constants.scad|Credits vector76/gridfinity_openscad; count that lineage once. Defaults 2 × 1 × 3, paired unit/mm controls, auto wall, normal lip excluded from height, configurable chambers, holders, custom grids. Adopt simple divisions and short presets. Defer bent separators and specialty holders.|
|[cq-gridfinity](https://github.com/michaelgale/cq-gridfinity/tree/d317286ec15dc52587fadbd4f4c1e13f9cd8a8b2), cqgridfinity/constants.py|Separate CadQuery implementation with tapered extrusions, parameterized boxes and plates, STEP and mesh workflows. Shares the original interface, differs in cutter allowances. Use as a cross-check.|
|[Perplexing Labs](https://gridfinity.perplexinglabs.com/), [live UI descriptor](https://gridfinity.perplexinglabs.com/ui/gridfinity-rebuilt/0) version list [1]|Browser options and preview, STL and selected STEP downloads, screw-together plates, vase parts and ordering. Explicitly points at Rebuilt; no independent geometry vote. No remote rendering or ordering here.|

The directory also lists multi-layer drawer planning with drag/drop and
print optimization. Keep one orthogonal plane, visible occupancy, named
snapshots and quantities. A one-product customizer alone does not specify
which copies a change affects. Make that choice explicit. Avoid automatic
packing, slicing, external services and procurement.

## Permission boundary

Thangs listings indicate license restrictions. Resolve actual file grants
and ancestry before sharing adaptations. [Rebuilt LICENSE](https://github.com/kennetek/gridfinity-rebuilt-openscad/blob/910e22d8607fd7f5f51ad5e5cbc5287a76810bfd/LICENSE)
and [cq LICENSE](https://github.com/michaelgale/cq-gridfinity/blob/d317286ec15dc52587fadbd4f4c1e13f9cd8a8b2/LICENSE)
are MIT (Hodson and Gale, 2023; preserve notices for substantial copies).
[Extended LICENSE](https://github.com/ostat/gridfinity_extended_openscad/blob/94d5a3e2d39e0b90894c042a255fc487cfcc9197/LICENSE)
is GPLv3; its §2 distinguishes output constituting a covered work. These
texts do not settle rights in independent models, embedded libraries or
manufactured items. No drawing license established. No imported upstream
code, models, artwork, screenshots or fixture distribution. Use original
Rust construction, factual dimensions, synthetic tests and descriptive
name only; no endorsement or trademark clearance. Keep even locally
generated geometry private. [OCCT and rack restrictions](../m1/distribution.md)
still apply to the combined application.
