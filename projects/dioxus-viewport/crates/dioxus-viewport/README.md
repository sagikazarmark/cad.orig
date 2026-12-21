# Dioxus Viewport

Interactive indexed triangles for Dioxus Web 0.7.10. See `examples/triangle.rs`
for a complete app. Give the parent a definite height. Use `prelude::*`,
create `Mesh::indexed(positions, triangles, normals)?`, then wrap
`Scene::try_single(mesh)?` in `Geometry::from` once per scene change.
WebGPU with WebGL2 fallback is the default. Disable defaults to choose
`webgpu` or `webgl` alone, or `three-d` for the experimental WebGL2
reference. At least one is required for wasm32. If features are combined,
wgpu takes precedence.

MIT OR Apache-2.0. Intentional contributions are dual licensed on these terms
unless explicitly stated otherwise.
