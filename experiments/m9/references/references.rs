//! M9.0: synthetic, complete edge relations, not a kernel history API.
//! Run with rustc --edition=2021 --test (see README.md).

use Corner::*;
use Error::*;
use Parent::Outside;

const EPS_MM: f64 = 0.0001;
const MAX_EDGES: usize = 64;
const MAX_PARENTS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Corner {
    A,
    B,
    C,
    D,
}

// One part, one +Z plate and one pocket result. IDs stand for authored
// links, not display positions. Replacement must allocate a fresh incarnation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Producer {
    pocket: u16,
    profile: u16,
    incarnation: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    producer: Producer,
    corner: Corner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edit {
    Plain,
    Suppress,
    RemoveCorner,
    Notch,
    Refill,
    Duplicate,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Plate {
    width: f64,
    producer: Producer,
    edit: Edit,
}

const BASE: Plate = Plate {
    width: 80.0,
    producer: Producer {
        pocket: 3,
        profile: 1,
        incarnation: 1,
    },
    edit: Edit::Plain,
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    x: f64,
    y: f64,
    low: f64,
    high: f64,
}

impl Line {
    fn matches(self, other: Self) -> bool {
        (self.x - other.x).abs() <= EPS_MM
            && (self.y - other.y).abs() <= EPS_MM
            && (self.low - other.low).abs() <= EPS_MM
            && (self.high - other.high).abs() <= EPS_MM
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Parent {
    Outside(Corner),
    Filler,
}

#[derive(Clone, Debug)]
struct Edge {
    line: Line,
    // One entry per contributing input edge, even for equal ancestral roles.
    // An empty list means unavailable evidence, never proof of deletion.
    parents: Vec<Parent>,
}

struct Output {
    plate: Plate,
    edges: Vec<Edge>,
}

impl Plate {
    fn key(self, corner: Corner) -> Key {
        Key {
            producer: self.producer,
            corner,
        }
    }

    fn expected(self, corner: Corner) -> Line {
        let x = if matches!(corner, B | C) {
            self.width
        } else {
            0.0
        };
        let y = if matches!(corner, C | D) { 50.0 } else { 0.0 };
        Line {
            x,
            y,
            low: 0.0,
            high: 6.0,
        }
    }

    // Fixture oracle supplies only the relevant vertical edges. The pocket
    // bypass has the same exterior lines, so geometry cannot prove ownership.
    fn build(self) -> Output {
        let mut edges = Vec::new();
        for corner in [A, B, C, D] {
            let line = self.expected(corner);
            let edge = Edge {
                line,
                parents: vec![Outside(corner)],
            };
            match (corner, self.edit) {
                (C, Edit::RemoveCorner) => {}
                (C, Edit::Duplicate) => {
                    edges.push(edge.clone());
                    edges.push(edge);
                }
                (C, Edit::Notch | Edit::Refill) => {
                    // Mill away C between Z2 and Z4. Fill that gap and unify
                    // collinear edges: one full line, three immediate parents.
                    let lower = Edge {
                        line: Line { high: 2.0, ..line },
                        ..edge.clone()
                    };
                    let upper = Edge {
                        line: Line { low: 4.0, ..line },
                        ..edge
                    };
                    if self.edit == Edit::Notch {
                        edges.extend([lower, upper]);
                    } else {
                        let mut parents = lower.parents;
                        parents.push(Parent::Filler);
                        parents.extend(upper.parents);
                        edges.push(Edge { line, parents });
                    }
                }
                _ => edges.push(edge),
            }
        }
        Output { plate: self, edges }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Error {
    Limit,
    InvalidGeometry,
    MissingProducer,
    Replaced,
    Suppressed,
    Unverified,
    MissingEdge,
    Split,
    Merged,
    Ambiguous(usize),
    WrongSupport,
    StalePick,
    BadJoin,
    ReusedEdge,
    StaleCommand,
}

impl Output {
    fn check(&self) -> Result<(), Error> {
        if self.edges.len() > MAX_EDGES || self.edges.iter().any(|e| e.parents.len() > MAX_PARENTS)
        {
            return Err(Limit);
        }
        if !(20.0..=1000.0).contains(&self.plate.width)
            || self.edges.iter().any(|e| {
                let Line { x, y, low, high } = e.line;
                ![x, y, low, high].iter().all(|v| v.is_finite()) || high <= low
            })
        {
            return Err(InvalidGeometry);
        }
        if self.edges.iter().any(|e| e.parents.is_empty()) {
            return Err(Unverified);
        }
        Ok(())
    }

    // Return a slot scoped to this output only. Count all descendants BEFORE
    // checking the nominal support; a short child must not disappear in a filter.
    fn resolve(&self, key: Key) -> Result<usize, Error> {
        self.check()?;
        if self.plate.producer.pocket != key.producer.pocket {
            return Err(MissingProducer);
        }
        if self.plate.producer != key.producer {
            return Err(Replaced);
        }
        if self.plate.edit == Edit::Suppress {
            return Err(Suppressed);
        }
        let mut hits = Vec::new();
        for (i, edge) in self.edges.iter().enumerate() {
            if edge.parents.contains(&Outside(key.corner)) {
                if edge.parents.len() != 1 {
                    return Err(Merged);
                }
                hits.push(i);
            }
        }
        let expected = self.plate.expected(key.corner);
        match hits.as_slice() {
            [] => Err(MissingEdge),
            [i] if self.edges[*i].line.matches(expected) => Ok(*i),
            [_] => Err(WrongSupport),
            [i, j] => {
                let (a, b) = (self.edges[*i].line, self.edges[*j].line);
                let (lo, hi) = if a.low < b.low { (a, b) } else { (b, a) };
                if lo.matches(Line {
                    high: lo.high,
                    ..expected
                }) && hi.matches(Line {
                    low: hi.low,
                    ..expected
                }) && lo.high <= hi.low
                {
                    Err(Split)
                } else {
                    Err(Ambiguous(2))
                }
            }
            many => Err(Ambiguous(many.len())),
        }
    }
}

// request changes for every display generation, even within a revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ticket {
    epoch: u64,
    request: u64,
    revision: u64,
}

struct Scene {
    ticket: Ticket,
    output: Output,
    // Synthetic side-hit join: one sampled boundary side per triangle.
    // A real packet needs independent verification of this relation.
    triangles: Vec<Option<usize>>,
}

impl Scene {
    fn pick(&self, current: Ticket, hit: Ticket, triangle: usize) -> Result<Key, Error> {
        if current != self.ticket || hit != self.ticket {
            return Err(StalePick);
        }
        self.output.check()?;
        let i = self
            .triangles
            .get(triangle)
            .copied()
            .flatten()
            .ok_or(BadJoin)?;
        let edge = self.output.edges.get(i).ok_or(BadJoin)?;
        let corner = match edge.parents.as_slice() {
            [Outside(corner)] => *corner,
            [] | [Parent::Filler] => return Err(Unverified),
            _ => return Err(Merged),
        };
        let key = self.output.plate.key(corner);
        if self.output.resolve(key)? != i {
            return Err(BadJoin);
        }
        Ok(key)
    }
}

// Simulate staging one batch against a revision, not a second history.
// Only source and two keys survive. A failed operation identifies its consumer.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Design {
    plate: Plate,
    fillet: Key,
    chamfer: Key,
}

const INITIAL: Design = Design {
    plate: BASE,
    fillet: Key {
        producer: BASE.producer,
        corner: A,
    },
    chamfer: Key {
        producer: BASE.producer,
        corner: C,
    },
};

impl Design {
    fn replay(self, reverse: bool) -> Result<[Line; 2], (&'static str, Error)> {
        let mut output = self.plate.build();
        if reverse {
            output.edges.reverse();
        }
        let a = output.resolve(self.fillet).map_err(|e| ("fillet", e))?;
        let c = output.resolve(self.chamfer).map_err(|e| ("chamfer", e))?;
        if a == c {
            return Err(("chamfer", ReusedEdge));
        }
        Ok([output.edges[a].line, output.edges[c].line])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Accepted {
    revision: u64,
    design: Design,
}

impl Accepted {
    fn apply(&mut self, expected: u64, next: Design) -> Result<Design, (&'static str, Error)> {
        if self.revision != expected {
            return Err(("batch", StaleCommand));
        }
        next.replay(false)?;
        self.revision = expected.checked_add(1).ok_or(("batch", Limit))?;
        Ok(std::mem::replace(&mut self.design, next))
    }
}

#[cfg(test)]
mod tests;
