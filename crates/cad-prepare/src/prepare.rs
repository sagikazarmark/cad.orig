//! Portable manufacturing state. All persisted distances are integer µm.
use crate::packing::{Rect, Score, fit, fit_scored};
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::BTreeSet};

#[cfg(test)]
mod tests;

pub const LIMIT: usize = 64;
const MAX: i64 = 2_000_000;
pub fn mm(t: i64) -> f64 {
    t as f64 / 1000.
}
pub fn ticks(value: f64, outward: bool) -> Option<i64> {
    if !value.is_finite() || !(0.0..=2000.).contains(&value) {
        return None;
    }
    let scaled = value * 1000.;
    // Decimal millimetres already on the grid must round-trip in either direction.
    let nearest = scaled.round() as i64;
    if mm(nearest) == value {
        return Some(nearest);
    }
    Some(if outward {
        scaled.ceil()
    } else {
        scaled.floor()
    } as i64)
}

macro_rules! record {
    ($name:ident {$($field:ident:$ty:ty),* $(,)?}) => {
        #[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {$(pub $field:$ty),*}
    }
}
record!(Profile {
    version:u8, name:String, bed:[i64;3], printable:[i64;4],
    edge:i64, gap:i64, keepouts:Vec<[i64;4]>
});
impl Default for Profile {
    fn default() -> Self {
        Self::rectangular("Bambu Lab A1", [256000; 3])
    }
}
impl Profile {
    pub fn rectangular(name: &str, bed: [i64; 3]) -> Self {
        Self {
            version: 1,
            name: name.into(),
            bed,
            printable: [0, 0, bed[0], bed[1]],
            edge: 5000,
            gap: 5000,
            keepouts: vec![],
        }
    }
    pub fn check(&self) -> Result<(), String> {
        let inside = |&[x, y, w, h]: &[i64; 4]| {
            [x, y, w, h].iter().all(|n| (0..=MAX).contains(n))
                && w > 0
                && h > 0
                && x + w <= self.bed[0]
                && y + h <= self.bed[1]
        };
        if self.version != 1
            || !matches!(self.name.as_str(), "Bambu Lab A1" | "Generic" | "Custom")
            || (self.name == "Bambu Lab A1" && self.bed != [256000; 3])
            || !self.bed.iter().all(|n| (1..=MAX).contains(n))
            || !inside(&self.printable)
            || !(0..=MAX).contains(&self.edge)
            || !(0..=MAX).contains(&self.gap)
            || self.printable[2].min(self.printable[3]) <= 2 * self.edge
            || self.keepouts.len() > 16
            || !self.keepouts.iter().all(inside)
        {
            return Err("Invalid bed, margin, spacing or exclusion (maximum 2000 mm)".into());
        }
        Ok(())
    }
    pub fn usable(&self) -> [i64; 4] {
        let [x, y, w, h] = self.printable;
        [
            x + self.edge,
            y + self.edge,
            w - 2 * self.edge,
            h - 2 * self.edge,
        ]
    }
}

// Ephemeral input from a matching manufacturing tessellation. No vertices in a project.
record!(Stock { source:String, parts:Vec<Part>, coupon:bool });
record!(Part {
    occurrence: String,
    definition: String,
    geometry: String,
    instance: usize,
    size: [i64; 3],
    low: [f64; 3],
    high: [f64; 3],
    basis: [[f64; 3]; 3],
    restricted: bool
});
record!(Copy {
    id:u32, occurrence:String, definition:String, geometry:String, extra:bool,
    included:bool, allowed:u8, locked:bool, plate:Option<u32>, turn:u8, xy:[i64;2]
});
record!(Plan {
    version:u8, document:String, revision:u32, source:String, profile:Profile,
    plates:Vec<u32>, copies:Vec<Copy>, next_copy:u32, next_plate:u32
});

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ImportStatus {
    InvalidSource,
    ImportRisk,
    NoRiskDetected,
}
#[derive(Debug, Serialize)]
pub struct ImportCheck {
    pub status: ImportStatus,
    pub source_errors: Vec<String>,
    pub plates: Vec<Prediction>,
}
#[derive(Debug, Serialize)]
pub struct Prediction {
    pub plate: u32,
    pub shift_mm: [f64; 2],
    pub violations: Vec<Violation>,
}
#[derive(Debug, Serialize)]
pub struct Violation {
    pub copies: Vec<u32>,
    pub reason: String,
}
impl ImportCheck {
    pub fn hazardous(&self, only: Option<u32>) -> bool {
        self.plates
            .iter()
            .any(|r| only.is_none_or(|id| id == r.plate) && !r.violations.is_empty())
    }
}

