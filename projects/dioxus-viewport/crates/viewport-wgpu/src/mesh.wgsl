struct View {
    transform: mat4x4f,
    selection: vec4u, // revision, part, instance, face
    flags: vec4u,     // selected, whole part, padding
}
@group(0) @binding(0) var<uniform> view: View;
struct Vertex { @builtin(position) clip: vec4f, @location(0) rgb: vec3f }
@vertex fn vertex(
    @location(0) position: vec3f, @location(1) normal: vec3f, @location(2) face: u32,
    @location(3) translation: vec3f, @location(4) color: vec3f, @location(5) ids: vec3u,
    @location(6) x: vec3f, @location(7) y: vec3f, @location(8) z: vec3f,
) -> Vertex {
    let rotation = mat3x3f(x, y, z);
    let light = normalize(vec3f(-0.4, -0.5, 0.8));
    let k = 0.46 + 0.54 * max(dot(light, rotation * normal), 0.);
    let highlight = view.flags.x != 0u && all(ids == view.selection.xyz)
        && (view.flags.y != 0u || face == view.selection.w);
    let rgb = select(color * k, vec3f(1., 0.59, 0.14), highlight);
    return Vertex(view.transform * vec4f(rotation * position + translation, 1.), rgb);
}
@vertex fn line(@location(0) position: vec3f, @location(3) translation: vec3f,
    @location(6) x: vec3f, @location(7) y: vec3f, @location(8) z: vec3f) -> Vertex {
    let world = mat3x3f(x, y, z) * position + translation;
    return Vertex(view.transform * vec4f(world, 1.), vec3f(0.02, 0.04, 0.06));
}
@fragment fn fragment(v: Vertex) -> @location(0) vec4f { return vec4f(v.rgb, 1.); }
