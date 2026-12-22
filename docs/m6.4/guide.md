# Modeling walkthrough

Work in a disposable session. Run `devenv shell -- just studio-build` in an
isolated checkout with the documented pinned worker environment. Serve
`dist` on loopback and open `/studio/?parts&new`. Keep private projects
and geometry on the owner machine.

## Slotted adapter

Build the [round plate](../m6.25/guide.md) through the 150×130×6 edit.
Select the first subtraction (stock with the four large holes). Subtract
again, choose **New Obround + placement**, check Pattern this tool. Use
width `5mm`, length `12mm`, height `height + 2 * extra`. Set X to
`inset - width / 2`, Y to `-rail`, Z to `-extra`, pitches to
`width - 2 * inset` and `2 * rail`, and both counts to 2. Apply.

This makes a branch with the original round attachment cut still in
history. Undo returns to it. Redo restores the slots. Confirm the
output marker, inspect the tool axes, then check the full export.
Open Prepare and review any previous plan before arranging and saving.
The [snapshot procedure](../m6.3/guide.md) works on either branch.
The slot and round-tool keys differ. Detach first when changing a
referenced tool. Centre position alone is insufficient for rebinding.

## Recesses and reflection

* Start with a box 40 × 30 × 6. Subtract a Stepped or Tapered tool,
  Ø4 shaft, Ø8 head, height `height + 2mm`, recess `3mm`, Z `-1mm`.
  The transition starts at Z=4. The step reaches Ø8 there. A taper
  reaches only Ø6⅔ at the stock top because the remaining millimetre
  is above stock. The input specifies axial depth and end diameters.
* For two linked slots, make a 48 × 32 × 6 box. Add an Obround
  5 × 12 × 8 without publishing it, then Translate by (9,−5,−1).
  Mirror this translation with X normal and 1 mm offset. Select the
  stock, Subtract, select the translation and Add cutter for the mirror.
  Edit the source translation to X=11. The other X should become −9.
  Reflecting the result replaces its local X with the opposite reflected
  vector to restore right-handed construction axes.

## Operation research and boundaries

The pinned Cadrum 0.9.3 inherent API supplies line/three-point arc,
extrusion, revolution, cone, mirror and loft. Four tangent segments
(two arcs) close the capsule. A single closed XZ profile revolved by
2π produces connected coaxial sections and avoids an intermediate
union on a coincident shoulder. Mirror uses OCCT plane reflection on a
solid; no reflected rigid pose enters the scene or attachment solver.
The operation graph counts it as a transform, bounds reach by the old
reach plus twice the absolute plane offset, and only accepts a solid
input. Primitive and expression limits are checked before evaluation.

These are narrow analytic cases. Arbitrary sketches need loop, winding,
self-intersection, coplanarity and constraint semantics. Loft requires
section correspondence. Fillets, shell and face-attached sketches need
stable topology and repair policies; the [cap ID observation](../m6.25/upstream/issues.md)
remains relevant. None of those operations is enabled. No edits to
upstream packages, dependency switches, or automatic tolerance changes.
