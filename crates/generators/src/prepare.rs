//! Portable manufacturing state. All persisted distances are integer µm.
use crate::packing::{Rect, fit};
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::BTreeSet};

#[cfg(feature = "kernel")]
pub mod kernel;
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
        let [_, _, w, h] = p.usable();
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
            "Awaiting placement or heuristic found no space"
        }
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
        let mut next = self.clone();
        next.copies.retain_mut(|c| {
            if let Some(p) = s
                .parts
                .iter()
                .find(|p| p.occurrence == c.occurrence && p.geometry == c.geometry)
            {
                c.definition = p.definition.clone();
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
        let mut next = self.clone();
        next.pack(s, only);
        *self = next;
        Ok(())
    }
    fn pack(&mut self, s: &Stock, only: Option<u32>) {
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
                pending.push((Reverse((a * b, a.max(b))), c.occurrence.clone(), c.id, i))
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
                if let Some((turn, r)) = fit(bed, &used, &sizes) {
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
        let [left, bottom, w, h] = self.profile.usable();
        let mut seen = Vec::new();
        for c in self
            .copies
            .iter()
            .filter(|c| c.included && (only.is_none() || c.plate == only))
        {
            let p = s.part(c).unwrap();
            let id = c.id;
            let Some(plate) = c.plate else {
                errors.push(format!("#{id} unplaced: {}", p.reason(c, &self.profile)));
                continue;
            };
            let [x, y] = c.xy;
            let [a, b] = p.extent(c.turn);
            if p.restricted || p.size[2] > self.profile.bed[2] {
                errors.push(format!("#{id}: {}", p.reason(c, &self.profile)))
            }
            if x < left || y < bottom || x + a > left + w || y + b > bottom + h {
                errors.push(format!("#{id} outside usable bed"))
            }
            let hits = |[u, v, i, j]: [i64; 4], d: i64| {
                x + a + d > u && u + i + d > x && y + b + d > v && v + j + d > y
            };
            if self.profile.keepouts.iter().any(|&r| hits(r, 0)) {
                errors.push(format!("#{id} intersects exclusion"))
            }
            for &(other, q, r) in &seen {
                if plate == q && hits(r, self.profile.gap) {
                    errors.push(format!("#{other} and #{id}: collision or insufficient gap"))
                }
            }
            seen.push((id, plate, [x, y, a, b]));
        }
        if seen.is_empty() {
            errors.push("No placed copies".into())
        }
        errors
    }
}
