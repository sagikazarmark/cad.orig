# Retaining preview geometry

## Measurement interface

Open `/studio/?model=assembly&multi&debug` and read each
`JSON.parse(section.dataset.frame)` after all three report the accepted
revision. Add `&uncached` to force fresh GPU geometry on
every scene upload, preserving the camera/selection fast path. Rebuild both
worker and UI together for the new scene protocol.

* `revision`, `bounds` (two XYZ arrays, visible scene in mm), `uncached`.
* `frame` and `total` (since this viewport mounted) each contain `geometry`,
  `instances` and `uniforms` objects with `bytes`, `allocations` and `uploads`,
  plus `hits`, `misses` and `evictions` for immutable meshes.
* `residentBytes` and `entries` count live immutable GPU buffer payload and
  unique resident meshes, including retained inactive entries. `inactiveBytes`
  is the inactive subset; `inactivePacketBytes` counts the CPU vector and
  string capacities referenced by those inactive entries.

Subtract cumulative counters between accepted revisions. Additional draws
can overwrite the last frame. Existing `uploaded` and `totalBytes` continue
to sum geometry and instance writes only. The new counters count requested
buffer payload and queue writes, excluding depth textures, driver overhead,
staging and commands in flight. Submission time ends on the CPU.

## M2 control

The [first archived assembly run](../m2/evidence/assembly/assembly.json)
and both final M2 runs show **48,816 bytes per viewport** on each of the
19 observable successive differences in `placements[].uploadTotals`
(146,448 bytes across three). The 20 placements per run (revisions 15–34)
built zero solids. No pre-edit counter is available for revision 15.
The old counter combines geometry and instances. With four occurrences
and 36-byte M2 instance records this implies 48,672 immutable bytes per
view per edit. The historical final runs measured Apply to last submission:

| Backend | n | Median | Nearest-rank p95 |
|---|---:|---:|---:|
| [RTX 3060 WebGL2](../m2/evidence/assembly/final-webgl.json) | 20 | 47.7 ms | 80.4 ms |
| [SwiftShader WebGPU](../m2/evidence/assembly/final-webgpu.json) | 20 | 52.2 ms | 60.9 ms |

## What survives a revision

M2's worker cached the local tessellation. But `Job::generate_cached`
copied and rotated a mesh per orientation, created new revision-stamped
packets and serialized a whole scene. `Scene::decode` made fresh `Arc`s.
The old renderer compared addresses only with the previous visible batches.
This worked when the UI reused a packet for an exploded view and missed
on every worker round trip.

* [cad-kit](../../crates/cad-kit/src/lib.rs) now creates one local packet
  per definition. Each occurrence carries the rotation derived from the
  existing XYZ pose, translation, RGB, part and instance IDs. The internal
  `CADSC` v2 message adds the rotation and effective linear, angular and
  relative tessellation settings. [Preview](../../crates/preview/src/scene.rs)
  still reads v1 as pre-rotated geometry with no settings. Standalone packet,
  design and export formats are unchanged. Manufacturing continues to use
  exact solids and independent tessellation. Scene transfers, validation and
  CPU index construction still occur on each accepted worker revision.
* [The renderer](../../crates/view-wgpu/src/geometry.rs) groups visible
  instances by local content, including independent copies. It compares
  effective settings first. Live immutable references permit a same-`Arc`
  shortcut within the UI. Otherwise it checks units, bounds, every position,
  normal, triangle index, face and legacy part key, and edge segment. Float
  streams compare byte for byte. This also covers derived crease lines and
  face seam splits. There is no hash or recipe trust boundary. Search is
  linear in resident entries per group; Studio limits assemblies to 16
  definitions and 32 occurrences. Large identical meshes still require a
  full comparison on decode in each view.
* Hits and misses count distinct visible groups on each scene upload.
  Hits reuse immutable buffers and switch the CPU reference to the current
  packet. A changed stream replaces the entire affected group. The 72-byte
  instance record includes the new revision and current occurrence IDs.
  The renderer rewrites each active instance buffer, reusing exact-size
  slots. The [shaders](../../crates/view-wgpu/src/mesh.wgsl) rotate
  positions, normals and edge endpoints before applying translation to
  points. Each draw writes the 96-byte view uniform; its single allocation
  is counted on the first frame. Camera and selection draws skip scene
  upload. The uncached control skips cross-scene geometry lookup and
  history, keeping identical instancing, shaders and uniform behavior.
