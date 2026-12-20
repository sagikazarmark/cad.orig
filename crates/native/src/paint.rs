use crate::{PROJECTION, Shared};
use dioxus_native::{CustomPaintCtx, CustomPaintSource, DeviceHandle, TextureHandle, use_wgpu};
use preview::{Hit, Pose};
use view_wgpu::{Pipeline, Style};
use wgpu::*;

pub fn use_view(lab: Shared, index: usize) -> u64 {
    use_wgpu(move || Source {
        lab,
        index,
        state: None,
    })
}

const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
struct Source {
    lab: Shared,
    index: usize,
    state: Option<State>,
}

struct State {
    device: Device,
    queue: Queue,
    pipe: Pipeline,
    texture: Option<(Texture, TextureHandle)>,
    uploaded: Option<u32>,
    drawn: Option<(u32, Pose, Option<Hit>, bool)>,
}

impl CustomPaintSource for Source {
    fn resume(&mut self, handle: &DeviceHandle) {
        eprintln!("resume view={} {:?}", self.index, handle.adapter.get_info());
        self.state = Some(State {
            device: handle.device.clone(),
            queue: handle.queue.clone(),
            pipe: Pipeline::new(&handle.device, FORMAT),
            texture: None,
            uploaded: None,
            drawn: None,
        });
    }

    fn suspend(&mut self) {
        eprintln!("suspend view={}", self.index);
        self.state = None;
    }

    fn render(
        &mut self,
        mut ctx: CustomPaintCtx<'_>,
        width: u32,
        height: u32,
        scale: f64,
    ) -> Option<TextureHandle> {
        let s = self.state.as_mut()?;
        if width == 0 || height == 0 {
            return None;
        }
        let index = self.index;
        let mut lab = self.lab.borrow_mut();
        lab.paints += 1;
        if s.uploaded != Some(lab.revision) {
            let bytes = match s.pipe.upload_scene(&s.device, &s.queue, &lab.scene) {
                Ok(bytes) => bytes,
                Err(error) => {
                    eprintln!("upload failed: {error}");
                    return None;
                }
            };
            eprintln!("upload view={index} rev={} bytes={bytes}", lab.revision);
            s.uploaded = Some(lab.revision);
        }
        if s.texture
            .as_ref()
            .is_none_or(|(t, _)| t.width() != width || t.height() != height)
        {
            if let Some((_, old)) = s.texture.take() {
                ctx.unregister_texture(old);
            }
            eprintln!("texture view={index} size={width}x{height} scale={scale}");
            let t = s.device.create_texture(&TextureDescriptor {
                label: Some("Native CAD viewport"),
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
            s.drawn = None;
        }
        let (texture, key) = s.texture.as_ref()?;
        let stamp = (lab.revision, lab.pose[index], lab.selected, lab.edges);
        if s.drawn != Some(stamp) {
            let cam =
                lab.pose[index].view(&lab.scene, width as f32 / height as f32, PROJECTION[index]);
            s.pipe.draw(
                &s.device,
                &s.queue,
                &texture.create_view(&Default::default()),
                [width, height],
                &cam,
                Style {
                    selected: lab.selected,
                    whole_part: false,
                    edges: lab.edges,
                },
            );
            lab.draws += 1;
            eprintln!(
                "draw view={index} rev={} face={:?} edges={}",
                lab.revision,
                lab.selected.map(|h| h.face.0),
                lab.edges
            );
            s.drawn = Some(stamp);
        }
        Some(key.clone())
    }
}
