# dioxus-viewport-wgpu

Use wgpu **26.0.1**. The host chooses a native backend, owns `Device`,
`Queue` and a single-sample color `TextureView`, and presents after
`Pipeline::draw`. Construct with `Pipeline::new(&device, format)`, call
`upload_scene(&device, &queue, &scene)?` when it changes, then
`draw(&device, &queue, &view, [width, height], &camera, style)`. Use physical
pixels and one pipeline per device/target format. See `src/tests.rs` for
offscreen Vulkan readback. `Web` separately owns a canvas surface on wasm32.
Default `webgpu`; enable `webgl` too for fallback or alone for WebGL2.

MIT OR Apache-2.0. Intentional contributions are dual licensed on these terms
unless explicitly stated otherwise.