fn rotate([x, y, z]: [f64; 3], turn: u8) -> [f64; 3] {
    match turn % 4 {
        0 => [x, y, z],
        1 => [-y, x, z],
        2 => [-x, -y, z],
        _ => [y, -x, z],
    }
}
impl Part {
    pub fn extent(&self, turn: u8) -> [i64; 2] {
        let [w, h, _] = self.size;
        if turn.is_multiple_of(2) {
            [w, h]
        } else {
            [h, w]
        }
    }
    /// Row-vector Core matrix. Rotate after the local print orientation.
    pub fn matrix(&self, c: &Copy) -> [f64; 12] {
        let mut m = [0.; 12];
        let a = rotate(self.low, c.turn);
        let b = rotate(self.high, c.turn);
        for i in 0..3 {
            m[3 * i..3 * i + 3].copy_from_slice(&rotate(self.basis[i], c.turn));
            m[9 + i] = if i < 2 { mm(c.xy[i]) } else { 0. } - a[i].min(b[i]);
        }
        m
    }
    pub fn reason(&self, c: &Copy, p: &Profile) -> &'static str {
        self.placement_blocker(c, p)
            .unwrap_or("Awaiting placement or heuristic found no space")
    }
    /// A known obstacle before packing, independent of other copies on the bed.
    pub fn placement_blocker(&self, c: &Copy, p: &Profile) -> Option<&'static str> {
        let [_, _, w, h] = p.usable();
        Some(
            if self.restricted && self.size[0].max(self.size[1]) > w.max(h) {
                "Oversize restricted rack study · use Fit coupon"
            } else if self.restricted {
                "Restricted rack study · use Fit coupon"
            } else if self.size[2] > p.bed[2] {
                "Exceeds height"
            } else if !(0..4).any(|t| {
                let [a, b] = self.extent(t);
                c.allowed & (1 << t) != 0 && a <= w && b <= h
            }) {
                "Too large for permitted orientations"
            } else if c.locked {
                "Locked without placement"
            } else {
                return None;
            },
        )
    }
}
impl Stock {
    pub fn part(&self, c: &Copy) -> Option<&Part> {
        self.parts.iter().find(|p| {
            p.occurrence == c.occurrence && p.geometry == c.geometry && p.definition == c.definition
        })
    }
}
impl Plan {
    pub fn seed(stock: &Stock, document: String, revision: u32) -> Self {
        let mut p = Self {
            version: 1,
            document,
            revision,
            source: stock.source.clone(),
            profile: Profile::default(),
            plates: vec![1],
            copies: vec![],
            next_copy: 1,
            next_plate: 2,
        };
        for part in &stock.parts {
            p.push(part);
        }
        p
    }
    fn push(&mut self, part: &Part) {
        self.copies.push(Copy {
            id: self.next_copy,
            occurrence: part.occurrence.clone(),
            definition: part.definition.clone(),
            geometry: part.geometry.clone(),
            extra: false,
            included: true,
            allowed: 15,
            locked: false,
            plate: None,
            turn: 0,
            xy: [0, 0],
        });
        self.next_copy += 1;
    }
    pub fn check(&self) -> Result<(), String> {
        self.profile.check()?;
        let mut ids = BTreeSet::new();
        let mut roots = BTreeSet::new();
        let digest = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
        if self.version != 1
            || self.revision == 0
            || !digest(&self.source)
            || !(1..=LIMIT).contains(&self.plates.len())
            || !(1..=LIMIT).contains(&self.copies.len())
            || self
                .plates
                .iter()
                .any(|&p| p == 0 || p >= self.next_plate || !ids.insert(p))
            || self.next_copy > 1_000_000
            || self.next_plate > 1_000_000
        {
            return Err("Invalid plan version, identity or quantity".into());
        }
        ids.clear();
        for c in &self.copies {
            if c.id == 0
                || c.id >= self.next_copy
                || !ids.insert(c.id)
                || (!c.extra && !roots.insert(&c.occurrence))
                || c.occurrence.len() > 128
                || c.definition.len() > 128
                || !digest(&c.geometry)
                || c.turn > 3
                || c.allowed > 15
                || c.allowed & (1 << c.turn) == 0
                || c.xy.iter().any(|x| !(-MAX..=MAX).contains(x))
                || c.plate
                    .is_some_and(|id| !self.plates.contains(&id) || !c.included)
            {
                return Err(format!("Invalid or duplicate copy #{}", c.id));
            }
        }
        Ok(())
    }
    pub fn matches(&self, s: &Stock, doc: &str, revision: u32) -> bool {
        self.document == doc
            && self.revision == revision
            && self.source == s.source
            && self.copies.iter().all(|c| s.part(c).is_some())
            && s.parts.len() == self.copies.iter().filter(|c| !c.extra).count()
            && s.parts.iter().all(|p| {
                self.copies
                    .iter()
                    .any(|c| !c.extra && c.occurrence == p.occurrence)
            })
    }
    /// Called only on explicit source review. Rebind labels by occurrence AND recipe.
    pub fn reconcile(&mut self, s: &Stock, rev: u32) -> Result<(), String> {
        self.review_source(s, rev, false)
    }

