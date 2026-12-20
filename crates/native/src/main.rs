use dioxus::prelude::*;
use dioxus_native::{CustomPaintCtx, CustomPaintSource, DeviceHandle, TextureHandle, use_wgpu};
use preview::{Packet, Pose};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use view_wgpu::Pipeline;
use wgpu::*;

fn main() {
    dioxus_native::launch_cfg(app, vec![], vec![])
}
fn app() -> Element {
    let mut selected = use_signal(|| 0);
    let index = use_hook(|| Arc::new(AtomicUsize::new(0)));
    index.store(selected(), Ordering::Relaxed);
    let id = use_wgpu(move || Source { index, state: None });
    let label = ["NUC7", "NUC8"][selected()];
    rsx! {
    div{style:"padding:24px; background:#eff3f5; font-size:20px;",
    h1{"M0 / Native · {label}"}
    button{style:"padding:10px; background:#a1dbdf;",onclick:move |_| selected.set(1-selected()),"Switch gauge"}
    div{style:"display:grid; overflow:hidden; width:80vw; height:60vh; margin-top:16px;",
    canvas{style:"display:block; width:100%; height:100%; background:#342322;", "src":"{id}"}}
    }}
}
const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
struct Source {
    index: Arc<AtomicUsize>,
    state: Option<State>,
}
struct State {
    device: Device,
    queue: Queue,
    pipe: Pipeline,
    texture: Option<(Texture, TextureHandle)>,
    current: Option<(usize, Packet)>,
}
impl CustomPaintSource for Source {
    fn resume(&mut self, handle: &DeviceHandle) {
        eprintln!("resume custom paint");
        self.state = Some(State {
            device: handle.device.clone(),
            queue: handle.queue.clone(),
            pipe: Pipeline::new(&handle.device, FORMAT),
            texture: None,
            current: None,
        });
    }
    fn suspend(&mut self) {
        self.state = None
    }
    fn render(
        &mut self,
        mut ctx: CustomPaintCtx<'_>,
        width: u32,
        height: u32,
        _scale: f64,
    ) -> Option<TextureHandle> {
        let s = self.state.as_mut()?;
        if width == 0 || height == 0 {
            return None;
        }
        let index = self.index.load(Ordering::Relaxed);
        if s.current.as_ref().is_none_or(|(i, _)| *i != index) {
            let data = if index == 0 {
                include_bytes!("../../../M0-rust-cad-dioxus/fixtures/nuc-v2/NUC7-v2-gauge.stl")
                    .as_slice()
            } else {
                include_bytes!("../../../M0-rust-cad-dioxus/fixtures/nuc-v2/NUC8-v2-gauge.stl")
                    .as_slice()
            };
            let m = Packet::binary_stl(data).ok()?;
            eprintln!("fixture {index}: {:?}", m.bounds);
            s.pipe.upload(&s.device, &s.queue, &m.shaded(None));
            s.current = Some((index, m));
        }
        if s.texture
            .as_ref()
            .is_none_or(|(t, _)| t.width() != width || t.height() != height)
        {
            if let Some((_, old)) = s.texture.take() {
                ctx.unregister_texture(old);
            }
            eprintln!("paint {width}x{height}");
            let t = s.device.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: FORMAT,
                usage: TextureUsages::RENDER_ATTACHMENT
                    | TextureUsages::TEXTURE_BINDING
                    | TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let key = ctx.register_texture(t.clone());
            s.texture = Some((t, key));
        }
        let (t, key) = s.texture.as_ref()?;
        let cam = Pose::default().camera(&s.current.as_ref()?.1, width as f32 / height as f32);
        s.pipe.draw(
            &s.device,
            &s.queue,
            &t.create_view(&Default::default()),
            [width, height],
            &cam,
        );
        Some(key.clone())
    }
}
