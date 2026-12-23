# Dioxus Viewport

Interactive indexed triangles for Dioxus Web 0.7.10. See `examples/triangle.rs`
for a complete app. Give the parent a definite height. Use `prelude::*`,
create `Mesh::indexed(positions, triangles, normals)?`, then wrap
`Scene::try_single(mesh)?` in `Geometry::from` once per scene change.
WebGPU with WebGL2 fallback during acquisition is the default. After a
WebGPU connection, missing `GPUCanvasContext.getConfiguration`, device
error events or the loss promise will fail initialization. Build with
`default-features = false, features = ["webgl"]` for those browsers.
Disable defaults to choose
`webgpu` or `webgl` alone. At least one is required for wasm32.
Enable `stl` for binary STL import. Native builds expose data types only.

Use the prelude's `Geometry` for an immutable scene. Supplying `camera`
or `selection` shares the host's writable signal. Filtered views skip an
absent hit without resetting the host. Clear hits on model replacement.
On `Manipulation::Begin` capture the base pose and lock linked views.
Apply each total delta to that base. Commit once on End and restore on
Cancel. Always unlock. `onframe` reports CPU submission. `onerror` reports
surface failures. Provide a keyboard alternative to pointer handles.
For local use install Rust 1.100.1 with wasm32-unknown-unknown, Dioxus CLI
0.7.10 and wasm-bindgen-cli 0.2.130. The declared Rust floor is 1.97.
For a version-only install in a registry containing the rehearsed set:

```toml
[dependencies]
dioxus = { version = "=0.7.10", default-features = false, features = ["minimal", "web"] }
dioxus-viewport = "=0.1.0"
```

Copy the example into `src/main.rs` and check with
`cargo check --target wasm32-unknown-unknown`.

MIT OR Apache-2.0. Intentional contributions are dual licensed on these terms
unless explicitly stated otherwise.