    /// Transfer demand only for an unambiguous occurrence of the same
    /// definition. A changed recipe invalidates every placement and lock.
    pub fn review_source(&mut self, s: &Stock, rev: u32, transfer: bool) -> Result<(), String> {
        let mut next = self.clone();
        next.copies.retain_mut(|c| {
            if let Some(p) = s
                .parts
                .iter()
                .find(|p| p.occurrence == c.occurrence && p.geometry == c.geometry)
            {
                c.definition = p.definition.clone();
                true
            } else if transfer
                && !s.coupon
                && let Some(part) = s
                    .parts
                    .iter()
                    .find(|p| p.occurrence == c.occurrence && p.definition == c.definition)
                && self.copies.iter().any(|root| {
                    !root.extra
                        && root.occurrence == c.occurrence
                        && root.definition == c.definition
                        && root.geometry == c.geometry
                })
                && (!c.occurrence.contains(':')
                    || (s
                        .parts
                        .iter()
                        .filter(|p| p.definition == c.definition)
                        .count()
                        == 1
                        && self
                            .copies
                            .iter()
                            .filter(|r| !r.extra && r.definition == c.definition)
                            .count()
                            == 1))
            {
                c.geometry.clone_from(&part.geometry);
                c.plate = None;
                c.xy = [0, 0];
                c.turn = 0;
                c.allowed = 15;
                c.locked = false;
                true
            } else {
                false
            }
        });
        for p in &s.parts {
            if !next
                .copies
                .iter()
                .any(|c| !c.extra && c.occurrence == p.occurrence)
            {
                next.push(p)
            }
        }
        next.source = s.source.clone();
        next.revision = rev;
        next.check()?;
        if !next.matches(s, &self.document, rev) {
            return Err("Ambiguous part identity. Check the source occurrences.".into());
        }
        *self = next;
        Ok(())
    }
    /// One set includes each source occurrence once, including repeated
    /// definitions. Apply every change together or leave the plan untouched.
    pub fn sets(&mut self, requested: usize) -> Result<(), String> {
        let mut next = self.clone();
        for (i, copy) in self.copies.iter().enumerate() {
            if !copy.extra {
                next.quantity(i, requested)?;
            }
        }
        *self = next;
        Ok(())
    }

