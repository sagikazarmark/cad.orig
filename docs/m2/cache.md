# Reusing exact parts and meshes

The [M1 rack profile](../m1/benchmarks.md#cost-of-the-complex-scene) put
1,174 ms of the median GL edit in solid construction and 191 ms in
tessellation. M2 can skip both for unchanged definitions. See the
[release workloads](benchmarks.md) for the distinction between changing
one bay and changing shared clearance.

## Lifetime and keys

`Job::generate_cached::<T>(design, revision, quality, now, &mut cache)`
validates every design. The [worker](../../crates/cad-worker/src/lib.rs)
owns one `BuildCache::default()` for its lifetime. Restarting it starts
cold. `Job::generate` creates a fresh cache per invocation, which still
allows reuse inside one assembly. `Build::build_cached` defaults to
`build()` so recipes can opt in one definition at a time.

For example, in a builder with validated ring dimensions:

```rust
let key = serde_json::to_string(&("example/ring/v1", outer, bore, height))?;
let mut ring = cache.part(key, || {
    let solid = cad_kit::features::ring(outer, bore, height)?;
    Ok(Part::new("ring", "Ring", solid, [0.8, 0.6, 0.2]))
})?;
ring.id.clone_from(&definition.id);
ring.reference = definition.reference;
let index = assembly.add(ring);
assembly.place(index, pose);
```

The key is a **recipe contract**. Use a unique namespace, version, and
the full set of inputs to the closure. Change the version when fixed
dimensions or construction change. Keys compare as complete strings.
The [rack](../../crates/generators/src/rack.rs) serializes typed inputs
including handedness; a change to shared clearance changes both holder
keys. The [assembly](../../crates/generators/src/assembly.rs) includes
the versioned component design. Assign varying ID, name, reference flag,
colour and print pose **after** lookup. Instances and their placements
are rebuilt for each job.

## OCCT isolation

In cadrum 0.9.3, [`Solid::shallow`](https://docs.rs/crate/cadrum/0.9.3/source/src/occt/solid.rs)
shares OCCT topology. Even a call to `Solid::mesh` through a shared Rust
reference writes triangulation to those faces. In
[`mesh_shape`](https://docs.rs/crate/cadrum/0.9.3/source/src/ffi.cpp),
`BRepMesh_IncrementalMesh` runs before `BRepTools::Clean`, with an early
return if meshing fails.

* On a miss the cache stores a deep copy and the job keeps the original.
  On a hit the job receives a deep copy. `Solid::clone` calls `deep_copy`
  (`BRepBuilderAPI_Copy(shape, true, false)`): copy geometry, omit
  triangulation. It regenerates topology IDs and drops construction history.
  The cached solid is never meshed or passed to an exporter.
* Use `Part::new` to construct a part. `part.solid` allows reads through
  `PartGeometry`; `part.into_solid()` consumes a part for further modeling.
  This keeps the private key attached to the original geometry. A changed
  solid needs a new part and key.
* Mesh lookup uses the stored key's identity and effective `Quality` after
  resolving `Build::PREVIEW`. Meshes contain local-space arrays. The job
  copies arrays before rotating them, remaps face groups to local indices
  and builds packets for the requested revision. A hit still pays for
  copying the solid, validation, packet creation and scene indexing.
* [Export](../../crates/cad-kit/src/export.rs) continues to use the job's
  exact solids. STEP applies placements to shallow copies within that job.
  Mesh exports tessellate at manufacturing quality independently of preview
  quality and cache lifetime.

## Bounds and counters

The [cache](../../crates/cad-kit/src/cache.rs) holds up to **16 exact
parts** (one full assembly's definition limit) and **16 MiB of mesh
buffers**, with separate least-recently-used ordering. Evicting a part
also drops all its meshes. A key over 4,096 bytes bypasses both caches;
a mesh exceeding its budget bypasses mesh storage. Each job stages changes
using references to immutable entries and commits only after building a
valid scene. A failure leaves the previous entries and order intact.
During generation, the previous cache and the pending job can coexist.

`manifest.cache` reports:

| Fields | Meaning |
|---|---|
| `solid_hits`, `solid_misses`, `solid_builds` | Per-job definition lookups and successful builds. A direct, uncached definition counts as one miss and one build, regardless of occurrence count. Deep copies do not count as builds. |
| `mesh_hits`, `mesh_misses` | Per-job reuse or tessellation per definition at the effective quality. |
| `evictions`, `mesh_evictions` | Parts and meshes removed during this job, including meshes removed with a part. |
| `entries`, `mesh_entries`, `mesh_bytes` | End-of-job retained parts, meshes and buffer capacities in bytes for positions, normals, edges, indices and face IDs. |

`mesh_bytes` excludes allocator overhead, keys, OCCT allocations, active
jobs, packets and GPU resources. Native solid memory varies by topology;
the part count bounds retention and cadrum exposes no allocation-size
query for a solid. Worker linear-memory capacity measures a different
quantity. Export work is outside these generation counters.

## Verification

```sh
devenv shell -- scripts/verified.sh cargo test --release --locked -p cad-kit
devenv shell -- scripts/verified.sh cargo clippy --release --locked -p cad-kit --all-targets -- -D warnings
```

[Cache tests](../../crates/cad-kit/tests/cache.rs) compare A → B → A and
moved occurrences with fresh jobs, check live face IDs for sharing, probe
the bore, outside wall, mass centre and analytic volume, and force a
failure after meshing. The quality test returns to an interactive preview
after a fine mesh, drops the cache, compares STL bytes against a fresh
manufacturing build and reimports assembled and local STEP. Unit tests
exercise both eviction policies and oversized mesh bypass.
