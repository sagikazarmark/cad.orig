# dioxus-viewport-three-d

Experimental, unpublished WebGL2 reference using three-d 0.19.0. Select
`features = ["three-d"]` with `default-features = false` on `dioxus-viewport`.
Run `just browser-three-d` from the workspace for the full demo tour.

The renderer uses three-d programs and indexed buffers. The scene core
prepares face seams and feature edges for both renderers. Camera depth is
converted to WebGL clip space in the vertex shader. Selection changes
uniforms; no CPU recoloring or mesh upload is needed.

Each canvas retains one set of buffers per visible `Arc<Packet>` and draws
in scene order. Transforms and colors are per-draw uniforms. This path
has no instanced batching, content matching across distinct allocations,
inactive history, native target or WebGPU fallback. `resident_bytes` counts
geometry payload, excluding textures, driver overhead and CPU data.
Remount after context loss.

MIT OR Apache-2.0. Intentional contributions are dual licensed on these terms
unless explicitly stated otherwise.