    pub fn quantity(&mut self, index: usize, requested: usize) -> Result<(), String> {
        if !(1..=LIMIT).contains(&requested) {
            return Err(format!("Enter 1–{LIMIT} copies."));
        }
        let occurrence = &self.copies.get(index).ok_or("Unknown copy")?.occurrence;
        let mut next = self.clone();
        let mut count = next
            .copies
            .iter()
            .filter(|c| &c.occurrence == occurrence && c.included)
            .count();
        for c in next
            .copies
            .iter_mut()
            .filter(|c| &c.occurrence == occurrence && !c.locked && !c.included)
        {
            if count >= requested {
                break;
            }
            c.included = true;
            count += 1;
        }
        while count < requested {
            next.duplicate(index)?;
            count += 1;
        }
        for c in next
            .copies
            .iter_mut()
            .rev()
            .filter(|c| &c.occurrence == occurrence && c.extra && c.included && !c.locked)
        {
            if count <= requested {
                break;
            }
            c.included = false;
            c.plate = None;
            count -= 1;
        }
        if count != requested {
            return Err("Unlock extra copies before reducing the quantity.".into());
        }
        next.check()?;
        *self = next;
        Ok(())
    }
    pub fn duplicate(&mut self, index: usize) -> Result<(), String> {
        if self.copies.len() >= LIMIT || self.next_copy >= 1_000_000 {
            return Err("Copy limit".into());
        }
        let mut c = self.copies.get(index).ok_or("Unknown copy")?.clone();
        c.id = self.next_copy;
        self.next_copy += 1;
        c.extra = true;
        c.included = true;
        c.plate = None;
        c.locked = false;
        self.copies.push(c);
        Ok(())
    }
    pub fn add_plate(&mut self) -> Result<u32, String> {
        if self.plates.len() >= LIMIT || self.next_plate >= 1_000_000 {
            return Err("Plate limit".into());
        }
        let id = self.next_plate;
        self.next_plate += 1;
        self.plates.push(id);
        Ok(id)
    }
    pub fn arrange(&mut self, s: &Stock, only: Option<u32>) -> Result<(), String> {
        self.check()?;
        if !self.matches(s, &self.document, self.revision)
            || only.is_some_and(|p| !self.plates.contains(&p))
        {
            return Err("Review source or plate first".into());
        }
        // Edge first, so exact ties retain its layout. Neither strategy nor
        // enumeration order depends on the order of the input vector.
        let mut best = self.clone();
        best.pack(s, only, false, false, Score::Area);
        let mut score = best.rank(s);
        for (long_first, rotate, policy) in [
            (false, false, Score::Landscape),
            (false, false, Score::LongSide),
            (false, true, Score::LongSide),
            (true, false, Score::Area),
            (true, true, Score::Area),
            (true, false, Score::Perimeter),
            (true, true, Score::Perimeter),
        ] {
            let mut candidate = self.clone();
            candidate.pack(s, only, long_first, rotate, policy);
            let rank = candidate.rank(s);
            if rank < score {
                best = candidate;
                score = rank;
            }
        }
        *self = best;
        Ok(())
    }
    fn rank(&self, s: &Stock) -> (bool, usize, usize, i64) {
        let missing = self
            .copies
            .iter()
            .filter(|c| c.included && c.plate.is_none())
            .count();
        let mut count = 0;
        let mut area = 0;
        let mut invalid = false;
        for &plate in &self.plates {
            let (mut l, mut b, mut r, mut t) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
            for c in self.copies.iter().filter(|c| c.plate == Some(plate)) {
                let [w, h] = s.part(c).unwrap().extent(c.turn);
                l = l.min(c.xy[0]);
                b = b.min(c.xy[1]);
                r = r.max(c.xy[0] + w);
                t = t.max(c.xy[1] + h);
            }
            if r > l {
                invalid |= !self.violations(s, plate, [0.; 2]).is_empty();
                count += 1;
                area += (r - l) * (t - b);
            }
        }
        (invalid, missing, count, area)
    }
    pub(crate) fn pack(
        &mut self,
        s: &Stock,
        only: Option<u32>,
        long_first: bool,
        rotate: bool,
        policy: Score,
    ) {
        let [x, y, w, h] = self.profile.usable();
        let g = self.profile.gap;
        let bed = Rect {
            x,
            y,
            w: w + g,
            h: h + g,
        };
        let mut pending = vec![];
        for (i, c) in self.copies.iter_mut().enumerate() {
            if !c.included || c.locked || only.is_some() && c.plate.is_some() && c.plate != only {
                continue;
            }
            c.plate = None;
            let part = s.part(c).unwrap();
            let [a, b, z] = part.size;
            if !part.restricted && z <= self.profile.bed[2] {
                let key = if long_first {
                    (a.max(b), a * b)
                } else {
                    (a * b, a.max(b))
                };
                pending.push((Reverse(key), c.occurrence.clone(), c.id, i))
            }
        }
        pending.sort();
        let mut plates = only.map_or_else(|| self.plates.clone(), |id| vec![id]);
        let mut index = 0;
        while !pending.is_empty() {
            let new = index == plates.len();
            if new && (only.is_some() || index >= LIMIT) {
                break;
            }
            let id = if new { self.next_plate } else { plates[index] };
            index += 1;
            let mut used: Vec<_> = self
                .profile
                .keepouts
                .iter()
                .map(|&[x, y, w, h]| Rect { x, y, w, h })
                .collect();
            for c in self.copies.iter().filter(|c| c.plate == Some(id)) {
                let [w, h] = s.part(c).unwrap().extent(c.turn);
                used.push(Rect {
                    x: c.xy[0],
                    y: c.xy[1],
                    w: w + g,
                    h: h + g,
                })
            }
            used.sort_by_key(|r| r.y);
            let center = used.is_empty();
            let mut bounds = [x, y];
            let mut placed = vec![];
            for &(_, _, _, i) in &pending {
                let c = &self.copies[i];
                let part = s.part(c).unwrap();
                let sizes = (0..4)
                    .filter(|t| c.allowed & (1 << t) != 0)
                    .map(|t| {
                        let [a, b] = part.extent(t);
                        (t, a + g, b + g)
                    })
                    .collect::<Vec<_>>();
                let first = if rotate && placed.is_empty() {
                    sizes
                        .iter()
                        .filter(|s| s.0 % 2 == 1)
                        .copied()
                        .collect::<Vec<_>>()
                } else {
                    vec![]
                };
                let choice = |sizes: &[_]| match policy {
                    Score::Area => fit(bed, &used, sizes),
                    _ => fit_scored(bed, &used, sizes, policy),
                };
                let preferred = if first.is_empty() {
                    None
                } else {
                    choice(&first)
                };
                if let Some((turn, r)) = preferred.or_else(|| choice(&sizes)) {
                    bounds[0] = bounds[0].max(r.right() - g);
                    bounds[1] = bounds[1].max(r.top() - g);
                    placed.push((i, turn, r));
                    used.push(r);
                    used.sort_by_key(|r| r.y)
                }
            }
            if new {
                if placed.is_empty() || self.add_plate().is_err() {
                    break;
                }
                plates.push(id);
            }
            for (i, turn, r) in placed {
                let c = &mut self.copies[i];
                c.turn = turn;
                c.plate = Some(id);
                c.xy = if center {
                    [r.x + (x + w - bounds[0]) / 2, r.y + (y + h - bounds[1]) / 2]
                } else {
                    [r.x, r.y]
                };
            }
            pending.retain(|&(_, _, _, i)| self.copies[i].plate.is_none());
        }
    }
    /// Independent of packing: compare uninflated extents at the final lower left.
    pub fn errors(&self, s: &Stock, only: Option<u32>) -> Vec<String> {
        if let Err(e) = self.check() {
            return vec![e];
        }
        if !self.matches(s, &self.document, self.revision) {
            return vec!["Stale geometry · review source".into()];
        }
        let mut errors = vec![];
        if s.coupon
            && self
                .copies
                .iter()
                .any(|c| c.extra || !c.included || c.plate != self.copies[0].plate)
        {
            errors.push("Keep exactly the four approved specimens together".into())
        }
        let mut any = false;
        for c in self
            .copies
            .iter()
            .filter(|c| c.included && (only.is_none() || c.plate == only))
        {
            let p = s.part(c).unwrap();
            let id = c.id;
            if c.plate.is_none() {
                errors.push(format!("#{id} unplaced: {}", p.reason(c, &self.profile)));
            } else {
                any = true;
            }
        }
        if !any {
            errors.push("No placed copies".into())
        }
        for &plate in &self.plates {
            if only.is_none_or(|id| id == plate) {
                for v in self.violations(s, plate, [0.; 2]) {
                    let ids = v
                        .copies
                        .iter()
                        .map(|id| format!("#{id}"))
                        .collect::<Vec<_>>()
                        .join(" and ");
                    errors.push(format!("Plate {plate} · {ids}: {}", v.reason))
                }
            }
        }
        errors
    }

