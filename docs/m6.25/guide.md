# Editor and inspection

Open `/studio/?parts&new` from a private loopback build. Apply the first
rounded box (140mm × 130mm × 5mm R5). Name parameters with Add parameter:
foot 12.5mm, clearance 0.6mm, across 95mm, rows 90.8mm, offset 0mm,
inset 8mm, rail 30mm, extra 1mm. Select the stock, Subtract, New Cylinder,
Pattern this tool. Diameter `foot + 2 * clearance`, height `height + 2 * extra`,
XY `-across / 2`, `offset - rows / 2`, Z `-extra`, pitches `across`, `rows`.
Repeat on that output with Ø5mm, XY `inset - width / 2`, `-rail`, pitches
`width - 2 * inset`, `2 * rail`. Use 2×2 throughout. Change rows to
90.85mm, offset to 0.475mm, width to 150mm and height to 6mm.
Use Projects → New local project; wait for Saved locally. Download a
private backup and review Prepare after any accepted change.

The tree separates single-consumer literals, derived, shared/formula
inputs and unused values. It cannot infer intentional ownership. Use
the parameter to edit every consumer or select Local copy at a field.
Use Measure with two mesh points or Tool frames. Tool bases start 1 mm
below stock; construction axes describe the producer at that step.
Use Isolate for a single solid. Only the printable root is exported.
Preview valid drafts is opt-in. Escape cancels. Apply is the commit.

View · Quality → FPS shows CPU submissions separately in each canvas.
Orbit for a few seconds, open the badge for counters and Save metrics.
Compare Fast, Balanced, High, Classic, Studio, Matte and simulated ground
shadow. Legacy reset restores scale 1, single sample and classic. For
part mesh refinement toggle Fine display mesh separately. All view
preferences are session-only. Clipping is a visual world Z discard.

## Implementation

`views.rs` hosts Dioxus controls. Root and staged facades sample up to
121 timestamps; `Frame` adds CSS and actual pixels, samples and gesture.
The shaders use world normals rotated by the rigid instance, ambient,
key, fill, rim and a restrained highlight; hard splits stay intact.
`view-wgpu` owns MSAA capability and cached depth/colour targets. One
4× view at 2 MP costs roughly 64 MB for those targets before resolve,
driver overhead or the separate buffer cache. Drops release replaced
views. Staging uses core render types; three-d retains its shaders.

`part.rs` stages the same command against a cloned project/session.
`display-v1` extends the existing worker message dispatch; the JS bridge
loads bindgen, transfers bytes and frees the temporary job, with no export
handle. A dedicated scope-owned engine uses the existing single-flight
scheduler, 150 ms replacement debounce after initial startup and revision
checks. Old worker scripts reject the new kind. No saved format change.
Fine display rebuilds with manufacturing tessellation in that worker.
Apply, stock and downloads remain on the committed engine.
