//! Experimental interface v0.2. Only the local shape builders require OCCT.
use crate::assembly::{
    Anchored, Anchors, Definition,
    v2::{Attachment, Document, Occurrence},
};
use parameters::{Design, Diagnostic, Parameters, Rigid, Spec};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[cfg(feature = "kernel")]
mod kernel;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
pub enum Frame {
    Reinforced3U,
    Printed4U,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
pub enum Device {
    Slim12,
    Standard20,
    Wide26,
    Empty,
}
impl Device {
    fn width(self) -> u8 {
        match self {
            Self::Slim12 => 12,
            Self::Standard20 => 20,
            Self::Wide26 => 26,
            Self::Empty => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
pub enum Retention {
    S,
    Q,
    P,
    Filler,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bay {
    /// Permanent lowercase alphanumeric key.
    pub id: String,
    pub label: String,
    /// Zero-based index in the 5 mm field.
    pub slot: i32,
    /// Allocated positions, each 5 mm wide.
    pub slots: i32,
    pub device: Device,
    /// S uses a guided deck; fillers have no guided hardware.
    pub retention: Retention,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fit {
    /// P1 slide opening, tenths of a millimetre.
    pub channel_dmm: u8,
    /// DIN 562 pocket side, tenths of a millimetre.
    pub nut_dmm: u8,
    /// Screw clearance diameter, tenths of a millimetre.
    pub bore_dmm: u8,
    /// Optional local test record identifier. Does not confer qualification.
    pub provenance: String,
}
impl Fit {
    pub fn code(&self) -> String {
        format!("C{}-N{}-D{}", self.channel_dmm, self.nut_dmm, self.bore_dmm)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Subrack {
    pub frame: Frame,
    pub fit: Fit,
    pub bays: Vec<Bay>,
    /// Generate only the short fit screen, preserving field settings.
    pub coupon: bool,
}
impl Default for Subrack {
    fn default() -> Self {
        Self {
            frame: Frame::Reinforced3U,
            coupon: false,
            fit: Fit {
                channel_dmm: 28,
                nut_dmm: 59,
                bore_dmm: 36,
                provenance: "v0.2 nominal".into(),
            },
            bays: vec![
                Bay {
                    id: "a".into(),
                    label: "A".into(),
                    slot: 0,
                    slots: 5,
                    device: Device::Standard20,
                    retention: Retention::S,
                },
                Bay {
                    id: "b".into(),
                    label: "B".into(),
                    slot: 5,
                    slots: 6,
                    device: Device::Wide26,
                    retention: Retention::S,
                },
            ],
        }
    }
}
impl Parameters for Subrack {
    const ID: &str = "modular-subrack";
    const NAME: &str = "Modular subrack";
    const DESCRIPTION: &str =
        "Private v0.2 study · 420 mm field · 5 mm grid. Unverified fit and structure.";
    fn presets() -> Vec<(&'static str, Self)> {
        let mut swapped = Self {
            frame: Frame::Printed4U,
            ..Self::default()
        };
        swapped.swap_pack(0, 1);
        vec![
            ("Swapped 4U", swapped),
            (
                "Fit coupon",
                Self {
                    coupon: true,
                    ..Self::default()
                },
            ),
        ]
    }
    fn validate(&self) -> Vec<Diagnostic> {
        match self.layout() {
            Err(errors) => errors,
            Ok(layout) => layout
                .report
                .warnings
                .into_iter()
                .map(|w| Diagnostic::warning("", "subrack.study", w))
                .collect(),
        }
    }
}

pub(super) fn expand(design: &Design) -> Result<crate::Expansion, Vec<Diagnostic>> {
    let layout = parameters::decode::<Subrack>(&design.parameters)
        .map_err(|d| vec![d])?
        .layout()?;
    Ok(crate::Expansion {
        key: "subrack",
        text: layout.report.text(),
        prototype: layout
            .report
            .coupon
            .then_some(&["key", "slide", "rail-gauge", "head"]),
        report: serde_json::json!(layout.report),
        document: layout.document,
    })
}

/// Reuse exactly the same materialization path for Studio and native exports.
pub fn materialize(design: &Design) -> Result<Layout, Vec<Diagnostic>> {
    let issues = Spec::of::<Subrack>().validate(design);
    if issues.iter().any(|d| !d.warning) {
        return Err(issues);
    }
    parameters::decode::<Subrack>(&design.parameters)
        .map_err(|d| vec![d])?
        .layout()
}

#[derive(Debug, PartialEq)]
pub struct Layout {
    pub document: Document,
    pub report: Report,
}
#[derive(Debug, PartialEq, Serialize)]
pub struct Allocation {
    pub bay: String,
    pub interval_mm: [i32; 2],
    pub guide_x_mm: Option<f64>,
    pub seated_top_mm: Option<u8>,
}
#[derive(Debug, PartialEq, Serialize)]
pub struct Report {
    pub interface: &'static str,
    pub frame: Frame,
    pub stack_mm: [f64; 3],
    pub field_mm: i32,
    pub side_clearance_mm: f64,
    pub roof_clearance_mm: f64,
    pub rail_ligament_mm: f64,
    pub fit: Fit,
    pub profile: String,
    pub coupon: bool,
    pub allocations: Vec<Allocation>,
    pub remaining_slots: i32,
    pub warnings: Vec<String>,
    pub bom: Vec<Line>,
    pub order: &'static str,
}
#[derive(Debug, PartialEq, Serialize)]
pub struct Line {
    pub part: String,
    pub quantity: usize,
    pub role: &'static str,
    pub guidance: &'static str,
}
impl Report {
    pub fn text(&self) -> String {
        let mut s = format!(
            "PRIVATE · Modular subrack {} · {:?} · {} · mm\n{} · {} (unverified)\n\nQty  Role  Part  Notes\n",
            self.interface,
            self.frame,
            if self.coupon {
                "P1-derived coupon"
            } else {
                "field study"
            },
            self.profile,
            self.fit.provenance
        );
        for line in &self.bom {
            s.push_str(&format!(
                "{:>3}  {}  {}  {}\n",
                line.quantity, line.role, line.part, line.guidance
            ));
        }
        format!("{s}\n{}\n{}\n", self.order, self.warnings.join("\n"))
    }
}

// Keep only dimensions that affect this particular solid in its cache key.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, Default)]
#[serde(tag = "kind", deny_unknown_fields)]
pub(crate) enum Shape {
    Rail {
        bore: u8,
    },
    Bearing {
        frame: Frame,
    },
    Upper {
        frame: Frame,
    },
    Guide {
        nut: u8,
        bore: u8,
    },
    Deck {
        slots: u8,
        channel: u8,
        bore: u8,
    },
    Device {
        width: u8,
    },
    #[default]
    Key,
    Slide {
        channel: u8,
    },
    Head {
        nut: u8,
        bore: u8,
    },
    Gauge {
        bore: u8,
    },
}
impl Shape {
    pub(crate) fn reference(self) -> bool {
        matches!(
            self,
            Self::Device { .. } | Self::Bearing { .. } | Self::Upper { .. }
        )
    }
    fn id(self) -> String {
        match self {
            Self::Rail { .. } => "front-rail".into(),
            Self::Upper { .. } => "upper-band".into(),
            Self::Bearing { .. } => "bearing".into(),
            Self::Guide { .. } => "guide".into(),
            Self::Deck { slots, .. } => format!("deck-{}mm", slots as i32 * 5),
            Self::Device { width } => format!("envelope-{width}mm"),
            Self::Key => "key".into(),
            Self::Slide { .. } => "slide".into(),
            Self::Head { .. } => "head".into(),
            Self::Gauge { .. } => "rail-gauge".into(),
        }
    }
    fn guidance(self) -> &'static str {
        match self {
            Self::Rail { .. } => "420 mm oversize study; exclude from A1.",
            Self::Deck { .. } => {
                "Study only; check flange support and channel bridge before printing."
            }
            Self::Guide { .. } => "Study only; thin rib needs separate orientation trials.",
            Self::Key => "Flat base down, rib up.",
            Self::Slide { .. } => "Channel down; inspect bridge.",
            Self::Head { .. } => "Pocket up.",
            Self::Gauge { .. } => "Flat face down.",
            _ => "Reference only; omit from manufacture.",
        }
    }
}
const CHANNEL: [u8; 3] = [27, 28, 29];
const NUT: [u8; 3] = [57, 59, 61];
const BORE: [u8; 4] = [32, 34, 36, 38];
impl Parameters for Shape {
    const ID: &str = "subrack-part";
    const NAME: &str = "Subrack";
    const DESCRIPTION: &str = "Local v0.2 geometry";
    fn validate(&self) -> Vec<Diagnostic> {
        let valid = match *self {
            Self::Deck {
                slots,
                channel,
                bore,
            } => (3..=84).contains(&slots) && CHANNEL.contains(&channel) && BORE.contains(&bore),
            Self::Rail { bore } | Self::Gauge { bore } => BORE.contains(&bore),
            Self::Guide { nut, bore } | Self::Head { nut, bore } => {
                NUT.contains(&nut) && BORE.contains(&bore)
            }
            Self::Slide { channel } => CHANNEL.contains(&channel),
            Self::Device { width } => matches!(width, 12 | 20 | 26),
            _ => true,
        };
        if valid {
            vec![]
        } else {
            vec![Diagnostic::error(
                "",
                "subrack.shape",
                "Use a v0.2 part size and P1 fit selections.",
            )]
        }
    }
}
impl Anchored for Shape {
    fn reference_only(&self) -> bool {
        self.reference()
    }
    fn anchors(&self) -> Anchors {
        let mut a = vec![("datum".into(), Rigid::default())];
        let mut add =
            |id: &str, x, y, z| a.push((id.into(), Rigid::from_xyz([x, y, z], [0.; 3]).unwrap()));
        match *self {
            Self::Rail { .. } => add("first_guide", 7.5, 0., 0.),
            Self::Guide { .. } => add("key", 0., 0., 0.),
            Self::Deck { slots, .. } => add("payload", 2.5 * f64::from(slots) - 7.5, 5., 5.),
            Self::Key => add("rib", 10., 0., 3.),
            Self::Gauge { .. } => add("middle_bore", 30., 2., -4.5),
            _ => {}
        }
        a
    }
}

impl Subrack {
    /// Explicit repack from zero, distinct from changing list order.
    pub fn swap_pack(&mut self, a: usize, b: usize) {
        self.bays.swap(a, b);
        let mut slot = 0i32;
        for bay in &mut self.bays {
            bay.slot = slot;
            slot = slot.saturating_add(bay.slots);
        }
    }
    pub fn layout(&self) -> Result<Layout, Vec<Diagnostic>> {
        let Fit {
            channel_dmm: channel,
            nut_dmm: nut,
            bore_dmm: bore,
            ..
        } = self.fit;
        let mut errors = vec![];
        let mut check = |ok: bool, path: &str, msg: &str| {
            if !ok {
                errors.push(Diagnostic::error(path, "subrack.input", msg));
            }
        };
        check(
            CHANNEL.contains(&channel),
            "/fit/channel_dmm",
            "Choose C27, C28 or C29.",
        );
        check(
            NUT.contains(&nut),
            "/fit/nut_dmm",
            "Choose N57, N59 or N61.",
        );
        check(
            BORE.contains(&bore),
            "/fit/bore_dmm",
            "Choose D32, D34, D36 or D38.",
        );
        let text = |s: &str| {
            !s.is_empty()
                && s.trim() == s
                && s.chars().count() <= 40
                && !s.chars().any(char::is_control)
        };
        check(
            text(&self.fit.provenance),
            "/fit/provenance",
            "Enter a trimmed 1–40 character fit record.",
        );
        check(
            (1..=84).contains(&self.bays.len()),
            "/bays",
            "Use 1–84 allocations.",
        );
        let mut ids = HashSet::new();
        let mut used = [false; 84];
        let mut allocations = vec![];
        let mut guided = 0;
        let mut occurrences = 3;
        for (i, b) in self.bays.iter().enumerate() {
            let path = format!("/bays/{i}");
            check(
                (1..=32).contains(&b.id.len())
                    && b.id
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                    && ids.insert(&b.id),
                &format!("{path}/id"),
                "Use a unique permanent ID (1–32 lowercase letters or digits).",
            );
            check(
                text(&b.label),
                &format!("{path}/label"),
                "Use a trimmed 1–40 character label.",
            );
            let legal = (1..=84).contains(&b.slots) && (0..=84 - b.slots).contains(&b.slot);
            check(
                legal,
                &format!("{path}/slot"),
                "Use whole slots from 0; width ≥1 and start + width ≤84.",
            );
            if !legal {
                continue;
            }
            let end = b.slot + b.slots;
            let range = &mut used[b.slot as usize..end as usize];
            check(
                !range.contains(&true),
                &format!("{path}/slot"),
                "Allocation overlaps another bay. Move it or repack.",
            );
            range.fill(true);
            let filler = b.retention == Retention::Filler;
            let width = 5 * b.slots;
            check(
                if filler {
                    width < 15 && b.device == Device::Empty
                } else {
                    width >= 15
                },
                &format!("{path}/slots"),
                "Guides need ≥15 mm. Reserve 5/10 mm only as empty fillers.",
            );
            check(
                i32::from(b.device.width()) < width,
                &format!("{path}/device"),
                "Device overhang: leave 0.5 mm on each side.",
            );
            if matches!(b.retention, Retention::P | Retention::Q) {
                check(
                    false,
                    &format!("{path}/retention"),
                    if b.retention == Retention::Q && width < 25 {
                        "Spring Q requires ≥25 mm; no latch is available."
                    } else {
                        "Q/P geometry unavailable. Explicitly choose S for a screw study."
                    },
                );
            }
            if !filler {
                guided += 1;
                occurrences += 2 + usize::from(b.device != Device::Empty);
            }
            allocations.push(Allocation {
                bay: b.id.clone(),
                interval_mm: [5 * b.slot, 5 * end],
                guide_x_mm: (!filler).then_some((5 * b.slot) as f64 + 7.5),
                seated_top_mm: (!filler).then_some(if b.device == Device::Empty { 5 } else { 115 }),
            });
        }
        check(
            guided > 0,
            "/bays",
            "Include a guided bay. Fillers only reserve space.",
        );
        check(
            occurrences <= 32,
            "/bays",
            &format!("{occurrences} occurrences exceed 32. Remove bays or device references."),
        );
        if !errors.is_empty() {
            return Err(errors);
        }
        let frame = self.frame;
        let mut document = Document {
            definitions: vec![],
            instances: vec![],
        };
        let mut bom = vec![];
        let mut place =
            |shape: Shape, id: String, name: String, parent: Option<(&str, &str)>, translation| {
                let definition = shape.id();
                if let Some(i) = document.definitions.iter().position(|d| d.id == definition) {
                    let line: &mut Line = &mut bom[i];
                    line.quantity += 1;
                } else {
                    document.definitions.push(Definition {
                        id: definition.clone(),
                        component: Design::new(&shape),
                        reference: shape.reference(),
                    });
                    bom.push(Line {
                        part: definition.clone(),
                        quantity: 1,
                        role: if shape.reference() {
                            "reference"
                        } else if self.coupon {
                            "printable"
                        } else {
                            "study"
                        },
                        guidance: shape.guidance(),
                    });
                }
                document.instances.push(Occurrence {
                    id,
                    definition,
                    name,
                    translation,
                    rotation: [0.; 3],
                    attachment: parent.map(|(p, a)| Attachment {
                        parent: p.into(),
                        parent_anchor: a.into(),
                        child_anchor: "datum".into(),
                    }),
                });
            };
        use Shape::{Bearing, Deck, Gauge, Guide, Head, Key, Rail, Slide, Upper};
        if self.coupon {
            place(Key, "key".into(), "Short key".into(), None, [0.; 3]);
            place(
                Slide { channel },
                "slide".into(),
                "Bridge slide".into(),
                Some(("key", "rib")),
                [0.; 3],
            );
            place(
                Gauge { bore },
                "gauge".into(),
                "11-hole rail".into(),
                Some(("key", "datum")),
                [30., 0., 0.],
            );
            place(
                Head { nut, bore },
                "head".into(),
                "Open head".into(),
                Some(("gauge", "middle_bore")),
                [0., 0., 4.5],
            );
        } else {
            place(
                Rail { bore },
                "rail".into(),
                "420 mm front rail".into(),
                None,
                [0.; 3],
            );
            place(
                Bearing { frame },
                "bearing".into(),
                "Bearing study".into(),
                Some(("rail", "datum")),
                [0.; 3],
            );
            place(
                Upper { frame },
                "upper".into(),
                "Upper envelope".into(),
                Some(("rail", "datum")),
                [0.; 3],
            );
            for b in &self.bays {
                if b.retention == Retention::Filler {
                    continue;
                }
                let guide = format!("{}-guide", b.id);
                let deck = format!("{}-deck", b.id);
                place(
                    Guide { nut, bore },
                    guide.clone(),
                    format!("{} · guide", b.label),
                    Some(("rail", "first_guide")),
                    [f64::from(5 * b.slot), 0., 0.],
                );
                place(
                    Deck {
                        slots: b.slots as u8,
                        channel,
                        bore,
                    },
                    deck.clone(),
                    format!("{} · carrier", b.label),
                    Some((&guide, "key")),
                    [0.; 3],
                );
                if b.device != self::Device::Empty {
                    place(
                        Shape::Device {
                            width: b.device.width(),
                        },
                        format!("{}-device", b.id),
                        format!("{} · device reference", b.label),
                        Some((&deck, "payload")),
                        [0.; 3],
                    );
                }
            }
        }
        if document.definitions.len() > 16 {
            return Err(vec![Diagnostic::error(
                "/bays",
                "subrack.limit",
                "More than 16 definitions. Reuse widths or remove devices.",
            )]);
        }
        document.resolve()?;
        let quantity = if self.coupon { 1 } else { guided };
        bom.push(Line {
            part: "DIN 562 M3".into(),
            quantity,
            role: "purchased",
            guidance: "5.5 × 5.5 × 1.8 mm thin square nut; measure first.",
        });
        bom.push(Line {
            part: "M3 screw".into(),
            quantity,
            role: "purchased",
            guidance: if self.coupon {
                "Gauge only: M3 × 8 trial, exposed tip. Keep clear."
            } else {
                "S: 2 + 2 mm flange/face, M3 × 8 trial, check 4 mm reach. Production length TBD."
            },
        });
        let stack_mm = match frame {
            Frame::Reinforced3U => [8.5, 120., 4.],
            Frame::Printed4U => [34., 120., 23.],
        };
        let mut warnings = vec!["Nominal fit only. No load or retention qualification.".into()];
        if self.coupon {
            warnings
                .push("P1-derived screen only, not P2. Field settings retained for return.".into());
        } else {
            warnings.push("420 mm rail exceeds A1. Upper and lower bands are references. Fillers reserve space only.".into());
            warnings.push("Rear capture, upper restraint, lift, guide insertion, drag, cables and door clearance unresolved.".into());
        }
        Ok(Layout {
            document,
            report: Report {
                interface: "v0.2",
                frame,
                stack_mm,
                field_mm: 420,
                side_clearance_mm: f64::from(channel - 24) / 20.,
                roof_clearance_mm: 0.3,
                rail_ligament_mm: f64::from(50 - bore) / 10.,
                fit: self.fit.clone(),
                profile: self.fit.code(),
                coupon: self.coupon,
                allocations,
                remaining_slots: used.iter().filter(|v| !**v).count() as i32,
                warnings,
                bom,
                order: if self.coupon {
                    "Cool. Slide from plain end. Seat nut by hand. Cover pocket with gauge and gently start screw."
                } else {
                    "Study sequence: seat guide and nut behind face, slide deck onto key, start S through flange. Check independent keeper before service."
                },
            },
        })
    }
}
