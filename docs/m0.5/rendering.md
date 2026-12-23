# M0.5 renderer: wgpu 26.0.1

> **Archived renderer.** Paths below are relative to `crates/view-wgpu` in a
> [historical checkout](../viewport.md#historical-checkouts). For the published
> renderer, use [Studio's current checks](../viewport.md#checking-an-update).

## Choosing a backend

`view-wgpu` defaults to `webgpu` for compatibility with the original B demo. Consumers
that select their own backend should disable default features on that dependency.
Build each browser bundle separately: Cargo unifies features within a build.

| Enabled features | Browser path |
|---|---|
| `webgpu` | `BROWSER_WEBGPU` only; report an error if unavailable |
| `webgl` | `GL` only; wgpu-core, Naga and the GLES HAL on a WebGL2 canvas |
| `webgpu,webgl` | Prefer WebGPU, then try WebGL2 on initialization failure before the canvas is claimed |

The [pinned instance API](https://docs.rs/wgpu/26.0.1/wgpu/struct.Instance.html#method.new)
commits to a backend at instance creation. A `navigator.gpu` property alone does
not establish that an adapter exists. The [upstream detection helper](https://docs.rs/wgpu/26.0.1/wgpu/util/fn.new_instance_with_webgpu_detection.html)
checks for an adapter. `Web::new` in `src/web.rs` requests the
actual adapter **and device** before asking for the WebGPU surface. Missing API,
null adapter, rejected device request or unavailable context can all leave the
canvas free for fallback. WebGL2 needs its own instance, a canvas surface
**first**, `compatible_surface: Some(...)` and `downlevel_webgl2_defaults()`
with adapter resolution limits. See the [HAL implementation](https://docs.rs/crate/wgpu-hal/26.0.6/source/src/gles/web.rs).
Both paths use the surface's default format and request no optional GPU features.

Diagnostics report `adapter.get_info().backend`, adapter description where
available, format, 2D size limit and any fallback reason. The [pinned WebGPU
backend](https://docs.rs/crate/wgpu/26.0.1/source/src/backend/webgpu.rs) supplies
an empty adapter name. When the browser supports
[getConfiguration](https://developer.mozilla.org/en-US/docs/Web/API/GPUCanvasContext/getConfiguration),
the renderer reads `device.adapterInfo` on the configured canvas, watches its
`lost` promise and registers a scoped `uncapturederror` listener. Privacy controls
can withhold adapter fields. Without `getConfiguration` this diagnostic and
device-level observation are unavailable. WebGL2 uses the HAL's renderer and
driver strings, `isContextLost()` and wgpu error reporting.

Each mounted canvas owns its own device, queue, pipeline, depth and GPU buffers.
CPU packets can be shared across canvases. `draw` skips zero sizes, rejects
oversized surfaces and reconfigures on resize. Lost/outdated surface acquisition
is retried once. Pipeline validation has an error scope; asynchronous device or
context failures surface on the next upload/draw. After a successful `getContext`,
changing backend or recovering a failed device requires remounting with a fresh
canvas. There is no background polling or transparent device reconstruction.
Drop destroys the device, releases the listener and unconfigures WebGPU or
requests `WEBGL_lose_context` where supported. The host owns asynchronous mount
guards, input and frame scheduling.

## Shared geometry and drawing

* Upload (`src/geometry.rs`) groups visible bodies by
  `Arc<Packet>` allocation in first-seen order. Identical deep copies count as
  different meshes. A weak reference prevents address reuse while GPU buffers
  are cached; source arrays can still be freed. A scene replacement that keeps
  a visible mesh reuses its buffers, rebuilding the instance stream. Hiding
  every copy drops that mesh from the cache.
* The packet's triangle order stays intact. A vertex shared across face keys
  gets one copy per additional key so the vertex shader can test exact u32 IDs
  without primitive IDs or storage buffers. Meshes already split at boundaries
  borrow the position, normal and index slices, adding one face key per vertex.
  `Body.part` supplies one part per instance; legacy `Packet.parts` is ignored.
  Instances support translation and RGB. A whole-part highlight applies to the
  picked occurrence only. Both selection modes require matching revision, part
  and instance; face mode also requires the face key.
* First upload bytes per unique visible mesh: `28 × vertices_after_splits +
  12 × triangles + 24 × line_segments`, plus `36 × visible_instances`.
  This includes lines even when initially disabled. `upload_scene` returns
  bytes passed to `Queue::write_buffer`, excluding staging overhead, driver
  storage and the view uniform. Large individual buffers are limited by the
  device; there is no chunking or out-of-memory recovery.
* The same WGSL (`src/mesh.wgsl`) and
  render pass (`src/lib.rs`) run on native and both web
  targets. Right-handed Z-up millimetres, clip depth 0..1; wgpu handles GL
  conversion. One indexed instanced solid draw per batch, vertex-normal lighting
  matching M0, then optionally one instanced line-list draw per nonempty line
  stream. Solid depth writes use `Depth24Plus` and a small positive polygon
  offset. Lines test depth without writing it. This is a one-sample, one-pixel
  overlay; close surfaces and grazing angles can show bias or aliasing artifacts.
  Use the supplied CAD segments when present. Otherwise `Packet::feature_edges`
  estimates boundaries and creases from triangles once at upload; its CPU
  cost and temporary map can be substantial. Smooth seams may be absent.
* A camera, selection or line toggle writes one 96-byte uniform on the next
  draw. It creates no renderer-owned shaded vector or replacement mesh buffers.
  This says nothing about internal allocations by wgpu, the browser or a driver.

## Checks

```sh
for f in webgpu webgl webgpu,webgl; do
  cargo clippy -p view-wgpu --target wasm32-unknown-unknown \
    --no-default-features --features "$f" --no-deps -- -D warnings
done
cargo clippy -p view-wgpu --features wgpu/vulkan --all-targets --no-deps -- -D warnings
cargo test --release -p view-wgpu --features wgpu/vulkan --lib -- \
  --include-ignored --test-threads=1 --nocapture
```

The two GPU tests are opt-in and require a working Vulkan loader and ICD.
The test source (`src/tests.rs`) uses a 256 × 256
`Rgba8Unorm` target, downlevel limits, GPU readback and separate CPU timings.
Browser screenshots, interactive timings and bundle comparisons belong to the
browser runs; a successful WASM compile alone cannot verify the selected backend.

## Renderer results

Rust 1.100.1, Linux x86-64, release, Vulkan loader 1.4.363.0 with
`VK_DRIVER_FILES=/run/opengl-driver/share/vulkan/icd.d/lvp_icd.x86_64.json`,
Mesa 26.3.1 llvmpipe **software** adapter. [All four tests passed; raw samples
and adapter](evidence/renderer.log). Native Clippy and the three WASM feature
sets passed with warnings denied in `view-wgpu`. `cargo tree -e normal`
showed `wgpu-core` and `wgpu-hal` (GLES) only in the two WebGL-enabled WASM
configurations.

The fixed wedge rendered 15,756 orange pixels for a selected face and 24,731
for the part. Enabling lines added 944 dark pixels. A stale revision or wrong
instance produced no highlight. In a separate top view with overlapping
instances sharing a mesh, the selected rear body contributed zero orange
pixels and the front one 16,748. Updating to that pair queued just 72 bytes
for two instances. Unit checks also cover hidden bodies, nonadjacent repeats,
shared vertices spanning multiple faces and supplied vs inferred lines.

Selection update CPU time in **µs**, median / nearest-rank p95:

| Synthetic workload | M0 shading + write | Uniform update | M0 shaded vector capacity and write, bytes each | Initial indexed upload incl. lines, bytes |
|---|---:|---:|---:|---:|
| 12 triangles | 1.207 / 3.226 | 0.601 / 1.663 | 864 | 1,140 |
| 101,568 triangles | 2,506.838 / 2,734.541 | 6.978 / 17.172 | 7,312,896 | 9,344,292 |

`Packet::fixed()` and its **flattened** `stress()` repeat exercise a single
mesh. The initial upload grew here because these small faces have few shared
vertices and many line segments. Reusing the original wedge as 8,464 instances
would take 305,808 bytes by the formula above. The latter is a calculation.

For each workload we alternated M0-first and uniform-first, selecting and
clearing a face, discarding four warm-up pairs then recording 30 pairs.
M0 reconstructs `Packet::shaded`, allocates a vertex buffer and queues its
write. The new path packs and writes the full 96-byte camera/selection uniform
to an existing buffer. M0's separate camera uniform is excluded. We measured
the shaded vector's capacity and write size; the replacement uses a stack value.
Queue submit and wait after each update are outside the timer, as are picking,
scene setup, edge inference and draw. The stress uniform series shows order
effects after large writes. These are CPU call costs on a shared machine;
browser latency, GPU execution and total process memory need separate measurements.

On [NVIDIA RTX 3060 Vulkan 595.112.07](evidence/renderer-rtx.log) the same
four tests passed with the loader on the library search path. The first run
without it found no active backend. For 101,568 triangles shading and
replacement took 2,075.061 / 2,171.883 µs; uniform update 8.551 / 11.281 µs.
The 12-triangle case was 5.410 / 6.752 versus 4.223 / 8.647 µs. The benefit
is avoiding linear selection work as geometry grows. A small isolated write
can have higher tail latency.

## Visualization choices

The default inspection view is shaded with a separate depth-tested line pass.
Use shaded alone for dense patterns. Compare [the same pick with edges](evidence/live-selected.png)
and [without](evidence/live-shaded.png). Tessellated CAD curves preserve rounds
and seams that a crease threshold misses. Triangle wireframe exposes internal
diagonals, useful for debugging a mesh but distracting for dimension inspection.
Polygon line mode also needs optional backend features. Barycentric wireframe
would require corner attributes or expansion and a mask to suppress diagonals.
Screen-space depth/normal outlines can detect silhouettes with consistent
pixel width but require additional attachments, thresholds and postprocessing;
they cannot recover coplanar semantic edges. Explicit thin segments keep both
web backends on the same baseline. Thick line quads, MSAA, hidden/dashed
edges, transparency, exact hidden-line removal and drawing-grade dimensions
were not evaluated. This is a visual aid; STEP and independent section
checks remain the geometric authority.
