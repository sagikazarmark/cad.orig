@group(0) @binding(0) var<uniform> transform: mat4x4f;
struct Vertex { @builtin(position) clip: vec4f, @location(0) rgb: vec3f }
@vertex fn vertex(@location(0) position: vec3f, @location(1) color: vec3f) -> Vertex {
    return Vertex(transform * vec4f(position, 1.), color);
}
@fragment fn fragment(v: Vertex) -> @location(0) vec4f { return vec4f(v.rgb, 1.); }
