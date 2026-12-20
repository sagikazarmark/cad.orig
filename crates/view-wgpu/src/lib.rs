use preview::Camera;
use wgpu::*;

const DEPTH: TextureFormat = TextureFormat::Depth24Plus;
pub struct Pipeline {
    pipeline: RenderPipeline,
    uniform: Buffer,
    group: BindGroup,
    mesh: Option<(Buffer, u32)>,
    depth: Option<(u32, u32, TextureView)>,
}
impl Pipeline {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(include_str!("mesh.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: 24,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3],
                }],
            },
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: true,
                depth_compare: CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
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
        });
        let uniform = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            uniform,
            group,
            mesh: None,
            depth: None,
        }
    }
    pub fn upload(&mut self, device: &Device, queue: &Queue, vertices: &[[f32; 6]]) {
        let bytes = bytemuck::cast_slice(vertices);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: None,
            size: bytes.len() as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, bytes);
        self.mesh = Some((buffer, vertices.len() as u32));
    }
    pub fn draw(
        &mut self,
        device: &Device,
        queue: &Queue,
        color: &TextureView,
        [w, h]: [u32; 2],
        camera: &Camera,
    ) {
        if self.depth.as_ref().is_none_or(|d| (d.0, d.1) != (w, h)) {
            let depth = device.create_texture(&TextureDescriptor {
                label: None,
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
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&camera.matrix));
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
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
            if let Some((buf, n)) = &self.mesh {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.group, &[]);
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..*n, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
    }
}

#[cfg(target_arch = "wasm32")]
pub struct Web {
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    device: Device,
    queue: Queue,
    pipe: Pipeline,
}
#[cfg(target_arch = "wasm32")]
impl Web {
    pub async fn new(canvas: web_sys::HtmlCanvasElement) -> Result<Self, String> {
        if js_sys::Reflect::get(&web_sys::window().unwrap().navigator(), &"gpu".into())
            .unwrap_or_default()
            .is_undefined()
        {
            return Err("WebGPU unavailable. Use localhost/HTTPS or the WebGL2 build.".into());
        }
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::BROWSER_WEBGPU,
            ..Default::default()
        });
        let surface = instance
            .create_surface(SurfaceTarget::Canvas(canvas))
            .map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|e| format!("WebGPU adapter: {e}; try build A"))?;
        let (device, queue) = adapter
            .request_device(&DeviceDescriptor::default())
            .await
            .map_err(|e| e.to_string())?;
        let config = surface
            .get_default_config(&adapter, 1, 1)
            .ok_or("No WebGPU canvas format")?;
        let pipe = Pipeline::new(&device, config.format);
        surface.configure(&device, &config);
        Ok(Self {
            surface,
            config,
            device,
            queue,
            pipe,
        })
    }
    pub fn upload(&mut self, v: &[[f32; 6]]) {
        self.pipe.upload(&self.device, &self.queue, v)
    }
    pub fn draw(&mut self, w: u32, h: u32, cam: &Camera) -> Result<(), String> {
        if w != self.config.width || h != self.config.height {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.device, &self.config);
        }
        let frame = self
            .surface
            .get_current_texture()
            .or_else(|e| match e {
                SurfaceError::Lost | SurfaceError::Outdated => {
                    self.surface.configure(&self.device, &self.config);
                    self.surface.get_current_texture()
                }
                _ => Err(e),
            })
            .map_err(|e| format!("Surface: {e}; remount viewport"))?;
        self.pipe.draw(
            &self.device,
            &self.queue,
            &frame.texture.create_view(&Default::default()),
            [w, h],
            cam,
        );
        frame.present();
        Ok(())
    }
}
#[cfg(target_arch = "wasm32")]
impl Drop for Web {
    fn drop(&mut self) {
        self.device.destroy();
    }
}
