//! Authored planar data. A profile names candidate boundary edges; it does
//! not by itself establish closure or authorize manufacturing.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Plane {
    Xy,
    Xz,
    Yz,
}

impl Plane {
    /// Part-local U, V and U cross V. The origin is the part origin.
    pub fn axes(self) -> [[f64; 3]; 3] {
        let x = [1., 0., 0.];
        let y = [0., 1., 0.];
        let z = [0., 0., 1.];
        match self {
            Self::Xy => [x, y, z],
            Self::Xz => [x, z, [0., -1., 0.]],
            Self::Yz => [y, z, x],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sketch {
    pub plane: Plane,
    #[schemars(length(max = 16))]
    pub points: Vec<Point>,
    #[schemars(length(max = 32))]
    pub lines: Vec<Line>,
    #[schemars(length(max = 16))]
    pub circles: Vec<Circle>,
    #[schemars(length(max = 48))]
    pub constraints: Vec<Constraint>,
    #[schemars(length(max = 16))]
    pub profiles: Vec<Profile>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub id: String,
    pub u: f64,
    pub v: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub id: String,
    pub start: String,
    pub end: String,
    pub construction: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Circle {
    pub id: String,
    pub center: String,
    pub radius: f64,
    pub construction: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    #[schemars(length(min = 1, max = 16))]
    pub edges: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Constraint {
    pub id: String,
    pub rule: Rule,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    U,
    V,
}

/// Distance is signed end minus start on the selected local axis. `value`
/// names a millimetre parameter. Fixed uses the authored point coordinates.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Rule {
    Fixed {
        point: String,
    },
    Coincident {
        start: String,
        end: String,
    },
    Horizontal {
        line: String,
    },
    Vertical {
        line: String,
    },
    Distance {
        start: String,
        end: String,
        axis: Direction,
        value: String,
    },
    Radius {
        circle: String,
        value: String,
    },
    Diameter {
        circle: String,
        value: String,
    },
}

impl Rule {
    fn value(&self) -> Option<&str> {
        match self {
            Self::Distance { value, .. }
            | Self::Radius { value, .. }
            | Self::Diameter { value, .. } => Some(value),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(super) struct SketchBudget {
    scalars: usize,
    rows: usize,
}

impl Sketch {
    pub(super) fn dimensions(&self) -> impl Iterator<Item = &str> {
        self.constraints.iter().filter_map(|c| c.rule.value())
    }

    // Keep nested IDs in the document/session namespace. A deleted ID
    // cannot be reused for a different sketch or a different entity type.
    pub(super) fn members(&self) -> impl Iterator<Item = (&str, &'static str)> {
        self.points
            .iter()
            .map(|p| (p.id.as_str(), "points"))
            .chain(self.lines.iter().map(|p| (p.id.as_str(), "lines")))
            .chain(self.circles.iter().map(|p| (p.id.as_str(), "circles")))
            .chain(
                self.constraints
                    .iter()
                    .map(|p| (p.id.as_str(), "constraints")),
            )
            .chain(self.profiles.iter().map(|p| (p.id.as_str(), "profiles")))
    }

    pub(super) fn check_structure(
        &self,
        path: &str,
        owner: &str,
        ids: &mut BTreeSet<String>,
        budget: &mut SketchBudget,
    ) -> Check<()> {
        let err = |code, id: &str, why: &str| issue(code, path, owner, id, why);
        if self.points.len() > 16
            || self.lines.len() > 32
            || self.circles.len() > 16
            || self.constraints.len() > 48
            || self.profiles.len() > 16
        {
            return Err(err(
                "budget.sketch",
                owner,
                "use ≤16 points, 32 lines, 16 circles, 48 constraints and 16 profiles",
            ));
        }
        let scalars = 2 * self.points.len() + self.circles.len();
        let rows = self.constraints.len()
            + self
                .constraints
                .iter()
                .filter(|c| matches!(c.rule, Rule::Fixed { .. } | Rule::Coincident { .. }))
                .count();
        budget.scalars += scalars;
        budget.rows += rows;
        if scalars > 32 || rows > 48 || budget.scalars > 128 || budget.rows > 192 {
            return Err(err(
                "budget.sketch",
                owner,
                "use ≤32 scalars and 48 equations per sketch, 128 and 192 per part",
            ));
        }
        for (id, _) in self.members() {
            if !super::compile::name(id) || !ids.insert(id.into()) {
                return Err(err(
                    "doc.id",
                    id,
                    "use unique 1–32 byte ASCII IDs across the part",
                ));
            }
        }
        for p in &self.points {
            if !(p.u.abs() <= 1000. && p.v.abs() <= 1000.) {
                return Err(err(
                    "sketch.point",
                    &p.id,
                    "use finite local coordinates within ±1000 mm",
                ));
            }
        }
        let point = |id: &str| self.points.iter().any(|p| p.id == id);
        let pair = |a: &str, b: &str| a != b && point(a) && point(b);
        for line in &self.lines {
            if !pair(&line.start, &line.end) {
                return Err(err(
                    "sketch.line",
                    &line.id,
                    "link two distinct point IDs in this sketch",
                ));
            }
        }
        for c in &self.circles {
            if !point(&c.center) || !(0.05..=1000.).contains(&c.radius) {
                return Err(err(
                    "sketch.circle",
                    &c.id,
                    "link a local center and set radius to 0.05–1000 mm",
                ));
            }
        }
        for c in &self.constraints {
            let valid = match &c.rule {
                Rule::Fixed { point: id } => point(id),
                Rule::Coincident { start, end } | Rule::Distance { start, end, .. } => {
                    pair(start, end)
                }
                Rule::Horizontal { line } | Rule::Vertical { line } => {
                    self.lines.iter().any(|l| &l.id == line)
                }
                Rule::Radius { circle, .. } | Rule::Diameter { circle, .. } => {
                    self.circles.iter().any(|c| &c.id == circle)
                }
            };
            if !valid {
                return Err(err(
                    "sketch.constraint",
                    &c.id,
                    "select local entities of the required kind",
                ));
            }
        }
        for profile in &self.profiles {
            let mut seen = BTreeSet::new();
            if !(1..=16).contains(&profile.edges.len())
                || !profile.edges.iter().all(|id| {
                    seen.insert(id)
                        && (self.lines.iter().any(|l| !l.construction && l.id == *id)
                            || profile.edges.len() == 1
                                && self.circles.iter().any(|c| !c.construction && c.id == *id))
                })
            {
                return Err(err(
                    "sketch.profile",
                    &profile.id,
                    "select 1–16 distinct boundary lines or one non-construction circle",
                ));
            }
        }
        Ok(())
    }

    pub(super) fn check_dimensions(&self, path: &str, values: &Values) -> Check<()> {
        for c in &self.constraints {
            let Some(id) = c.rule.value() else { continue };
            let n = values[id].1;
            let valid = match c.rule {
                Rule::Radius { .. } => (0.05..=1000.).contains(&n),
                Rule::Diameter { .. } => (0.1..=2000.).contains(&n),
                _ => n.abs() <= 2000.,
            };
            if !valid {
                return Err(issue(
                    "sketch.dimension",
                    path,
                    &c.id,
                    n,
                    "use a signed distance within ±2000 mm or a radius of 0.05–1000 mm",
                ));
            }
        }
        Ok(())
    }
}
