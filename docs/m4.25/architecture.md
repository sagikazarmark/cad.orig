# Architecture and divergence

> **Archived architecture.** See [current dependencies](../viewport.md) or
> [restore the historical checkout](../viewport.md#historical-checkouts).

The copy at `projects/dioxus-viewport` is a resolver-3 workspace.
The parent `crates/*` glob does not include it. No parent exclusion,
patch or lock change. The demo has an excluded manifest with its own
workspace and lock. Both locks were seeded from the baseline then pruned
by Cargo; no new registry version in either. The temporary external app
resolves independently.

|Original at `f7115d5`|Copy|Intentional divergence|
|---|---|---|
|`preview`|`viewport-core`|`Packet::indexed`, `Body::new`, `Scene::try_single`, validation errors, generated face IDs, synthetic tests and picking grid. Serde derives, legacy packets, CADPV and CADSC methods are `wire`; binary STL is `stl`. Zero STL normals are reconstructed.|
|`view-wgpu`|`viewport-wgpu`|Imports, packaging, no-backend wasm diagnostic, test-only wire dependency. Same WGSL, depth pass, counters, immutable streams, instance groups, cache and per-canvas Web ownership.|
|`dioxus-viewport`|`dioxus-viewport`|Imports, prelude, STL forwarding, examples and docs. No new UI toolkit. Pointer/resize, keyboard and device lifetime stay in this adapter.|

`Mesh` is a prelude alias for Packet, so ordinary clients can supply indexed
triangles without serialization or tessellation concepts. Body::new leaves
optional tessellation unset. The low-level field and type still exist:
cache equality checks effective tessellation and, for separately decoded
meshes, all streams including legacy `Packet::parts`. The current body
part, instance ID and revision live in instance data and can change on
a geometry cache hit. Dropping tessellation identity would require
either coordinated features across all consumers or a second cache key.
`Pose`, `Hit`, `Geometry`, `Scene` and `Body` retain their names.
`Scene::single` retains the validated-input precondition; use `try_single`
with fallible input. Empty meshes fail; empty/all-hidden scene states
remain representable to clear the display. Compatibility tests exercise
untagged data, v1/v2 scenes, shared meshes, corrupt payloads, rigid picks
and stale revisions. Only decode trusted wire data.

Scenes own immutable Arc packets, group-of-triangles flat BVHs and a
world instance BVH. Pointer-equal geometry short-circuits mesh comparisons.
Rigid placement rebuilds world bounds and the instance hierarchy without
revalidating every triangle or rebuilding mesh indexes. As before, exact
rotated extrema scan vertices even for an already rotated body. A new
packet with different allocation identity can require full equality checks
to reuse resident buffers. Do not promise constant-time arbitrary rotations.
Use absolute poses from Begin; lock all linked frames; see the inherited
[host contract](../m3/viewport.md). The demo re-orthogonalizes rotations
and shares the two occurrences' centred mesh and all views' selection.

`Scene::pick` uses normalized top-left canvas coordinates and compares
visible hits in world distance, then body and original triangle order.
The Web adapter clears stale selection by visibility, instance, part,
revision and triangle-to-face mapping. It cannot detect a caller reusing
all those IDs for unrelated geometry. It coalesces pending render inputs
onto one scheduled animation frame per canvas and locks camera framing
while the host previews a transform.

The renderer keeps all active groups and at most 16 inactive entries
within a combined 16 MiB packet and GPU payload budget per pipeline.
It checks final stream sizes before writing a batch. Counters separate
immutable geometry, instances and view uniforms; they exclude driver
overhead, surface images and depth targets. Three views can triple device
resources even with a shared CPU scene. A single device or tiled surface
would require new isolation, input routing and loss tests.

The native host passes wgpu 26.0.1 Device, Queue, TextureView, format,
camera and pixel dimensions. It owns presentation. The Web adapter reports
initialization and context failures and tears down its device, listeners
and context; retry with a new mount. Backend selection remains WebGPU
first with GL fallback before binding, WebGPU-only by default in the
renderer. The facade defaults to both. Dioxus Native custom paint and
Desktop WebView remain separate historical experiments.

## Licensing and future handoff

`git log` on all three original directories identifies one author
(Mark Sagi-Kazar). No project-wide upstream license grant was found.
Preserved source notices; copied the standard dual license texts from
Typkit. The Rust, WGSL, fixed sloping block and tests originate in the
three directories. The triangle, generated facet and CSS are local.
No fonts, private fixtures, external meshes, worker artifacts or vendored
libraries. License declaration is conditional on authority to license;
get written confirmation for the copied source/shader and review all
third-party obligations including generated JS/WASM and notices before
public distribution. See [prior distribution limits](../m1/distribution.md).

The 381-package library workspace metadata snapshot has license fields
throughout, including alternatives and combined obligations. In particular
review the Unicode terms on ICU and unicode-ident, BSD terms on
subtle, CC0 on hexf-parse, ISC on untrusted, Zlib on const_format and
slotmap and CDLA-Permissive-2.0 on webpki-roots. Review the actual
target-specific dependency trees and copied code separately from build
tools, npm tests and platform-only dependencies. This metadata pass
cannot establish which texts the final Web bundle must carry. No OCCT
dependency or SDK archive enters these packages; the older private
application distribution issues still apply to the integration builds.

Treat changes on either side as explicit review work. Compare `git diff
f7115d5 -- crates/{preview,view-wgpu,dioxus-viewport}` and the corresponding
candidate commits since `73feec5`; inspect `git diff --no-index` per pair.
Do not sync automatically. Before cutover:

1. Reconcile fixes and retest wire bytes against frozen fixtures. Confirm
   release rights, dependency notices, actual repository URL, hosted CI,
   backend matrix and minimum compiler. Copy only tracked candidate files.
2. Verify staged packages then release core → renderer → facade, checking
   the registry-resolved consumer between releases. Keep the two lockfiles.
3. Switch every `preview` consumer together (model, cad-kit, generators,
   cad-runtime, demo, lab, native, Studio and transitive CLI/worker).
   Explicitly enable `wire,stl`, alias renderer for demo/native, switch lab
   and Studio facade. Update profile overrides, default membership, CI
   package selectors, license inventory, benchmarks and docs. Inspect
   locked trees, including worker, for a single scene crate.
4. Run original and candidate gates, old designs, matched worker/UI,
   saved round trips and export readers. Replay long-session, backend
   and physical display tests. Keep a rollback commit with the preceding
   matching lock, UI and worker.
5. Only after approval and a clean reference search remove the three
   original directories and legacy fixture dependency, then the staging
   copy and temporary experiment. Preserve historical evidence.
