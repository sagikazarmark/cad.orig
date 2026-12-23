# Dioxus Viewport

Orbit, inspect and position indexed triangles in Dioxus Web. The scene and
renderer also work independently. This is a local development workspace;
the package names are provisional.

| Crate | Use it for |
| --- | --- |
| [dioxus-viewport](crates/dioxus-viewport) | Web canvas, gestures, linked views, axes, markers and transform handles |
| [dioxus-viewport-core](crates/dioxus-viewport-core) | Rigid instances, cameras and accelerated ray picking on native and wasm32 |
| [dioxus-viewport-wgpu](crates/dioxus-viewport-wgpu) | Cached wgpu 26.0.1 drawing into a supplied target, or a browser surface |
| [dioxus-viewport-three-d](crates/dioxus-viewport-three-d) | Unpublished, experimental WebGL2 renderer using three-d 0.19.0 |

## Quick start

For the kernel-free **Compare** scene run `just demo-build` in this
workspace and serve `demo/dist/public` on loopback. The wgpu demo links
two cameras. Compare Classic to light, scale or AA alone, then High and
Key shadows. Reset cameras restores the same pose. The readouts are CPU
submission time, pixels, samples and estimated target memory per view.
`CROPS=path node tests/browser.mjs` captures pairs using the installed
Playwright dependencies. The three-d backend keeps its existing shaders.

The host sets `Appearance.views` to the number of simultaneous canvases
sharing `budget_mib`. Count auxiliary views. Leave `lights` unset for
classic rendering. Other presets light interpolated normals per fragment.
`directional` requires fragment lights and an unclipped model; it uses
a separate depth pass and consumes 4 MiB per active view. Clip, lighting
and resolution are presentation settings. They never alter scene packets.

In a new Web app next to this directory, copy `rust-toolchain.toml` to
the app, install the pinned CLIs in [CONTRIBUTING](CONTRIBUTING.md)
and add:

```toml
[dependencies]
dioxus = { version = "=0.7.10", default-features = false, features = ["minimal", "web"] }
dioxus-viewport = { path = "../dioxus-viewport/crates/dioxus-viewport" }
```

Use the [complete triangle example](crates/dioxus-viewport/examples/triangle.rs)
as `src/main.rs` and run `dx serve --platform web`. The viewport fills its
parent. Set a height explicitly, including on grid or flex ancestors that
would otherwise collapse.

```rust
use dioxus::prelude::*;
use dioxus_viewport::prelude::*;

fn app() -> Element {
    let geometry = use_hook(|| {
        let mesh = Mesh::indexed(
            vec![[0.,0.,0.], [3.,0.,0.], [1.,2.,0.]],
            vec![[0,1,2]],
            vec![[0.,0.,1.]; 3],
        ).expect("valid triangle");
        Geometry::from(Scene::try_single(mesh).expect("valid scene"))
    });
    rsx! { div { style: "height: 80vh", Viewport { mesh: geometry } } }
}
```

For dynamic input, present errors from both constructors and keep the last
valid scene. Use counterclockwise winding, unit normals, Z up, right-handed
coordinates and millimetres. The prelude's `Mesh` is `dioxus_viewport_core::Packet`.
`indexed` assigns face IDs from zero in triangle order. `Mesh::new` takes
explicit revision and face IDs, so several triangles can highlight together.
Set `mesh.edges = mesh.feature_edges()` before sharing to show boundaries
and sharp creases. Enable `stl` for `Mesh::binary_stl`.

## Interaction

- Drag to orbit, Shift-drag to pan, wheel to zoom, click a face to select
  and click empty space to clear. Omit `camera` and `selection` for local
  state. Supply `Signal<Pose>` and `Signal<Option<Hit>>` for controlled
  state. Share either signal across views. `Pose::fit` preserves orientation;
  `Pose::oriented` resets to a preset. Choose `Projection::Perspective` or
  the default orthographic view.
- To link navigation, pass copies of the same camera signal within one
  Dioxus app. Ready views with work queued for that camera submit in one
  animation callback before the host receives their frame reports. Read
  `Frame.pose` for the submitted pose: a callback can already have changed
  the camera signal for the next refresh. Hidden, failed and locked views
  can have different states.
- Focus the canvas with Tab. Arrow keys orbit, Shift and arrows pan,
  plus/minus zoom, F fits and Home restores the initial orientation.
  Two touch contacts pan and pinch. Escape cancels a handle. Set a distinct
  `label` per view. Set `wheel_zoom: false` to leave wheel handling to a
  scrolling page. Control/Meta wheel remains available for browser zoom.
- `OrientationCube { camera }` uses a fixed reference diagram and a
  keyboard selector with all 26 directions. The three front-facing polygons
  are clickable. `grid: Plane::XY` draws through the world origin. XZ and YZ
  are also available. Spacing refers to the plane at camera-centre scale;
  expect foreshortening. Host labels and lines overlay the solids.
- Supply `dimensions: Vec<Dimension>` in world coordinates. `estimate`
  labels the distance between two mesh hits as approximate. Only editable
  labels with `ondimension` accept clicks, forwarding the host's ID. Use
  unique, stable IDs. Allocate a new ID when an edit target changes or
  remount the viewport when replacing a model that reuses IDs. Validate
  the model revision before editing. Subscribe to `onhover` only if needed:
  it performs synchronous picking. Pointer capture, an unusable pick or a
  change in display scale can report `None`. In a linked host, clear only
  the readout from that source. Clear hover and anchors on replacement.
