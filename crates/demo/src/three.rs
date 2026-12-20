use three_d::*;
use wasm_bindgen::JsCast;
pub struct Web {
    context: Context,
    mesh: Option<Gm<Mesh, ColorMaterial>>,
}
impl Web {
    pub async fn new(canvas: web_sys::HtmlCanvasElement) -> Result<Self, String> {
        let gl = canvas
            .get_context("webgl2")
            .ok()
            .flatten()
            .ok_or("WebGL2 unavailable. Enable graphics acceleration or try build B.")?
            .unchecked_into();
        #[allow(clippy::arc_with_non_send_sync)]
        let context = Context::from_gl_context(std::sync::Arc::new(
            context::Context::from_webgl2_context(gl),
        ))
        .map_err(|e| e.to_string())?;
        Ok(Self {
            context,
            mesh: None,
        })
    }
    pub fn upload(&mut self, v: &[[f32; 6]]) {
        let cpu = CpuMesh {
            positions: Positions::F32(v.iter().map(|p| vec3(p[0], p[1], p[2])).collect()),
            colors: Some(
                v.iter()
                    .map(|p| {
                        Srgba::new(
                            (255. * p[3]) as u8,
                            (255. * p[4]) as u8,
                            (255. * p[5]) as u8,
                            255,
                        )
                    })
                    .collect(),
            ),
            ..Default::default()
        };
        self.mesh = Some(Gm::new(
            Mesh::new(&self.context, &cpu),
            ColorMaterial::default(),
        ));
    }
    pub fn draw(&mut self, w: u32, h: u32, c: &preview::Camera) -> Result<(), String> {
        // three-d multiplies its orthographic height by distance to target.
        let cam = Camera::new_orthographic(
            Viewport::new_at_origo(w, h),
            c.eye.into(),
            c.center.into(),
            Vec3::unit_z(),
            c.height / (c.far * 0.5),
            0.1,
            c.far,
        );
        RenderTarget::screen(&self.context, w, h)
            .clear(ClearState::color_and_depth(0.055, 0.09, 0.14, 1., 1.))
            .render(&cam, self.mesh.iter(), &[]);
        Ok(())
    }
}
