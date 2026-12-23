#[cfg(feature = "a")]
use crate::three::Web;
use preview::{Hit, Packet, Pose, Scene};
#[cfg(feature = "b")]
use view_wgpu::Web;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct View {
    gpu: Web,
    scene: Option<Scene>,
    pose: Pose,
    aspect: f32,
    selected: Option<Hit>,
}
#[wasm_bindgen]
impl View {
    pub async fn create(canvas: web_sys::HtmlCanvasElement, fixed: bool) -> Result<View, String> {
        let gpu = Web::new(canvas).await?;
        let mut v = View {
            gpu,
            scene: fixed.then(|| Scene::single(Packet::fixed())),
            pose: Pose::default(),
            aspect: 1.,
            selected: None,
        };
        v.upload()?;
        Ok(v)
    }
    fn upload(&mut self) -> Result<(), String> {
        if let Some(scene) = &self.scene {
            #[cfg(feature = "a")]
            self.gpu.upload(
                &scene.bodies()[0]
                    .mesh
                    .shaded(self.selected.map(|h| h.face.0)),
            );
            #[cfg(feature = "b")]
            self.gpu.upload_scene(scene)?;
        }
        Ok(())
    }
    pub fn replace(&mut self, bytes: &[u8], stress: bool) -> Result<usize, String> {
        let m = Packet::decode(bytes)?;
        let packet = if stress { m.stress() } else { m };
        let count = packet.faces.len();
        self.scene = Some(Scene::try_single(packet)?);
        self.selected = None;
        self.upload()?;
        Ok(count)
    }
    pub fn draw(&mut self, w: u32, h: u32) -> Result<Vec<f32>, String> {
        self.aspect = w as f32 / h as f32;
        let packet = &self.scene.as_ref().ok_or("No preview available")?.bodies()[0].mesh;
        let cam = self.pose.camera(packet, self.aspect);
        #[cfg(feature = "a")]
        self.gpu.draw(w, h, &cam)?;
        #[cfg(feature = "b")]
        self.gpu.draw(
            w,
            h,
            &cam,
            view_wgpu::Style {
                selected: self.selected,
                ..Default::default()
            },
        )?;
        Ok(cam.axes.to_vec())
    }
    pub fn pick(&mut self, x: f32, y: f32) -> String {
        let Some(scene) = &self.scene else {
            return String::new();
        };
        let packet = &scene.bodies()[0].mesh;
        self.selected = scene.pick(&self.pose.camera(packet, self.aspect), x, y);
        let label = self
            .selected
            .map(|hit| {
                let f = hit.face.0;
                format!(
                    "#{f} · {} triangles",
                    packet.faces.iter().filter(|&&k| k == f).count()
                )
            })
            .unwrap_or_default();
        #[cfg(feature = "a")]
        let _ = self.upload();
        label
    }
    pub fn reset(&mut self) {
        self.pose = Pose::default()
    }
    pub fn drag(&mut self, x: f32, y: f32, pan: bool) {
        if pan {
            let s = 1.07 / (self.aspect.min(1.) * self.pose.zoom.exp());
            self.pose.pan[0] -= x * s;
            self.pose.pan[1] += y * s;
        } else {
            self.pose.yaw -= x * 4.;
            self.pose.pitch = (self.pose.pitch + y * 4.).clamp(-2.4, 0.7)
        }
    }
    pub fn zoom(&mut self, y: f32) {
        self.pose.zoom = (self.pose.zoom - y * 0.001).clamp(-3., 3.)
    }
}
