# Reusing the viewport

> **M0.5 example.** For the published component's version, imports and feature
> settings, see [Studio's current integration](../viewport.md).

The [component](https://docs.rs/dioxus-viewport/0.1.0/dioxus_viewport/) uses Dioxus Web
0.7.10. Give its parent a definite height. The simplest caller needs a
valid scene and no CAD engine:

```rust
use dioxus::prelude::*;
use dioxus_viewport::{Geometry, Hit, Orientation, Pose, Scene, Viewport};
use preview::Packet;

#[component]
fn Inspector() -> Element {
    let mesh = use_signal(|| Geometry::from(Scene::single(Packet::fixed())));
    let selected = use_signal(|| None::<Hit>);
    let mut camera = use_signal(|| Pose::oriented(Orientation::Front));
    rsx! {
        button { onclick: move |_| camera.write().fit(), "Fit" }
        div { style: "height:360px",
            Viewport { mesh: mesh(), camera, selection: selected, show_edges: true }
        }
        div { style: "height:240px",
            Viewport { mesh: mesh(), orientation: Orientation::Top, selection: selected }
        }
    }
}
```

`dioxus-viewport` defaults to both web backend features. Use
`default-features = false` and forward `webgpu` or `webgl` to constrain
it as in [lab](../../crates/lab/Cargo.toml). The complete running examples
are [here](../../crates/lab/src/main.rs). See [launch instructions](../../README.md).

## API and update rules

* `mesh: Geometry` is required. Build once when the model changes, typically
  in `use_memo`. A fresh wrapper around a freshly constructed scene on every
  render would repeatedly build an index and trigger uploads. Clone the
  wrapper to share the scene. The CAD hook updates its preview signal only
  when it accepts a new packet. For local files, the latest read wins.
* Omit `camera` and `selection` for component-local state. Pass a writable
  signal to control either one; use the **same** signal to link views.
  Controlled state lives in its owner's scope. `orientation` initializes
  an uncontrolled camera (default isometric). Set a `Pose` to reset or
  change orientation, or call `fit()` to preserve angles. `projection`
  defaults to orthographic. Perspective uses the same scene and selection.
* `show_axes` defaults on; `show_edges` and `whole_part` default off. The
  lab enables edges for CAD. The SVG triad follows projected directions
  without intercepting input. `onready` receives the actual backend string,
  `onselect` receives the pick or background clear, `onframe` reports CPU
  submission time, upload bytes and time, pick time, pose and selection.
  Watch the signal for programmatic changes and invalidation. The lab emits
  small DOM data attributes for automation. No DOM IDs identify a viewport.
* `Hit` belongs to the revision of the picked mesh. Clear selection or
  advance revisions on semantic replacement; matching revision, instance
  and part alone cannot prove that a face still exists. Do not share a
  selection signal between unrelated scenes. The lab's unlink switch
  reconnects the front and top to their own signals; the side readout
  follows the first panel.

## Platform boundary

`onmounted` obtains the actual canvas via `WebEventExt`. Dioxus owns the
event handler task; component-scoped signals own the renderer, frame handle
and listeners. `onresize` and a rearmed resolution media query invalidate
size. The backing dimensions round CSS bounds × current DPR; skip zero area.
Pointer capture keeps a drag attached to its starting canvas. Primary drag
orbits, Shift or secondary drag pans, wheel zooms and a release after less
than four CSS pixels of motion picks. A miss clears. Coordinates are CSS
offsets divided by current CSS dimensions. DPR scales the framebuffer only.
This tests mouse input; pinch, keyboard navigation and pen-specific behaviors
are outside the sample.

`use_effect` observes pose, selection, size and reactive props. The latest
draw inputs replace any pending inputs; the scheduled animation frame stays
in place. A previous implementation canceled the callback before every
pointer move and could record **zero** frames during a continuous drag.
The benchmark now fails on zero intervals. Drawing stops when inputs stop.
`gloo-render` cancels on drop; `gloo-events` detaches the resolution and
context listeners. `Web` releases the device and context. There is no global
animation loop. A draw error is visible in the affected component; remount
it with a fresh canvas. `onframe` is telemetry; changing reactive drawing
inputs there can accidentally create a continuous loop.

The browser-specific event conversion, GL loss and WebGPU configuration
inspection use web-sys/js-sys behind the host boundary. The only authored
JavaScript for these routes is the [module entry](../../web/lab.html)
and [worker bootstrap](../../web/engine-worker.js). Bindgen and Dioxus
also generate glue. Test instrumentation is outside application code.
The [Native host](native.md) reuses the geometry and drawing APIs with
different mounting, event and texture APIs.

## Evidence

The [software Chromium checks](evidence/browser.json) and
[extended NVIDIA suite](evidence/browser-rtx.json) exercise actual drawing,
selection and clearing, projection and named views, DPR 1→1.5, pan/zoom,
local binary STL, missing API and null adapter, three simultaneous cameras,
shared/unlinked selection, visibility, replacement, twenty top-view remounts
and one second of idle frame equality. [Three views](evidence/multi.png) ·
[forced GL](evidence/webgl-gl.png) · [forced WebGPU](evidence/webgpu.png).
The fault harness [lost a real GL context](evidence/recovery.log);
the main suite destroyed the configured WebGPU device and triggered a
draw. Both preserved CAD export and recovered on remount. These checks do
not measure retained GPU allocations or prove leak freedom.
