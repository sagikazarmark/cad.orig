//! Single-sample renderer. One pipeline owner per GPU device/target format.
#[cfg(all(
    target_arch = "wasm32",
    not(any(feature = "webgpu", feature = "webgl"))
))]
compile_error!("enable webgpu or webgl for a browser render target");
mod geometry;
mod metrics;
pub use metrics::{Counters, Metrics, Writes};
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
#[cfg(all(target_arch = "wasm32", any(feature = "webgpu", feature = "webgl")))]
mod web;
#[cfg(all(target_arch = "wasm32", any(feature = "webgpu", feature = "webgl")))]
pub use web::Web;

use bytemuck::{Pod, Zeroable};
use dioxus_viewport_core::{Camera, Hit, Scene};
use geometry::{Batches, InstanceData};
use wgpu::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Style {
    pub selected: Option<Hit>,
    pub whole_part: bool,
    pub edges: bool,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct View {
    transform: [f32; 16],
    selection: [u32; 4],
    flags: [u32; 4],
}

impl View {
    fn new(camera: &Camera, style: Style) -> Self {
        Self {
            transform: camera.matrix,
            selection: style
                .selected
                .map_or([0; 4], |h| [h.revision, h.part.0, h.instance.0, h.face.0]),
            flags: [
                style.selected.is_some() as u32,
                style.whole_part as u32,
                0,
                0,
            ],
        }
    }
}

const DEPTH: TextureFormat = TextureFormat::Depth24Plus;

pub struct Pipeline {
    solid: RenderPipeline,
    line: RenderPipeline,
    uniform: Buffer,
    group: BindGroup,
    batches: Batches,
    pending: Counters,
    metrics: Metrics,
    depth: Option<(u32, u32, TextureView)>,
}

impl Pipeline {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("CAD mesh"),
            source: ShaderSource::Wgsl(include_str!("mesh.wgsl").into()),
        });
        let uniform = device.create_buffer(&BufferDescriptor {
            label: Some("view"),
            size: size_of::<View>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: uniform.size().try_into().ok(),
                },
                count: None,
            }],
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &bindings,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&bindings],
            push_constant_ranges: &[],
        });
        let make = |entry, topology, buffers: &[VertexBufferLayout<'_>]| {
            let solid = topology == PrimitiveTopology::TriangleList;
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: VertexState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: PrimitiveState {
                    topology,
                    ..Default::default()
                },
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: solid,
                    depth_compare: CompareFunction::LessEqual,
                    stencil: Default::default(),
                    // Offset filled polygons, since WebGL2 has no line depth bias.
                    bias: if solid {
                        DepthBiasState {
                            constant: 2,
                            slope_scale: 1.,
                            clamp: 0.,
                        }
                    } else {
                        Default::default()
                    },
                }),
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &shader,
                    entry_point: Some("fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview: None,
                cache: None,
            })
        };
        let position = VertexBufferLayout {
            array_stride: 12,
            step_mode: VertexStepMode::Vertex,
            attributes: &vertex_attr_array![0=>Float32x3],
        };
        let instances = VertexBufferLayout {
            array_stride: size_of::<InstanceData>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![3=>Float32x3,4=>Float32x3,5=>Uint32x3,
                6=>Float32x3,7=>Float32x3,8=>Float32x3],
        };
        let solid = make(
            "vertex",
            PrimitiveTopology::TriangleList,
            &[
                position.clone(),
                instances.clone(),
                VertexBufferLayout {
                    array_stride: 12,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attr_array![1=>Float32x3],
                },
                VertexBufferLayout {
                    array_stride: 4,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attr_array![2=>Uint32],
                },
            ],
        );
        let line = make("line", PrimitiveTopology::LineList, &[position, instances]);
        Self {
            solid,
            line,
            uniform,
            group,
            batches: Batches::default(),
            pending: Counters::default(),
            metrics: Metrics::default(),
            depth: None,
        }
    }

    /// For comparisons, bypass cross-scene retention on subsequent uploads.
    pub fn set_uncached(&mut self, uncached: bool) {
        self.metrics.uncached = uncached;
    }

    /// Most recent submitted draw and cumulative counters for this pipeline.
    pub fn metrics(&self) -> Metrics {
        self.metrics
    }

    /// Returns payload bytes queued, excluding the per-frame view uniform.
    pub fn upload_scene(
        &mut self,
        device: &Device,
        queue: &Queue,
        scene: &Scene,
    ) -> Result<u64, String> {
        let (batches, delta) =
            geometry::upload(device, queue, scene, &self.batches, self.metrics.uncached)?;
        self.pending.add(delta);
        batches.metrics(&mut self.metrics);
        self.batches = batches;
        Ok(delta.geometry.bytes + delta.instances.bytes)
    }

    pub fn draw(
        &mut self,
        device: &Device,
        queue: &Queue,
        color: &TextureView,
        [w, h]: [u32; 2],
        camera: &Camera,
        style: Style,
    ) {
        if w == 0 || h == 0 {
            return;
        }
        if self.depth.as_ref().is_none_or(|d| (d.0, d.1) != (w, h)) {
            let depth = device.create_texture(&TextureDescriptor {
                label: Some("CAD depth"),
                size: Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: DEPTH,
                usage: TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.depth = Some((w, h, depth.create_view(&Default::default())));
        }
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&View::new(camera, style)),
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("CAD"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color {
                            r: 0.055,
                            g: 0.09,
                            b: 0.14,
                            a: 1.,
                        }),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.depth.as_ref().unwrap().2,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.solid);
            pass.set_bind_group(0, &self.group, &[]);
            self.batches.draw(&mut pass);
            if style.edges {
                pass.set_pipeline(&self.line);
                self.batches.draw_lines(&mut pass);
            }
        }
        queue.submit([encoder.finish()]);
        // Attribute the pipeline's one uniform allocation to its first draw.
        self.pending.uniforms.write(
            self.uniform.size(),
            self.metrics.total.uniforms.allocations == 0,
        );
        self.metrics.frame = std::mem::take(&mut self.pending);
        self.metrics.total.add(self.metrics.frame);
    }
}