    // Keep pairwise differences exact: a common translation cancels out.
    fn violations(&self, s: &Stock, plate: u32, shift_mm: [f64; 2]) -> Vec<Violation> {
        let mut errors = vec![];
        let [left, bottom, w, h] = self.profile.usable();
        let [dx, dy] = shift_mm.map(|v| v * 1000.);
        const EPS: f64 = 1e-5; // µm, same 1e-8 mm numerical budget as export
        let mut seen: Vec<(u32, [i64; 4])> = Vec::new();
        for c in self.copies.iter().filter(|c| c.plate == Some(plate)) {
            let p = s.part(c).unwrap();
            let id = c.id;
            let [x, y] = c.xy;
            let [a, b] = p.extent(c.turn);
            let (l, r, d, t) = (
                x as f64 + dx,
                (x + a) as f64 + dx,
                y as f64 + dy,
                (y + b) as f64 + dy,
            );
            let issue = |reason: &str| Violation {
                copies: vec![id],
                reason: reason.into(),
            };
            if p.restricted || p.size[2] > self.profile.bed[2] {
                errors.push(issue(p.reason(c, &self.profile)))
            }
            if l + EPS < left as f64
                || d + EPS < bottom as f64
                || r > (left + w) as f64 + EPS
                || t > (bottom + h) as f64 + EPS
            {
                errors.push(issue("outside usable bed"))
            }
            for (n, &[u, v, i, j]) in self.profile.keepouts.iter().enumerate() {
                if r > u as f64 + EPS
                    && (u + i) as f64 > l + EPS
                    && t > v as f64 + EPS
                    && (v + j) as f64 > d + EPS
                {
                    errors.push(issue(&format!("intersects exclusion {}", n + 1)))
                }
            }
            let g = self.profile.gap;
            for &(other, [u, v, i, j]) in &seen {
                if x + a + g > u && u + i + g > x && y + b + g > v && v + j + g > y {
                    errors.push(Violation {
                        copies: vec![other, id],
                        reason: "collision or insufficient gap".into(),
                    })
                }
            }
            seen.push((id, [x, y, a, b]));
        }
        errors
    }

