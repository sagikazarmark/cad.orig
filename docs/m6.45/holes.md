# Surface cutter · preimplementation contract

The existing four arithmetic operators cannot express tangent of a changing
angle. A table of slopes would lose angle intent. A raw translated tool
also cannot enforce a blind floor after stock edits. Add one closed
`surface_hole` case to solid-part v1 following the M6.4 additive policy.
Opt in explicitly on creation; keep a compatible backup. No rewrite of old
sources, project version or worker envelope. Old Serde readers must fail
on the unknown variant. No conversion to a frozen taper.

Required fields: `thickness`, `diameter`, `clearance`, `overrun` (mm
parameter IDs), `bottom`, `radial` booleans, `end` = `"through"` or
`{"blind":{"depth":id}}`, `head` = `"plain"`,
`{"counterbore":{"mouth":id,"recess":id}}` or
`{"countersink":{"mouth":id,"angle":id}}`. All lengths are mm, included
angle in degrees. No unknown fields. Same Properties edit, parameter
commands, CLI replay, snapshot validator, signature and solid/pattern ports.
Insert tool + translation + optional pattern + difference in one batch.
Bind thickness to stock height explicitly. Translation Z locates stock
underside; X,Y locate centre. Caller must verify that stock actually
occupies the declared interval. This is an analytic reference, with no
face inference. Frame origin at entry, +Z outward, +X unchanged, include
side in frame identity so changing sides requires attachment repair.

Shaft D = nominal + clearance × (radial ? 2 : 1). Overrun E extends
outward; through exits extend E too. Blind stops at depth B from entry.
Recess R is surface depth or (mouth−D)/(2 tan(angle/2)). Revolve up
from the exit with head depth R+E and diameter mouth+2E tan(angle/2)
for a cone. Reflect about mid-stock for bottom entry. Plain cylinder
uses the same axial interval. Positive spans and effective dimensions
0.1–1000; nonnegative clearance, angle strictly 0–180°, head > shaft
by >0.02, leave ≥0.1 straight material depth and ≥0.1 blind floor.
Reach bounded by thickness + E + max radius. Validate including inactive
tools before kernel work. Refuse unavailable bindings and invalid edits
atomically. Use a single checked derivation for display and kernel.
