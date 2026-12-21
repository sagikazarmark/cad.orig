//! Explicit, pairwise checks of the retained world-space B-reps.
//! A disjoint box can rule out contact. An empty solid intersection cannot.
use crate::Job;
use cadrum::{DVec3, Solid};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Report<'a> {
    pub instances: Vec<Occurrence<'a>>,
    /// Number of pairs that needed a kernel check after box rejection.
    pub candidates: usize,
    pub pairs: Vec<Pair>,
}

#[derive(Debug, Serialize)]
pub struct Occurrence<'a> {
    /// Assembly documents supply stable occurrence IDs in the manifest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<&'a str>,
    pub part: &'a str,
    pub reference: bool,
}

#[derive(Debug, Serialize)]
pub struct Pair {
    /// Zero-based indices into `Report::instances`, in job order.
    pub instances: [usize; 2],
    #[serde(flatten)]
    pub finding: Finding,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Finding {
    Separation,
    Overlap { volume_mm3: f64 },
    Contact,
    Unknown { reason: String },
}

impl Job {
    /// Includes reference occurrences. Uses neither print poses nor preview meshes.
    pub fn interference(&self) -> Report<'_> {
        let mut instances = Vec::new();
        let mut placed = Vec::new();
        for (index, item) in self.assembly.instances.iter().enumerate() {
            let part = &self.assembly.parts[item.part];
            instances.push(Occurrence {
                id: self.manifest["instances"][index]["id"].as_str(),
                part: &part.id,
                reference: part.reference,
            });
            let solid = item.pose.apply(part.solid.shallow());
            placed.push((solid.bounding_box(), solid));
        }

        let mut pairs = Vec::new();
        let mut candidates = 0;
        for (i, (a_box, a)) in placed.iter().enumerate() {
            for (j, (b_box, b)) in placed.iter().enumerate().skip(i + 1) {
                let finding = if disjoint(*a_box, *b_box) {
                    Finding::Separation
                } else {
                    candidates += 1;
                    // OCCT booleans may update tolerances. Isolate the job and
                    // give even coincident copies distinct input topology.
                    check(&a.clone(), &b.clone()).unwrap_or_else(|e| Finding::Unknown {
                        reason: e.to_string(),
                    })
                };
                pairs.push(Pair {
                    instances: [i, j],
                    finding,
                });
            }
        }
        Report {
            instances,
            candidates,
            pairs,
        }
    }
}

fn disjoint([a, b]: [DVec3; 2], [c, d]: [DVec3; 2]) -> bool {
    b.cmplt(c).any() || d.cmplt(a).any()
}

fn check(a: &Solid, b: &Solid) -> anyhow::Result<Finding> {
    let common = (a * b).build_vec()?;
    if !common.is_empty() {
        let mut volume_mm3 = 0.;
        for piece in common {
            let volume = piece.volume();
            anyhow::ensure!(volume > 0. && volume.is_finite(), "Invalid common solid");
            volume_mm3 += volume;
        }
        anyhow::ensure!(volume_mm3.is_finite(), "Invalid common volume");
        return Ok(Finding::Overlap { volume_mm3 });
    }

    // Cadrum returns only solids. To detect a shared face, require the
    // union to fuse, lose internal surface and conserve the input volume.
    let union = (a + b).build_vec()?;
    match union.as_slice() {
        [joined] => {
            let total = a.volume() + b.volume();
            let area = a.area() + b.area();
            anyhow::ensure!(
                (joined.volume() - total).abs() <= total * 1e-9
                    && joined.area() < area * (1. - 1e-9),
                "Inconclusive fused volume or surface area"
            );
            Ok(Finding::Contact)
        }
        [left, right] => {
            // Edge/point contacts can leave two solids. Look for an actual
            // shared boundary point after the boolean has split the edges.
            let right: Vec<_> = vertices(right).collect();
            if vertices(left).any(|p| right.iter().any(|q| p.distance(*q) <= 1e-9)) {
                Ok(Finding::Contact)
            } else {
                Ok(Finding::Unknown {
                    reason: "Empty solid intersection; no shared boundary confirmed".into(),
                })
            }
        }
        _ => anyhow::bail!("Unexpected number of solids in union"),
    }
}

fn vertices(solid: &Solid) -> impl Iterator<Item = DVec3> + '_ {
    solid
        .iter_edge()
        .flat_map(|edge| [edge.start_point(), edge.end_point()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::ring;
    use cadrum::DVec3 as V;

    #[test]
    fn shared_face_edge_and_vertex() {
        for offset in [V::X, V::X + V::Y, V::ONE] {
            let a = Solid::cube(V::ZERO, V::ONE);
            let b = Solid::cube(offset, offset + V::ONE);
            assert_eq!(check(&a, &b).unwrap(), Finding::Contact);
        }
    }

    #[test]
    fn matching_boxes_at_a_hole_do_not_prove_contact() {
        let washer = ring(12., 6., 2.).unwrap();
        let pin = Solid::cylinder(1., V::Z).translate(V::Z * 2.);
        assert!(!disjoint(washer.bounding_box(), pin.bounding_box()));
        assert!(matches!(check(&washer, &pin), Ok(Finding::Unknown { .. })));
    }

    #[test]
    fn counts_disconnected_intersections() {
        let washer = ring(12., 6., 2.).unwrap();
        let bar = Solid::cube(V::new(-8., -0.5, 0.), V::new(8., 0.5, 2.));
        let Finding::Overlap { volume_mm3 } = check(&washer, &bar).unwrap() else {
            panic!("expected two pieces of the washer");
        };
        assert!((12.0..12.1).contains(&volume_mm3));
    }
}