    /// Assume one geometry-only import per nonempty plate onto the same physical
    /// bed. Only the objects move; all profile constraints stay fixed.
    pub fn import_check(&self, s: &Stock, only: Option<u32>) -> ImportCheck {
        let mut check = ImportCheck {
            status: ImportStatus::InvalidSource,
            source_errors: self.errors(s, only),
            plates: vec![],
        };
        if self.check().is_err() || !self.matches(s, &self.document, self.revision) {
            return check;
        }
        for &plate in &self.plates {
            if only.is_some_and(|id| id != plate) {
                continue;
            }
            let mut lo = [f64::INFINITY; 2];
            let mut hi = [f64::NEG_INFINITY; 2];
            for c in self.copies.iter().filter(|c| c.plate == Some(plate)) {
                let part = s.part(c).unwrap();
                let a = rotate(part.low, c.turn);
                let b = rotate(part.high, c.turn);
                // matrix() seats rotated minima at xy, even for off-origin solids.
                for j in 0..2 {
                    lo[j] = lo[j].min(mm(c.xy[j]));
                    hi[j] = hi[j].max(mm(c.xy[j]) + (a[j] - b[j]).abs());
                }
            }
            if !lo[0].is_finite() {
                continue;
            }
            let shift_mm = std::array::from_fn(|j| (mm(self.profile.bed[j]) - lo[j] - hi[j]) / 2.);
            check.plates.push(Prediction {
                plate,
                shift_mm,
                violations: self.violations(s, plate, shift_mm),
            });
        }
        if check.source_errors.is_empty() {
            check.status = if check.hazardous(only) {
                ImportStatus::ImportRisk
            } else {
                ImportStatus::NoRiskDetected
            };
        }
        check
    }
}
