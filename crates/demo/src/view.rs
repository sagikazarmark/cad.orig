#[cfg(feature = "a")]
use crate::three::Web;
use preview::{Packet, Pose};
#[cfg(feature = "b")]
use view_wgpu::Web;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct View {
    gpu: Web,
    packet: Packet,
    pose: Pose,
    aspect: f32,
    selected: Option<u32>,
}
#[wasm_bindgen]
impl View {
    pub async fn create(canvas: web_sys::HtmlCanvasElement) -> Result<View, String> {
        let gpu = Web::new(canvas).await?;
        let mut v = View {
            gpu,
            packet: Packet::fixed(),
            pose: Pose::default(),
            aspect: 1.,
            selected: None,
        };
        v.upload();
        Ok(v)
    }
    fn upload(&mut self) {
        self.gpu.upload(&self.packet.shaded(self.selected))
    }
    pub fn replace(&mut self, bytes: &[u8], stress: bool) -> Result<usize, String> {
        let m = Packet::decode(bytes)?;
        self.packet = if stress { m.stress() } else { m };
        self.selected = None;
        self.upload();
        Ok(self.packet.faces.len())
    }
    pub fn draw(&mut self, w: u32, h: u32) -> Result<Vec<f32>, String> {
        self.aspect = w as f32 / h as f32;
        let cam = self.pose.camera(&self.packet, self.aspect);
        self.gpu.draw(w, h, &cam)?;
        Ok(cam.axes.to_vec())
    }
    pub fn pick(&mut self, x: f32, y: f32) -> String {
        self.selected = self
            .pose
            .camera(&self.packet, self.aspect)
            .hit(&self.packet, x, y);
        self.upload();
        self.selected
            .map(|f| {
                format!(
                    "#{f} · {} triangles",
                    self.packet.faces.iter().filter(|&&k| k == f).count()
                )
            })
            .unwrap_or_default()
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