* Both triangle and line passes follow visible occurrence order. In A, B,
  A′, the two identical meshes share geometry and one instance buffer.
  Separate draws bind slices of that buffer with first instance zero for
  WebGL2. Only consecutive occurrences of a group share a draw, preserving
  the last colour at equal depth.
* Before any queue writes, the renderer checks every instance buffer and
  stages all missing streams, including split vertices and derived lines,
  to check final sizes and draw counts. A rejected size leaves the prior
  scene and counters intact. Scratch arrays for misses can coexist during
  preflight.

## Bounds, picking and lifetime

Each scene validates finite rigid rotations and recomputes visible bounds.
Translations use local extrema. Rotated parts scan actual mesh vertices
to avoid enlarging the fit around empty corners of a rotated bounding box.
CPU picking transforms the world ray into the shared mesh's local index,
inverting the same matrix in double precision and preserving the world
ray parameter. The result uses the current instance, revision, face array
and original triangle number. A click spanning scene replacement is ignored.
The viewport checks the hit against visibility, revision, part, occurrence,
triangle and face; the shader checks revision and IDs before highlighting.

Each pipeline owns its buffers. Three web canvases have three separate GPU
allocations and may reference the same CPU arrays. Current draws stay live
even above the history budget. Previously visible meshes can survive
hiding, removal and undo/redo, newest scenes first. **Per pipeline**,
inactive history is limited to 16 meshes and 16 MiB combined GPU payload
and CPU packet capacities. Evictions count entries dropped by these limits.
Old and staged resources can coexist during an upload. Driver release may
lag the final handle drop. CPU references can overlap the current scene
or other views; adding their capacities across views can overcount.

Worker restart can reuse GPU content only through the same complete
comparison. Context or device loss follows the existing viewport error
and remount path. A new mount starts with empty counters and buffers;
dropping the old pipeline releases its retained objects.

## Rust checks

```sh
devenv shell -- scripts/verified.sh cargo test --release -j2 --locked \
  -p preview -p cad-kit -p view-wgpu -p cad-runtime
devenv shell -- scripts/verified.sh cargo clippy --release -j2 --locked \
  --all-targets -p preview -p cad-kit -p view-wgpu -- -D warnings
devenv shell -- cargo clippy --release -j2 --locked --target wasm32-unknown-unknown \
  -p studio -p lab -p dioxus-viewport -p view-wgpu -- -D warnings
devenv shell -- cargo test --release -j2 --locked -p view-wgpu \
  --features wgpu/vulkan -- --ignored pixels --nocapture
```

The last command needs a Vulkan loader and ICD. The default shell here
could not locate the loader. On this NixOS host, insert the following
after `devenv shell --` for hardware; replace `nvidia_icd.json` with
`lvp_icd.x86_64.json` for software:

```sh
env LD_LIBRARY_PATH=/nix/store/1l0a4cq8ahhpgwx0byq2zcsi316mlzm1-vulkan-loader-1.4.363.0/lib:/run/opengl-driver/lib \
  VK_DRIVER_FILES=/run/opengl-driver/share/vulkan/icd.d/nvidia_icd.json
```

The [offscreen Vulkan test](../../crates/view-wgpu/src/tests.rs) passed on
the RTX 3060 (595.112.07) and Mesa llvmpipe (26.3.1). On each adapter the
256×256 RGBA readback of a translated, rotated, highlighted wedge with
edges matched both a fresh upload and a separately CPU-rotated mesh
byte for byte. It also checked occlusion, stale selection and actual
buffer counters. [CPU tests](../../crates/preview/tests/geometry.rs)
compare 5,766 rays over three orientations and two projections against
linear traversal and a separately transformed mesh. [Cache tests](../../crates/view-wgpu/src/geometry.rs)
cover independent copies, hidden bodies, undo/redo, failed preparation,
both eviction limits and changes to individual streams or settings under
stable IDs and bounds.
The order regression checks the centre pixel of three coplanar occurrences
against the last occurrence's colour. The size regression rejects an
oversized final edge stream before the first group's upload callback.
