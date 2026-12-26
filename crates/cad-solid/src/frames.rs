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
        Ok(self
            .construction()?
            .into_iter()
            .map(|(k, p)| (k, p.into()))
            .collect())
    }

    fn construction(&self) -> Check<BTreeMap<String, Rigid>> {
        use Operation::*;
        let plan = self.compile()?;
        let v = |id: &String| plan.values[id].1;
        let mut frames = BTreeMap::from([("datum.xy".into(), Rigid::default())]);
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
                SurfaceHole(h) => {
                    let (z, rx) = if h.bottom {
                        (0., 180.)
                    } else {
                        (v(&h.thickness), 0.)
                    };
                    rows.push((
                        String::new(),
                        Rigid::from_xyz([0., 0., z], [rx, 0., 0.]).unwrap(),
                    ));
                }
                Cylinder { .. }
                | Box { .. }
                | RoundedBox { .. }
                | Obround { .. }
                | Stepped { .. }
                | Tapered { .. } => rows.push((String::new(), Rigid::default())),
                Mirror {
                    input,
                    axis,
                    offset,
                } => {
                    for (key, frame) in &placements[&input.id] {
                        rows.push((
                            key.clone(),
                            frame.reflected(*axis as usize, v(offset)).unwrap(),
                        ));
                    }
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
                            frames.insert(format!("{id}.tool/{}{key}", cutter.id), *frame);
                        }
                    }
                }
                _ => {}
            }
            for (key, frame) in &rows {
                frames.insert(format!("{id}.base{key}"), *frame);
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

    /// Persistent, versioned construction keys and their part-local poses.
    pub fn keyed_frames(&self) -> Check<Vec<(String, Rigid)>> {
        use sha2::{Digest, Sha256};
        Ok(self
            .construction()?
            .into_iter()
            .map(|(key, pose)| {
                if key == "datum.xy" {
                    return (format!("part:v{}:{key}", Self::VERSION), pose);
                }
                // Version the meaning of the producing chain. Dimensions and
                // names may change. The member index is already in the key.
                let (owner, suffix) = key.split_once('.').unwrap();
                let mut id = suffix
                    .strip_prefix("tool/")
                    .map_or(owner, |s| s.split('/').next().unwrap());
                let mut chain = Vec::new();
                loop {
                    let f = self.history.iter().find(|f| f.id == id).unwrap();
                    let op = serde_json::to_value(&f.op).unwrap();
                    let (kind, fields) = op.as_object().unwrap().iter().next().unwrap();
                    chain.push((
                        &f.id,
                        kind.clone(),
                        fields.get("axis").or_else(|| fields.get("bottom")).cloned(),
                    ));
                    let Some(input) = f.op.links().first().copied() else {
                        break;
                    };
                    id = &input.id;
                }
                let digest = Sha256::digest(serde_json::to_vec(&chain).unwrap());
                (format!("part:v{}:{key}:{digest:x}", Self::VERSION), pose)
            })
            .collect())
    }
}
