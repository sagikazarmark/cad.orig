# Assembly viewport

`dioxus-viewport` renders each `Viewport` on its own canvas. The optional SVG
overlay shares the camera matrix from that canvas's submitted frame. The
component has no document, history, worker or kernel dependency.

## Host contract

| Prop | Meaning |
|---|---|
| `gizmo: Option<Gizmo>` | `origin: [f64; 3]` in world mm; `axes: [[f64; 3]; 3]` are the right-handed unit X, Y, Z directions in world space. Pass the identity basis for world mode or the occurrence's rotation columns for local mode. `snap: bool` rounds totals to 1 mm or 15°. |
| `markers: Vec<Marker>` | Defaults to empty. Same `origin` and `axes` convention, plus `label: String`. Passive frames and labels allow pointer events through to the scene. |
| `onmanipulate: Option<EventHandler<Manipulation>>` | One event stream for a primary pointer. Supply a handler with the gizmo. The host provides keyboard-accessible numeric placement controls. |
| `locked: bool` | Defaults to false. Set true on **every linked view** on `Begin`, before replacing geometry, and keep it true until `End` or `Cancel`. |

1. `Begin`: save the accepted revision, scene and starting poses; block export.
2. `Move { axis, rotation, delta }`: `axis` indexes the starting basis (0–2).
   `delta` is the signed **total since Begin**, in mm for translation or
   right-handed degrees for rotation. Apply it to the saved pose and resolve
   descendants. Update the geometry and gizmo together. The viewport retains
   the original pointer mapping even as local axes and origin move.
3. `End`: the release coordinate produces a final `Move` first if its total
   changed. A click may produce no move. Validate the revision and commit
   changed placement once. `Cancel`: discard the trial. Unlock all views.

Each mount keeps its last unlocked bounds, camera pose and projection. While
locked, `Pose::frame` uses those bounds and the current backing-buffer aspect
ratio; `Frame.bounds` still reports the moving geometry's bounds. Camera
navigation, picking and new gestures are suspended. Only the initiating
pointer continues manipulating. Keep the three mounts alive with the same
starting scene: a newly mounted view can only use its first inputs. Large
moves may leave the frozen frustum. Unlocking resumes normal scene fitting.
Each surface submits the latest pending inputs once per animation frame.

## Handles and limits

Drag the coloured X/Y/Z tips or outer shafts to translate. Drag the hollow
grips or ring strokes to rotate. The six grip circles expose `data-handle`
values `tx`, `ty`, `tz`, `rx`, `ry`, `rz`; their centres are pointer targets.
The isometric world view shows all six. Projected axes use fixed CSS lengths;
rings sample circles in the two other basis directions. Pointer displacements
are projected onto the axis and corrected for perspective. Rotation inverts
the projected plane and counts crossings of the ±180° boundary. Each pair of
successive angular samples is assumed to be less than 180° apart.

The viewport omits nearly end-on axes and nearly edge-on rings (projected
length or area below 18% of the face-on scale) and shows an orbit hint.
Orbit or use numeric fields for these directions, overlapping grips and
off-screen origins. Samples within 3 CSS pixels of the ring centre or too
close to a perspective singularity retain the previous value. There is no
plane-drag handle.

The persistent canvas captures the pointer, including outside its rectangle.
Escape, pointer cancellation, lost capture, window blur, unmount and a change
to the active canvas's CSS dimensions cancel the gesture. A resize redraws
using the new dimensions. Device-pixel-ratio changes update the drawing
buffer through the resolution media query; SVG and pointer coordinates stay
in CSS pixels.

## Local scene updates

`preview::Scene::reposition(&self, poses: &[([[f32; 3]; 3], [f32; 3])])`
returns `Result<Scene, String>`. Provide one absolute `(rotation_columns,
translation_mm)` pair per `bodies()` entry, including hidden entries. Convert
to `f32` at this boundary. Count, rigid transform and extent checks reject
bad input without changing the source scene. The result shares packet and
triangle-index allocations, preserves IDs and draw order, and rebuilds
world bounds and the instance BVH. Exact rotated extrema still require
scanning rotated vertices. The normal renderer reuses resident mesh buffers;
the diagnostic uncached mode deliberately bypasses that reuse.

## Checks

```sh
devenv shell -- cargo test --release --locked -p preview -p dioxus-viewport
devenv shell -- cargo check --release --locked --target wasm32-unknown-unknown -p dioxus-viewport
devenv shell -- cargo clippy --release --locked --target wasm32-unknown-unknown -p dioxus-viewport -- -D warnings
```

Without the private STL fixtures, run `cargo test --release --locked -p
preview --test geometry` and the `dioxus-viewport` tests separately. Native
tests cover projection, local bases, signed snap, multiple turns, singular
directions, independent camera locks, index sharing and transformed picking.
Browser capture, actual uploads and worker counts require the Studio replay.
