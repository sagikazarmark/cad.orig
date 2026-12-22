use glam::{DQuat, DVec3};

/// Right-handed local-to-parent transform. Column vectors, Z up, mm.
/// The default is identity. Keep this representation during composition;
/// Euler angles belong at the document and presentation boundaries.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rigid {
    rotation: DQuat,
    translation: DVec3,
}

impl Rigid {
    /// Reflect a construction frame about a principal plane, then reverse
    /// its local X to keep a right-handed coordinate system.
    pub fn reflected(self, axis: usize, offset: f64) -> Option<Self> {
        if axis >= 3 || !offset.is_finite() {
            return None;
        }
        let reflect = |mut v: DVec3| {
            v[axis] = -v[axis];
            v
        };
        let mut translation = reflect(self.translation);
        translation[axis] += 2. * offset;
        if !translation.is_finite() {
            return None;
        }
        let basis = glam::DMat3::from_cols(
            -reflect(self.rotation * DVec3::X),
            reflect(self.rotation * DVec3::Y),
            reflect(self.rotation * DVec3::Z),
        );
        Some(Self {
            translation,
            rotation: DQuat::from_mat3(&basis).normalize(),
        })
    }

    /// Extrinsic X, then Y, then Z in degrees; translate last.
    pub fn from_xyz(translation: [f64; 3], rotation_degrees: [f64; 3]) -> Option<Self> {
        if !translation
            .into_iter()
            .chain(rotation_degrees)
            .all(f64::is_finite)
        {
            return None;
        }
        let [x, y, z] = rotation_degrees.map(f64::to_radians);
        let rotation =
            DQuat::from_rotation_z(z) * DQuat::from_rotation_y(y) * DQuat::from_rotation_x(x);
        Some(Self {
            rotation: rotation.normalize(),
            translation: translation.into(),
        })
    }

    pub fn translation(self) -> [f64; 3] {
        self.translation.to_array()
    }

    /// Equivalent extrinsic XYZ angles; Y in [-90, 90]. At gimbal lock
    /// only X ± Z is observable, so choose Z = 0.
    pub fn degrees(self) -> [f64; 3] {
        let [x, y, z, w] = self.rotation.to_array();
        // (w+y, x-z) and (w-y, x+z) have arguments (X-Z)/2 and
        // (X+Z)/2. Near ±90° one pair nearly vanishes. Recovering the
        // well-conditioned combination directly keeps the reconstructed
        // rotation accurate even when X and Z separately are ill-conditioned.
        let a = (w + y).hypot(x - z);
        let b = (w - y).hypot(x + z);
        let minus = (x - z).atan2(w + y);
        let plus = (x + z).atan2(w - y);
        let pitch = (2. * (w * y - x * z)).atan2(a * b);
        let eps = 8. * f64::EPSILON;
        let angles = if a < eps {
            [2. * plus, pitch, 0.]
        } else if b < eps {
            [2. * minus, pitch, 0.]
        } else {
            [plus + minus, pitch, plus - minus]
        };
        angles.map(|rad| {
            let deg = rad.to_degrees();
            if deg.abs() > 180. {
                deg - 360. * deg.signum()
            } else {
                deg
            }
        })
    }

    /// `self × other`: apply `other` first.
    #[must_use]
    pub fn compose(self, other: Self) -> Self {
        Self {
            rotation: (self.rotation * other.rotation).normalize(),
            translation: self.rotation * other.translation + self.translation,
        }
    }

    #[must_use]
    pub fn inverse(self) -> Self {
        let rotation = self.rotation.conjugate();
        Self {
            rotation,
            translation: rotation * -self.translation,
        }
    }

    pub fn point(self, point: [f64; 3]) -> [f64; 3] {
        (self.rotation * DVec3::from(point) + self.translation).to_array()
    }

    pub fn vector(self, vector: [f64; 3]) -> [f64; 3] {
        (self.rotation * DVec3::from(vector)).to_array()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 3], b: [f64; 3]) {
        assert!(
            DVec3::from(a).abs_diff_eq(b.into(), 1e-11),
            "{a:?} vs {b:?}"
        );
    }

    #[test]
    fn fixed_axes_order_and_inverse() {
        let p = [1., 2., 3.];
        let t = [4., 5., 6.];
        near(Rigid::default().point(p), p);
        let x = Rigid::from_xyz([0.; 3], [90., 0., 0.]).unwrap();
        let z = Rigid::from_xyz(t, [0., 0., 90.]).unwrap();
        let r = Rigid::from_xyz(t, [90., 0., 90.]).unwrap();
        near(r.point(p), [7., 6., 8.]);
        near(z.compose(x).point(p), r.point(p));
        near(x.compose(z).point(p), [2., -9., 6.]);
        near(r.vector(p), [3., 1., 2.]);
        near(r.inverse().point(r.point(p)), p);
        near(r.compose(r.inverse()).point(p), p);
    }

    #[test]
    fn euler_boundary_round_trip() {
        for pitch in [
            -220.,
            -90.,
            -89.999999999,
            0.,
            89.999999,
            90.,
            90.00000001,
            125.,
        ] {
            for roll in [-360., -113., 0., 147., 315.] {
                let r = Rigid::from_xyz([0.; 3], [roll, pitch, 76.3]).unwrap();
                let s = Rigid::from_xyz([0.; 3], r.degrees()).unwrap();
                for axis in DVec3::AXES {
                    near(r.vector(axis.to_array()), s.vector(axis.to_array()));
                }
            }
        }
    }

    #[test]
    fn reject_nonfinite_inputs_and_limit_accumulated_drift() {
        for n in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            assert!(Rigid::from_xyz([n, 0., 0.], [0.; 3]).is_none());
            assert!(Rigid::from_xyz([0.; 3], [0., 0., n]).is_none());
        }
        let step = Rigid::from_xyz([0.; 3], [0., 0., 0.1]).unwrap();
        let mut r = Rigid::default();
        for _ in 0..3600 {
            r = r.compose(step);
        }
        near(r.vector([1., 2., 3.]), [1., 2., 3.]);
    }
}
