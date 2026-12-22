/// Display-only settings. Hosts reserve one equal share per mounted view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Appearance {
    pub scale: f64,
    pub msaa: bool,
    pub views: u32,
    pub budget_mib: u32,
    /// Ambient, key, fill and rim weights. None preserves Classic.
    pub lights: Option<[f32; 4]>,
    pub camera_light: bool,
    pub specular: f32,
    pub shadow: bool,
    pub directional: bool,
    pub clip_z: Option<f32>,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            scale: 1.,
            msaa: false,
            views: 1,
            budget_mib: 320,
            lights: None,
            camera_light: false,
            specular: 0.09,
            shadow: false,
            directional: false,
            clip_z: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Targets {
    pub requested: [u32; 2],
    pub pixels: [u32; 2],
    pub samples: u32,
    pub bytes: u64,
    pub limit: &'static str,
    pub unsupported: bool,
}

impl Appearance {
    pub fn casts(self) -> bool {
        self.directional && self.lights.is_some() && self.clip_z.is_none()
    }

    /// RGBA8 surface + depth, or 4× colour/depth and a resolved surface.
    /// Reserve two complete generations during resize. No postprocess buffers.
    pub fn targets(self, css: [f64; 2], dpr: f64, max_side: u32, resolve: bool) -> Targets {
        let samples = if self.msaa && resolve { 4 } else { 1 };
        let bpp = if samples == 4 { 36 } else { 8 };
        let share = u64::from(self.budget_mib.clamp(128, 512)) * 1024 * 1024
            / u64::from(self.views.max(1))
            / 2;
        let cap = if self.msaa { 6_000_000 } else { 4_000_000 };
        let map = if self.casts() { 1024 * 1024 * 4 } else { 0 };
        let budget = share.saturating_sub(map) / bpp;
        let pixels = budget.min(cap);
        let requested = css.map(|n| (n * dpr * self.scale.clamp(0.5, 1.5)).round() as u32);
        let [w, h] = requested.map(f64::from);
        let side = f64::from(max_side.min(4096)) / w.max(h);
        let area = (pixels as f64 / (w * h)).sqrt();
        let scale = 1_f64.min(side).min(area);
        let actual = [w, h].map(|n| (n * scale).floor() as u32);
        Targets {
            requested,
            pixels: actual,
            samples,
            bytes: actual.into_iter().map(u64::from).product::<u64>() * bpp + map,
            limit: if scale == 1. {
                "as requested"
            } else if side <= area {
                "texture dimension limit (device or 4096)"
            } else if budget < cap {
                "target budget including resize reserve"
            } else {
                "per-view pixel ceiling"
            },
            unsupported: self.msaa && !resolve,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retina() {
        let mut a = Appearance::default();
        let view = |a: Appearance, resolve| a.targets([1200., 800.], 2., 8192, resolve);
        assert_eq!(view(a, true).pixels, [2400, 1600]);
        a.msaa = true;
        a.scale = 1.25;
        let t = view(a, true);
        assert_eq!(t.requested, [3000, 2000]);
        assert_eq!(t.samples, 4);
        assert!(t.pixels[0] >= 2400);
        a.budget_mib = 512;
        assert_eq!(view(a, true).pixels, [3000, 2000]);
        assert!(view(a, false).unsupported);
        assert_eq!(view(a, false).samples, 1);
        for n in [1, 2, 3] {
            a.views = n;
            for budget in [128, 320, 512] {
                a.budget_mib = budget;
                for dpr in [1., 1.5, 2., 4.] {
                    let t = a.targets([1200., 800.], dpr, 3000, true);
                    assert!(t.bytes * 2 * u64::from(n) <= u64::from(budget) << 20);
                    assert!(t.pixels[0] <= 3000);
                    assert_eq!(t.samples, 4);
                }
            }
        }
    }
}
