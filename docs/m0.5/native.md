# M0.5-09 · Dioxus Native

## Run

From the workspace root with the native OCCT prerequisites, system fonts and
a working Vulkan/X11 stack:

```sh
scripts/verified.sh cargo run --locked --release -p native
```

For automated input **instead of launching the interactive window**, install
`xvfb-run`, Xvfb, xauth, xdotool, ImageMagick 7 (`magick` and `import`) and
Python 3. Set `VK_DRIVER_FILES` to the desired Vulkan ICD manifest, for example
`/run/opengl-driver/share/vulkan/icd.d/lvp_icd.x86_64.json` on the test host.

```sh
python3 scripts/native.py
NATIVE_SCALE=1.5 NATIVE_OUT=out/native-scale python3 scripts/native.py
```

The script removes inherited display variables, starts a private Xvfb, finds
the test window by process ID and captures only that window. `NATIVE_BIN`
overrides `target/release/native`; `NATIVE_OUT` overrides `out/native-test`.
Use an internally consistent X11/xkbcommon/Wayland/loader installation. This
host needed the matching Nix library profile on `LD_LIBRARY_PATH`.

## Integration boundary

* One Dioxus `VirtualDom`, `DioxusDocument` and `DioxusNativeWindowRenderer`.
  Two `use_wgpu` hooks register independent custom paint sources for two
  clipped, grid-sized canvases in the same window. No fixture files or WebView.
  `model::generate` runs locally at launch, **Switch gauge** and **Change gap**
  (0.30 ↔ 0.60 mm). Only the resulting packet enters `Scene::single`. Both
  views share this scene, its index and one revision-local `Hit`. A successful
  change clears selection and preserves both cameras; a generation error
  leaves the last scene visible. Generation is synchronous on the UI thread;
  larger workloads would need a native job queue.
* Each view has its own `Pose`, projection, `view_wgpu::Pipeline`, depth
  attachment, mesh upload and Vello-registered color texture. Both use the
  host's wgpu device and queue. `upload_scene` runs once per revision per
  source. Input, style changes and resize only call `draw` for changed views.
  A repeated composition returns the existing texture. Resize unregisters
  the old texture through `CustomPaintCtx`; suspend drops local GPU state;
  resume rebuilds it. `use_wgpu` unregisters sources on hook cleanup. The
  sources are mounted for the lifetime of the window. Removing arbitrary
  canvases mid-session needs a separate texture lifetime test: `suspend`
  has no `CustomPaintCtx` for explicit unregister.
* In [dioxus-native-dom 0.7.10 events.rs](https://docs.rs/crate/dioxus-native-dom/0.7.10/source/src/events.rs),
  `element_coordinates`, pointer and wheel conversion are unimplemented.
  [blitz-shell 0.2.3 window.rs](https://docs.rs/crate/blitz-shell/0.2.3/source/src/window.rs)
  scrolls the document on wheel. `host.rs` uses the public `BlitzApplication`
  and winit `ApplicationHandler` to route canvas input before default handling.
  Toolbar clicks still go through Dioxus. This narrow host does not install
  the full `launch_cfg` navigation, history, asset or hot-reload providers.
* Pointer positions in physical pixels are divided by viewport scale, offset
  for document scroll, then hit-tested in the resolved Blitz tree. The canvas
  has no padding or border; local x/y divided by its layout width/height
  give normalized top-left coordinates for `Scene::pick`. Press fixes the
  active panel even if an orbit or Shift-pan crosses the divider. Cursor exit,
  focus loss, scale change or resize cancels the gesture. Wheel zoom uses the
  hovered panel. **Fit both** preserves orientation and **Reset views** restores
  perspective/isometric and orthographic/top.
* `View::redraw` schedules another frame whenever a visible document animates;
  Blitz treats sourced canvases as animated. The host resolves and paints
  once per winit redraw via `blitz_paint::paint_scene` and anyrender. This
  avoids the unconditional follow-up for this static UI. CSS animations
  would need their own scheduling. F2 prints elapsed milliseconds, custom
  paint callbacks and CAD draws summed over both views.

## Measured result

Passed on Linux x86-64, Rust 1.100.1 release, Dioxus Native 0.7.10,
anyrender_vello 0.6.2 and wgpu 26.0.1. Both adapters reported Vulkan
**software** rendering (Mesa 26.3.1 llvmpipe, LLVM 21.1.8). No hardware
performance conclusion. Two separate Xvfb processes ran at forced X11
scales [1](evidence/native.log) and [1.5](evidence/native-scale.log).

* The [orthographic pick](evidence/native-picked.png) at logical (710,248)
  mapped to (0.4978,0.2451) at both scales and hit the upper strip at
  (−0.447,105.000,5.000) mm. At 1×, 4,580 perspective and 10,901 top
  pixels matched the highlight. Clearing restored both original view images.
  Clicking an interior highlighted pixel in the perspective image after
  clearing reproduced the same two highlighted images.
* Image comparisons checked that orbit only changed the left panel, then
  [Shift-pan and wheel](evidence/native-zoom.png) only changed the right.
  Fit reverted pan/zoom, reset reverted orbit, and toggling edges changed
  both panels. A synthetic X11 wheel click delivered two −100 deltas here.
* Resizing 960×660 → 1120×740 logical pixels replaced both 450×408 textures
  with 530×488 textures at 1×; at [1.5×](evidence/native-scale.png),
  675×612 → 795×732. The same strip remained pickable. Switching to
  NUC8 cleared the hit. [Changing gap](evidence/native-edited.png)
  widened the gauge from 125.6 to 126.2 mm. Three revisions × two sources
  = six mesh uploads of 81,380 bytes each. Each revision had 1,744 triangles.
* After initial exposure, F2 counters stayed at four paint callbacks and
  two CAD draws over 2,023 ms (1×) and 2,020 ms (1.5×). These count
  callbacks and CAD submissions, not CPU utilization. The interaction
  harness uses fixed toolbar coordinates and exact pixels on this stack.
* `cargo test --locked --release -p native` passed the live regeneration
  test; `cargo fmt -p native --check` and release Clippy with `--all-targets
  -- -D warnings` passed. Builds used an isolated target copied from the
  warm workspace. No Wayland, macOS/Metal, Windows, OS-level
  pointer capture, live monitor migration, suspend/resume or device-loss
  test. The script terminates the child after the last assertion.

### Hardware follow-up

The same harness passed at 1× under Xvfb on **NVIDIA GeForce RTX 3060**,
Vulkan driver 595.112.07. [Trace](evidence/native-rtx.log) ·
[shared selection](evidence/native-rtx.png). Both sources reported the discrete
GPU. Four paints and two draws remained unchanged from 1,151 to 3,166 ms.
This tests GPU execution under a virtual display. It excludes scanout,
physical input latency and multi-monitor behavior. An initial run lacked
libX11; a partial set of runtime libraries then drew the views but missed
the fixed-coordinate Fit check. The complete matching Nix graphical profile
with fontconfig plus Vulkan loader 1.4.363.0 passed unchanged assertions.
