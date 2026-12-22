//! Construction frames only. They make no claims about surviving faces.
use super::*;
use parameters::Rigid;

#[derive(Debug, Serialize)]
pub struct Frame {
    pub origin_mm: [f64; 3],
    x: [f64; 3],
    z: [f64; 3],
}
impl From<Rigid> for Frame {
    fn from(p: Rigid) -> Self {
        Self {
            origin_mm: p.translation(),
            x: p.vector([1., 0., 0.]),
            z: p.vector([0., 0., 1.]),
        }
    }
}

impl Frame {
    pub fn axes(&self) -> [[f64; 3]; 3] {
        let [a, b, c] = self.z;
        let [d, e, f] = self.x;
        [
            self.x,
            [b * f - c * e, c * d - a * f, a * e - b * d],
            self.z,
        ]
    }
}

impl Document {
    /// Datum and analytic tool-entry frames for the active history.
    /// The frame belongs to the producing feature, in part coordinates
    /// at that step. A downstream transformation is a separate producer.
    pub fn frames(&self) -> Check<BTreeMap<String, Frame>> {
        use Operation::*;
        let plan = self.compile()?;
        let v = |id: &String| plan.values[id].1;
        let mut frames = BTreeMap::from([("datum.xy".into(), Frame::from(Rigid::default()))]);
        let mut placements: BTreeMap<String, Vec<(String, Rigid)>> = BTreeMap::new();
        for id in &plan.active {
            let f = self.history.iter().find(|f| &f.id == id).unwrap();
            let mut rows = vec![];
            let mut place = |input: &Link, suffix: &str, t: [f64; 3], r: [f64; 3]| {
                let pose = Rigid::from_xyz(t, r).unwrap();
                for (key, frame) in &placements[&input.id] {
                    rows.push((format!("{key}{suffix}"), pose.compose(*frame)));
                }
            };
            match &f.op {
                Cylinder { .. } | Box { .. } | RoundedBox { .. } => {
                    rows.push((String::new(), Rigid::default()))
                }
                Translate { input, x, y, z } => place(input, "", [v(x), v(y), v(z)], [0.; 3]),
                Rotate { input, axis, angle } => {
                    let mut r = [0.; 3];
                    r[*axis as usize] = v(angle);
                    place(input, "", [0.; 3], r);
                }
                RectangularPattern {
                    input,
                    count_x,
                    count_y,
                    pitch_x,
                    pitch_y,
                } => {
                    for y in 0..v(count_y) as usize {
                        for x in 0..v(count_x) as usize {
                            place(
                                input,
                                &format!("/{x}/{y}"),
                                [x as f64 * v(pitch_x), y as f64 * v(pitch_y), 0.],
                                [0.; 3],
                            );
                        }
                    }
                }
                Difference { cutters, .. } if !f.suppressed => {
                    for cutter in cutters {
                        for (key, frame) in &placements[&cutter.id] {
                            frames.insert(
                                format!("{id}.tool/{}{key}", cutter.id),
                                Frame::from(*frame),
                            );
                        }
                    }
                }
                _ => {}
            }
            for (key, frame) in &rows {
                frames.insert(format!("{id}.base{key}"), Frame::from(*frame));
            }
            placements.insert(id.clone(), rows);
        }
        Ok(frames)
    }
    pub fn frame(&self, key: &str) -> Check<Frame> {
        self.frames()?.remove(key).ok_or_else(|| {
            issue(
                "ref.missing",
                "/root",
                key,
                "no active frame",
                "restore the producer or select an existing frame",
            )
        })
    }
}
