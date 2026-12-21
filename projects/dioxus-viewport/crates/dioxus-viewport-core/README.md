# dioxus-viewport-core

Construct a `Packet::indexed(positions, triangles, normals)` with one unit
normal per vertex. `Scene::try_single(packet)` validates inputs and builds a
BVH. See `examples/picking.rs` for shared instances and exhaustive checks.
Coordinates are right-handed, Z up, in mm. Rotate local points by the
three columns of `Body::rotation`, then add world translation. Revisions,
triangle indices, face groups and part/instance IDs are application-local.
Change revision when replacing geometry. Check `Scene::contains_hit` before
reusing selection. `stl` enables binary import; `wire` enables legacy
serialization and tagged packet and scene codecs for trusted peers.

MIT OR Apache-2.0. Intentional contributions are dual licensed on these terms
unless explicitly stated otherwise.
