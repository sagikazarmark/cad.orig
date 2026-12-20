# M0.5-06 · Geometry, camera and picking

Use the immutable `Scene` for repeated queries. Share one `Arc<Packet>` per
distinct mesh and reuse the whole scene across views. At 5.09 million drawn
triangles on the native run, sharing reduced the retained index from 68,654,396
to 371,192 bytes. Building a single merged index took 1.95 s. Keep large
rebuilds off an interactive frame; construction here is synchronous.

## Data and validity

`preview` has no kernel, renderer or host runtime dependency. Positions, unit
normals, indices and CAD line segments are plain arrays. Coordinates use
right-handed Z-up millimetres. `Scene::new` validates each distinct packet,
finite translations and transformed bounds, unique instance IDs and normalized
RGB. Invisible bodies retain their data but contribute neither to fit nor to
hits. An empty view uses a unit box. `Scene::single` expects a valid packet and
assigns instance and part zero. Use `Scene::new` for fallible construction.

Each body translates one mesh and specifies one `PartId`. Several instances can
share a part. Legacy `Packet.parts` is validated and preserved in transit;
`Body.part` supplies the scene identity. Split a multi-part input before
constructing the scene. The result carries the hit packet's revision, instance,
part, face, original triangle index, world position and distance along the
unit ray in mm. Keys are local to the producing revision. Replacing geometry
requires clearing old selection; these IDs provide no topological naming across
rebuilds. Rotation, scale, nested assemblies and per-body deformation are outside
this translation-only implementation.

### Wire format

- `Packet::encode` uses `CADPV` then one byte `1`, then bincode 1.3.3
  little-endian fixed integers: revision, units, positions, normals, triangles,
  faces, optional parts, bounds and edge segments in declaration order. The
  schema version is independent of model revision. `Packet::decode` accepts
  the untagged M0 field sequence through bounds and supplies empty edges. Even
  when the revision spells `CADP`, the following length byte for `mm` is 2,
  so legacy packets are unambiguous. Old binaries need upgrading to read v1.
- `Scene::encode` uses `CADSC` and byte `1`, then a vector of v1 packet
  payloads in first-use order followed by a vector of instance records
  (mesh slot, instance, part, translation, visible, color). Each shared mesh
  appears once. Decoding reconstitutes shared arcs and rebuilds the index.
  Acceleration, device state, camera and selection stay local.
- Decoders reject unknown versions, truncation, trailing bytes, malformed
  packet metadata, non-finite or collapsed lines, bad indices, invalid winding,
  degenerate triangles, invalid normals and inconsistent bounds. Scene decoding
  also rejects missing and unreferenced mesh slots. The binary STL reader
  compares exact length in u64, including on wasm32, and requires usable facet
  normals. STL face IDs are synthetic per triangle. Validation does not check
  watertightness or impose a hard process memory budget; bound transport size
  separately for untrusted inputs.

Use nonempty `Packet.edges` for tessellated CAD lines. When absent,
`feature_edges()` welds identical f32 endpoints (including signed zero),
canonicalizes direction and emits boundary, non-manifold and >30° crease
segments in sorted order. It suppresses flat diagonals even with per-triangle
STL IDs. It cannot infer tangent CAD seams, repair near-coincident vertices
or distinguish coincident independent surfaces. Its ordered map can be costly
on large triangle soups. The fallback runs on demand, outside picking.

## Camera and query

`Pose::default()` retains the M0 oblique view. Named views look along +Y
(front), −X (side), −Z (top, +Y up) or from (+X, −Y, +Z) in equal proportion.
The right vector comes directly from yaw, so poles have a well-defined basis.
Orbit and pan accept deltas divided by CSS height. Wheel changes logarithmic
zoom within ±3. `fit()` clears pan and zoom while preserving orientation.
Orthographic and perspective views use the same target-plane height; perspective
changes field of view on zoom. Fit uses the visible box diagonal with 7%
margin and compensates for portrait aspect. Eye distance is twice the diagonal;
near and far are 0.5 and 4 diagonals. The column-major matrix maps depth to
0..1. `axes` gives the three projected basis directions with screen Y down.