- For isolation build a separate scene of the retained bodies. Optional
  `ghost` draws up to 4096 explicit feature edges from visible context
  bodies as a dashed x-ray overlay. It cannot affect bounds, picking, depth,
  shadows, the model or exports. Section clipping suppresses context and
  annotations, including passive markers. Transform handles remain available.
  Keep a separate authoritative scene for export and undo.
- Build `Body::new(shared_arc, InstanceId(i), PartId(p))` for each copy.
  IDs are unsigned integers; instances must be unique. Keep mesh revision,
  part and face keys meaningful within a selection lifetime and clear
  selection on replacement. Visibility and RGB are per instance. Apply the
  three local rotation columns first, then translate in world mm.
  `Scene::reposition` takes absolute poses in body order including hidden
  instances. It shares mesh data and triangle indexes. Exact rotated
  bounds scan vertices; untranslated local bounds are cached.
- `Geometry` compares `Rc<Scene>` identity. Reuse it across renders. Rebuild
  only for a new immutable scene. Camera and selection changes redraw
  without uploading geometry. Keep the same `Arc` for repeated meshes.
- Pass `Gizmo` and `onmanipulate` together. Save the original on `Begin`,
  set `locked` on every linked canvas, apply each `Move` total to that
  original, commit once on `End`, restore on `Cancel`, then unlock. Deltas
  use world mm or right-handed degrees about the indicated starting axis;
  snap rounds to 1 mm or 15°. Orthonormal axes are world directions.
  Escape, resize, blur and lost capture can cancel. Nearly end-on handles
  disappear; orbit or provide numeric controls. `Marker` uses the same
  coordinates without intercepting input. See [the demo](demo/src/main.rs).
  Finish the callback before starting another gesture. A blur during
  `Begin` or a captured `Move` releases capture immediately and delivers
  `Cancel` after the callback returns. New presses during manipulation
  delivery are ignored across the app. A final `Move` generated by release
  is part of the `End` sequence. Avoid recursively dispatching an event to
  its own listener.

## Platforms and diagnostics

The Web component requires HTTPS or localhost for WebGPU. Default features
try WebGPU first, then WebGL2 if adapter/device acquisition fails. With
`default-features = false`, choose `webgpu` or `webgl`. No backend on
wasm32 is an explicit build error. Each canvas owns its surface and cache;
idle WebGPU errors and WebGL loss disable input, cancel pending edits and
show an alert. `onerror` also reports the failure. Retry creates a fresh
canvas; reduced retry requests half scale with MSAA and shadows disabled.
A remount clears this override. For diagnostics only, `onready` reports backend
information, `onframe` reports CPU submission times and counters, and
`uncached` disables cross-scene retention for a mount. Submission does
not measure presentation.

Native applications can host the [pipeline](crates/dioxus-viewport-wgpu/README.md)
directly. There is no Dioxus Native or Desktop component in this workspace.
No CSS toolkit, JavaScript package, worker or network service is required
by the component.

### Experimental WebGL2 alternative

`just demo-three-d` selects the demo-only `reference-host` manifest.
It compiles the same interaction sources with an experimental renderer.
The three release crates have no dependency or feature for this experiment.
The [reference renderer](crates/dioxus-viewport-three-d) trades instancing
and inactive mesh caching for a simpler WebGL2 implementation.

Run `just browser-three-d` to build and test the alternative, or `just compare`
to measure both WebGL2 paths with identical demo inputs. See the
[comparison and methodology](COMPARISON.md). The reference bundle
is in `demo/target/three-d/public`; `demo/dist/public` stays on wgpu.

## Development

From the workspace root, run `devenv shell` to load the
[pinned development environment](devenv.nix). On Linux it includes
Chromium for browser checks. See [Contributing](CONTRIBUTING.md) for
other platforms and manual setup.

```sh
just --list
just check
just demo-build
python3 -m http.server 8080 --bind 127.0.0.1 --directory demo/dist/public
```

Open <http://127.0.0.1:8080/>. The sample and local binary STLs (4 MiB
maximum) are shown twice in three linked views. Imports stay in the tab.
`demo/` has its own lockfile. Serve the production bundle at the origin
root with `application/wasm` for `.wasm`. The inert Cloudflare Workers
static-assets configuration has no route or account. Publishing, preview
uploads and deployment are outside normal verification.

## License

Original code is offered under either [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE) at your option. Confirm the
[release checklist](CONTRIBUTING.md) before distribution.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without additional terms or conditions.
# Display options

The optional `appearance` property of `Viewport` keeps classic defaults.
On the wgpu path, set `Appearance { lights: Some([0.35,0.55,0.22,0.19]),
msaa:true, ..Default::default() }` for adjustable ambient, key, fill and
rim lighting with a 4× request. The demo has a Studio lighting switch.
`scale` multiplies DPR (0.5–1.5, 4096 per side, 4 MP normally or
6 MP with an AA request, subject to the device and shared budget).
`Frame` reports CSS and backing dimensions, actual samples, and active
gesture state. Use `Pacing::submit` once per submitted frame per surface;
reset on visibility change. The optional projected ground silhouette is
simulated. `clip_z` visually discards fragments above a world height and
disables picking. `inspection_only` independently disables picks. The
experimental three-d backend retains its own shaders and sample behavior;
only backing resolution and interaction guards are shared.
