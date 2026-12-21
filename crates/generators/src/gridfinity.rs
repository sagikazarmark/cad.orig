//! PS1. An occurrence owns its recipe snapshot. Equal snapshots share a
//! definition at expansion time, independent of placement and order.
use crate::assembly::{
    Anchored, Anchors, Definition,
    v2::{Attachment, Document, Occurrence},
};
use parameters::{Design, Diagnostic, Parameters, Rigid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fmt::Write;

#[cfg(feature = "kernel")]
mod kernel;
#[cfg(test)]
mod tests;

const PITCH: f64 = 42.;
const SEAT: f64 = 2.;
const FOOT: f64 = 4.75;
const LIP: f64 = 3.8;
const PROFILE: &str = "PS1";
fn mm(n: u8) -> f64 {
    f64::from(n) * PITCH
}
fn error(path: &str, msg: &str) -> Diagnostic {
    Diagnostic::error(path, "gridfinity.input", msg)
}
fn check(profile: &str, w: u8, d: u8, limit: u16) -> Vec<Diagnostic> {
    let mut issues = vec![];
    if profile != PROFILE {
        issues.push(error("/profile", "This build supports only PS1."));
    }
    for (path, n) in [("/width", w), ("/depth", d)] {
        if !(1..=6).contains(&n) {
            issues.push(error(path, "Use 1–6 cells."));
        }
    }
    if u16::from(w) * u16::from(d) > limit {
        issues.push(error(
            "/depth",
            &format!("Reduce footprint to at most {limit} cells."),
        ));
    }
    if w == 6 || d == 6 {
        issues.push(Diagnostic::warning(
            "/width",
            "gridfinity.bed",
            "Near the 256 mm A1 limit; check edge clearance.",
        ));
    }
    issues
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bin {
    /// Interface revision. Keep PS1.
    pub profile: String,
    #[schemars(range(min=1,max=6),extend("x-unit"="cells"))]
    pub width: u8,
    #[schemars(range(min=1,max=6),extend("x-unit"="cells"))]
    pub depth: u8,
    /// Stacking pitch, excluding lip.
    #[schemars(range(min=2,max=36),extend("x-unit"="U"))]
    pub height: u8,
    #[schemars(range(min=1.2,max=2),extend("x-unit"="mm","x-step"=0.1))]
    pub wall: f64,
    /// Above the 4.75 mm feet.
    #[schemars(range(min=1.2,max=3),extend("x-unit"="mm","x-step"=0.1))]
    pub floor: f64,
    pub lip: bool,
    #[schemars(range(min = 1, max = 4))]
    pub columns: u8,
    #[schemars(range(min = 1, max = 4))]
    pub rows: u8,
}
impl Default for Bin {
    fn default() -> Self {
        Self {
            profile: PROFILE.into(),
            width: 1,
            depth: 1,
            height: 3,
            wall: 1.2,
            floor: 2.25,
            lip: true,
            columns: 1,
            rows: 1,
        }
    }
}
impl Bin {
    pub fn dimensions(&self) -> [f64; 3] {
        [
            mm(self.width) - 0.5,
            mm(self.depth) - 0.5,
            7. * f64::from(self.height) + if self.lip { LIP } else { 0. },
        ]
    }
}
impl Parameters for Bin {
    const ID: &str = "gridfinity-bin";
    const NAME: &str = "Gridfinity bin";
    const DESCRIPTION: &str = "Hollow PS1 bin · 42 mm cells, 7 mm per U plus optional 3.8 mm lip.";
    fn presets() -> Vec<(&'static str, Self)> {
        vec![
            ("Single", Self::default()),
            (
                "Double",
                Self {
                    width: 2,
                    ..Self::default()
                },
            ),
            (
                "Divided",
                Self {
                    columns: 2,
                    rows: 2,
                    ..Self::default()
                },
            ),
        ]
    }
    fn validate(&self) -> Vec<Diagnostic> {
        let mut v = check(&self.profile, self.width, self.depth, 9);
        for (ok, p, msg) in [
            ((2..=36).contains(&self.height), "/height", "Use 2–36 U."),
            ((1.2..=2.).contains(&self.wall), "/wall", "Use 1.2–2 mm."),
            ((1.2..=3.).contains(&self.floor), "/floor", "Use 1.2–3 mm."),
            (
                (1..=4).contains(&self.columns),
                "/columns",
                "Use 1–4 columns.",
            ),
            ((1..=4).contains(&self.rows), "/rows", "Use 1–4 rows."),
        ] {
            if !ok {
                v.push(error(p, msg));
            }
        }
        if self.lip && 7. * f64::from(self.height) - FOOT - self.floor - 3. < 4. {
            v.push(error(
                "/height",
                "Allow 4 mm of clear wall below the lip support.",
            ));
        }
        v
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Baseplate {
    /// PS1 closed-bottom plate.
    pub profile: String,
    #[schemars(range(min=1,max=6),extend("x-unit"="cells"))]
    pub width: u8,
    #[schemars(range(min=1,max=6),extend("x-unit"="cells"))]
    pub depth: u8,
}
impl Default for Baseplate {
    fn default() -> Self {
        Self {
            profile: PROFILE.into(),
            width: 3,
            depth: 2,
        }
    }
}
impl Baseplate {
    pub fn dimensions(&self) -> [f64; 3] {
        [mm(self.width), mm(self.depth), SEAT + 4.25]
    }
}
impl Parameters for Baseplate {
    const ID: &str = "gridfinity-baseplate";
    const NAME: &str = "Gridfinity baseplate";
    const DESCRIPTION: &str = "PS1 closed-bottom sockets · 42 mm cells on a flat 2 mm floor.";
    fn presets() -> Vec<(&'static str, Self)> {
        vec![
            (
                "Single",
                Self {
                    width: 1,
                    depth: 1,
                    ..Self::default()
                },
            ),
            ("Drawer", Self::default()),
        ]
    }
    fn validate(&self) -> Vec<Diagnostic> {
        check(&self.profile, self.width, self.depth, 36)
    }
}
impl Anchored for Baseplate {
    fn anchors(&self) -> Anchors {
        vec![(
            "seat_origin".into(),
            Rigid::from_xyz([0., 0., SEAT], [0.; 3]).unwrap(),
        )]
    }
}
impl Anchored for Bin {
    fn anchors(&self) -> Anchors {
        vec![
            (
                "foot_center".into(),
                Rigid::from_xyz([0.; 3], [0.; 3]).unwrap(),
            ),
            (
                "stack_center".into(),
                Rigid::from_xyz([0., 0., 7. * f64::from(self.height)], [0.; 3]).unwrap(),
            ),
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Placed {
    pub id: String,
    pub x: i32,
    pub y: i32,
    /// Counterclockwise quarter turns.
    pub turns: u8,
    pub bin: Bin,
}
impl Placed {
    pub fn footprint(&self) -> [u8; 2] {
        let b = &self.bin;
        if self.turns.is_multiple_of(2) {
            [b.width, b.depth]
        } else {
            [b.depth, b.width]
        }
    }
    pub fn covers(&self, x: i32, y: i32) -> bool {
        let [w, d] = self.footprint();
        x >= self.x && y >= self.y && x.abs_diff(self.x) < w.into() && y.abs_diff(self.y) < d.into()
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub plate: Baseplate,
    #[schemars(length(max = 31))]
    pub bins: Vec<Placed>,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            plate: Baseplate::default(),
            bins: [
                ("a", 0, 0, 2, 1),
                ("b", 2, 0, 1, 2),
                ("c", 0, 1, 1, 1),
                ("d", 1, 1, 1, 1),
            ]
            .into_iter()
            .map(|(id, x, y, width, depth)| Placed {
                id: id.into(),
                x,
                y,
                turns: 0,
                bin: Bin {
                    width,
                    depth,
                    ..Bin::default()
                },
            })
            .collect(),
        }
    }
}
impl Parameters for Layout {
    const ID: &str = "gridfinity-layout";
    const NAME: &str = "Gridfinity layout";
    const DESCRIPTION: &str =
        "Snap bin snapshots to a PS1 plate. Equal recipes share one print definition.";
    fn presets() -> Vec<(&'static str, Self)> {
        vec![
            ("Six cells", Self::default()),
            (
                "Empty",
                Self {
                    bins: vec![],
                    ..Self::default()
                },
            ),
        ]
    }
    fn validate(&self) -> Vec<Diagnostic> {
        let mut issues = self.plate.validate();
        for i in &mut issues {
            i.path = format!("/plate{}", i.path);
        }
        if self.bins.len() > 31 {
            return vec![error("/bins", "At most 31 bins plus one plate.")];
        }
        let mut occupied = [[None; 6]; 6];
        let mut unique = vec![];
        for (i, p) in self.bins.iter().enumerate() {
            let path = format!("/bins/{i}");
            for mut issue in p.bin.validate() {
                issue.path = format!("{path}/bin{}", issue.path);
                issues.push(issue);
            }
            if p.id.is_empty()
                || p.id.len() > 32
                || !p
                    .id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                || p.id == "plate"
                || self.bins[..i].iter().any(|q| q.id == p.id)
            {
                issues.push(error(
                    &format!("{path}/id"),
                    "Use a unique lowercase alphanumeric ID, 1–32 bytes; plate is reserved.",
                ));
            }
            if !unique.contains(&&p.bin) {
                unique.push(&p.bin);
            }
            if p.turns > 3 {
                issues.push(error(&format!("{path}/turns"), "Use 0–3 quarter turns."));
            }
            let [w, d] = p.footprint();
            let mut inside = true;
            for (key, n, size, limit) in [
                ("x", p.x, w, self.plate.width),
                ("y", p.y, d, self.plate.depth),
            ] {
                if n < 0 || n > i32::from(limit.min(6)) - i32::from(size) {
                    inside = false;
                    issues.push(error(
                        &format!("{path}/{key}"),
                        "Outside plate: move the entire footprint inside the grid.",
                    ));
                }
            }
            if !inside {
                continue;
            }
            'cells: for x in p.x..p.x + i32::from(w) {
                for y in p.y..p.y + i32::from(d) {
                    if let Some(other) = occupied[x as usize][y as usize].replace(&p.id) {
                        issues.push(error(
                            &format!("{path}/x"),
                            &format!("Overlap with {other} at ({x},{y})."),
                        ));
                        break 'cells;
                    }
                }
            }
        }
        if unique.len() > 15 {
            issues.push(error(
                "/bins",
                "At most 15 distinct bin recipes plus one plate. Reuse a recipe.",
            ));
        }
        issues
    }
}
impl Layout {
    pub fn expand(&self) -> Result<crate::Expansion, Vec<Diagnostic>> {
        let issues = self.validate();
        if issues.iter().any(|d| !d.warning) {
            return Err(issues);
        }
        let mut definitions = vec![Definition {
            id: "plate".into(),
            component: Design::new(&self.plate),
            reference: false,
        }];
        let mut instances = vec![Occurrence {
            id: "plate".into(),
            definition: "plate".into(),
            name: "Baseplate".into(),
            translation: [0.; 3],
            rotation: [0.; 3],
            attachment: None,
        }];
        let mut overall = self.plate.dimensions();
        let mut sizes = vec![overall];
        for p in &self.bins {
            let component = Design::new(&p.bin);
            let [w, d] = p.footprint();
            let size = p.bin.dimensions();
            overall[2] = overall[2].max(SEAT + size[2]);
            let index = definitions
                .iter()
                .position(|f| f.component == component)
                .unwrap_or_else(|| {
                    let i = definitions.len();
                    definitions.push(Definition {
                        id: format!("bin-{i}"),
                        component,
                        reference: false,
                    });
                    sizes.push(size);
                    i
                });
            instances.push(Occurrence {
                id: p.id.clone(),
                definition: definitions[index].id.clone(),
                name: format!("Bin {}", p.id),
                translation: [
                    f64::from(p.x) * PITCH + mm(w) / 2.,
                    f64::from(p.y) * PITCH + mm(d) / 2.,
                    0.,
                ],
                rotation: [0., 0., 90. * f64::from(p.turns)],
                attachment: Some(Attachment {
                    parent: "plate".into(),
                    parent_anchor: "seat_origin".into(),
                    child_anchor: "foot_center".into(),
                }),
            });
        }
        let mut text = String::from("PS1 · part-local copies · A1 envelope 256 mm\n");
        let bom: Vec<_> = definitions
            .iter()
            .zip(sizes)
            .map(|(f, size)| {
                let quantity = instances.iter().filter(|o| o.definition == f.id).count();
                let fits = size.iter().all(|v| *v <= 256.);
                let [x, y, z] = size;
                let fit = if fits { "fits A1" } else { "exceeds A1" };
                writeln!(text, "{quantity} × {} · {x} × {y} × {z} mm · {fit}", f.id).unwrap();
                json!({"part":f.id,"quantity":quantity,"dimensions_mm":size,"fits_a1":fits})
            })
            .collect();
        Ok(crate::Expansion {
            document: Document {
                definitions,
                instances,
            },
            report: json!({"profile":PROFILE,"dimensions_mm":overall,"bom":bom}),
            text,
            key: "gridfinity",
            prototype: None,
        })
    }
}
pub(super) fn expand(d: &Design) -> Result<crate::Expansion, Vec<Diagnostic>> {
    parameters::decode::<Layout>(&d.parameters)
        .map_err(|e| vec![e])?
        .expand()
}