Query normalized top-left coordinates in [0,1]². Orthographic rays start at
the offset eye plane; perspective rays start at the eye and pass through the
corresponding target-plane point. A top-level BVH filters translated boxes,
then the inverse translation brings the ray into mesh coordinates. Each unique
mesh gets a flat BVH over contiguous groups of eight triangles. This trades
pruning quality on shuffled input for smaller indexes and preserves original
triangle order. Traversal uses upstream entry/exit links without allocating
a hit list. Slabs expand by one f32 step and include parallel boundary rays.
The two-sided Möller–Trumbore test computes in f64 from f32 input, honors
camera depth limits, and breaks exact distance ties by body order then triangle
index. GPU rounding and coincident surfaces can still differ. The exhaustive
oracle shares the ray and triangle test; analytic checks and matrix reprojection
test those independently.

## Upstream review

Versions and dates from the Cargo registry index; inspected downloaded crate
manifests, README examples and source at the packaged commits. Only `bvh` was
integrated and timed. Release activity is a maintenance signal, not a guarantee.

| Candidate | Findings |
|---|---|
| [bvh 0.13.0](https://github.com/svenstaro/bvh/tree/89f67682bb9ad1eb91868506b9aab32a26922329), 2026-10-12, MIT, Rust 1.90 | Pinned, default features off, `std` on. SAH builder and [flat nodes](https://docs.rs/bvh/0.13.0/bvh/flat_bvh/index.html) fit immutable scenes. Upstream `ray_impl.rs` excludes some rays lying exactly on a slab and culls back faces. Local adapter supplies inclusive tests and nearest-hit policy. `cargo tree -p preview -e features` shows nalgebra 0.35.0, no Rayon. `-d` shows syn 2 and 3 via derive macros. |
| [obvhs 0.4.0](https://github.com/DGriffin91/obvhs/tree/2cf08de9d804196df1fc8b257326dfc35ea4d844), 2026-10-05, MIT/Apache-2.0 | PLOC, wide nodes, optional parallelism. `src/bvh2/builder.rs` helpers use `std::time::Instant` directly, problematic on wasm32-unknown-unknown. Lower-level builders could bypass timing. Requires glam ≥0.33 and <0.35; preview uses 0.30. |
| [ploc-bvh 0.4.0](https://github.com/NiseVoid/ploc-bvh/tree/76a6a23835a9647e4d97f153f7e7c3352f029b51), 2025-04-27, MIT/Apache-2.0 | Generic iterator and explicit reusable traversal stack. Depends on bevy_math 0.16 with nostd-libm. Less recent registry activity. |

## CPU measurements

Linux 7.3.5 x86_64, Ryzen 5 5500, rustc 1.100.1, release profile, single
query thread. Shared workstation with concurrent builds; power mode unknown.
Each row measures one `Scene::new` including validation, excluding input
creation, followed by five warmups and 100 seeded rays through the central
80% of a square canvas. Half top orthographic, half isometric perspective;
timing order alternates in pairs. Grids repeat the bundled NUC7 STL at 140 mm
spacing, merged into one mesh or translated instances. Index bytes count
retained node and indexing vector capacities, excluding packet data, bodies,
allocator overhead and temporary build memory. Timings use median and nearest
rank p95, misses included. The timer cost is included. Concurrent load is
particularly visible in the nonmonotone shared build times; use repeated
isolated builds before setting latency budgets. Native timings precede an
additional extreme-coordinate guard on the builder's f32 cost calculation.

### Native [samples](evidence/picking.csv)

All 700 measured queries matched the complete exhaustive result, including
misses, IDs, position and distance.

| Triangles | Layout | Instances | Hits / 100 | Build ms | Index bytes | Linear µs p50 / p95 | BVH µs p50 / p95 | BVH hits only µs p50 |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 1744 | merged | 1 | 28 | 0.283 | 23636 | 33.944 / 39.534 | 3.436 / 7.965 | 6.397 |
| 111616 | merged | 1 | 20 | 88.318 | 1506908 | 10000.979 / 18939.951 | 3.978 / 16.571 | 12.899 |
| 111616 | shared | 64 | 20 | 0.221 | 30920 | 7805.275 / 13581.616 | 2.063 / 10.900 | 8.265 |
| 1004544 | merged | 1 | 22 | 592.413 | 13561436 | 69082.173 / 114241.857 | 6.082 / 20.238 | 18.410 |
| 1004544 | shared | 576 | 22 | 13.366 | 93896 | 63045.938 / 109752.506 | 3.552 / 12.684 | 10.871 |
| 5085504 | merged | 1 | 18 | 1954.156 | 68654396 | 131393.369 / 194862.188 | 6.688 / 23.895 | 18.114 |
| 5085504 | shared | 2916 | 18 | 1.765 | 371192 | 195152.990 / 304756.791 | 3.522 / 13.265 | 11.622 |

### wasm32-unknown-unknown [samples](evidence/picking-wasm.csv)

Node 24.22.2, wasm-bindgen 0.2.130, `performance.now()`. All 700 accelerated
results matched the complete linear result. Across the two targets all 700
coordinates and hit/miss decisions agreed. These are CPU measurements outside
a browser. JIT warmup, timers and workstation contention differ between runs;
avoid ranking runtimes by this table. At 5.09M triangles the shared scene
cost 9.1 ms to prepare versus 855 ms merged. A successful shared pick took
14 µs at the median. UI event delivery, highlighting and frame presentation
are separate costs.

| Triangles | Layout | Instances | Hits / 100 | Build ms | Index bytes | Linear µs p50 / p95 | BVH µs p50 / p95 | BVH hits only µs p50 |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 1744 | merged | 1 | 28 | 5.446 | 23572 | 27.762 / 88.656 | 7.103 / 19.647 | 11.396 |
| 111616 | merged | 1 | 20 | 36.635 | 1506844 | 1127.730 / 1639.883 | 4.033 / 14.567 | 9.713 |
| 111616 | shared | 64 | 20 | 0.279 | 30616 | 1055.745 / 1173.327 | 1.573 / 8.196 | 6.873 |
| 1004544 | merged | 1 | 22 | 178.826 | 13561372 | 10073.846 / 14346.474 | 5.600 / 21.150 | 16.210 |
| 1004544 | shared | 576 | 22 | 0.691 | 89752 | 13059.990 / 28451.465 | 3.803 / 13.706 | 10.800 |
| 5085504 | merged | 1 | 18 | 855.441 | 68654332 | 76731.220 / 145411.202 | 9.383 / 24.707 | 21.976 |
| 5085504 | shared | 2916 | 18 | 9.096 | 354760 | 71762.413 / 127448.008 | 5.475 / 16.340 | 14.027 |

## Reproduce from workspace root

15 native tests passed in debug and release (5 original and 10 integration tests). The projection
grid compares 15,376 picks across four orientations, two aspect ratios and
two projections. Format and warnings-as-errors Clippy checks passed on host;
the wasm32 Clippy check also covers the release benchmark's JS adapter.
The benchmark uses `wasm-bindgen` only as a target-specific dev dependency.

```sh
cargo fmt --check -p preview
cargo test --locked -p preview
cargo test --locked -p preview --release
cargo clippy --locked -p preview --all-targets -- -D warnings
cargo clippy --locked -p preview --target wasm32-unknown-unknown --all-targets -- -D warnings
mkdir -p out
cargo run --locked --release -p preview --example picking >out/picking.csv
python3 docs/m0.5/evidence/picking.py out/picking.csv
cargo build --locked --release -p preview --example picking --target wasm32-unknown-unknown
wasm-bindgen --target nodejs --out-dir out/picking-wasm target/wasm32-unknown-unknown/release/examples/picking.wasm
node out/picking-wasm/picking.js >out/picking-wasm.csv
python3 docs/m0.5/evidence/picking.py out/picking-wasm.csv
```
