//! Closed experimental language. One output port per feature.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap as Map, BTreeSet as Set};

pub type Result<T> = std::result::Result<T, String>;
type Id = String;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Doc {
    pub experimental: u8,
    pub parameters: Vec<Parameter>,
    pub history: Vec<Feature>,
    pub roots: Vec<Id>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub id: Id,
    pub expr: Expr,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Expr {
    Mm(f64),
    Deg(f64),
    Scalar(f64),
    Add(Id, Id),
    Sub(Id, Id),
    Mul(Id, Id),
    Div(Id, Id),
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Feature {
    pub id: Id,
    pub label: String,
    pub op: Op,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Box(Id, Id, Id),
    Round(Id, Id, Id, Id),
    Fillet(Id, Id),
    Drill(Id, Id),
    Pattern(Id, Id, Id, Id, bool),
    Bore(Id, Id, Id, Id),
    Turn(Id, Id),
    Move(Id, Id),
    Common(Id, Id),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Mm,
    Deg,
    Scalar,
}
type Quantity = (Unit, f64);
#[derive(Clone, Copy, Debug)]
pub enum Port {
    Body(f64, f64, f64, f64),
    Tool(f64, f64),
    Solid,
}
#[derive(Clone, Debug)]
pub struct Step<'a> {
    pub f: &'a Feature,
    pub deps: Vec<&'a str>,
    pub args: Vec<f64>,
    pub port: Port,
}

fn resolve<'a>(
    id: &'a str,
    defs: &Map<&'a str, &'a Expr>,
    seen: &mut Set<&'a str>,
    values: &mut Map<&'a str, Quantity>,
) -> Result<Quantity> {
    if let Some(q) = values.get(id) {
        return Ok(*q);
    }
    if !seen.insert(id) {
        return Err(format!("param.cycle {id}"));
    }
    use Expr::*;
    let e = defs.get(id).ok_or_else(|| format!("param.missing {id}"))?;
    let (u, v) = match e {
        Mm(x) => (Unit::Mm, *x),
        Deg(x) => (Unit::Deg, *x),
        Scalar(x) => (Unit::Scalar, *x),
        Add(a, b) | Sub(a, b) | Mul(a, b) | Div(a, b) => {
            let (l, x) = resolve(a, defs, seen, values)?;
            let (r, y) = resolve(b, defs, seen, values)?;
            match e {
                Add(..) if l == r => (l, x + y),
                Sub(..) if l == r => (l, x - y),
                Mul(..) if r == Unit::Scalar => (l, x * y),
                Mul(..) if l == Unit::Scalar => (r, x * y),
                Div(..) if y == 0. => return Err(format!("param.zero {id}")),
                Div(..) if r == Unit::Scalar => (l, x / y),
                Div(..) if l == r => (Unit::Scalar, x / y),
                _ => return Err(format!("param.units {id} {l:?} {r:?}")),
            }
        }
    };
    if !v.is_finite() || v.abs() > 10000. {
        return Err(format!("param.range {id}"));
    }
    seen.remove(id);
    values.insert(id, (u, v));
    Ok((u, v))
}

impl Op {
    fn inputs(&self) -> (Vec<&str>, Vec<&str>) {
        use Op::*;
        match self {
            Box(w, d, h) => (vec![], vec![w, d, h]),
            Round(w, d, h, r) => (vec![], vec![w, d, h, r]),
            Drill(d, h) => (vec![], vec![d, h]),
            Fillet(a, r) | Turn(a, r) | Move(a, r) => (vec![a], vec![r]),
            Pattern(a, b, x, y, _) | Bore(a, b, x, y) => (vec![a, b], vec![x, y]),
            Common(a, b) => (vec![a, b], vec![]),
        }
    }
}

pub fn read(s: &str) -> Result<Doc> {
    if s.len() > 1048576 {
        return Err("doc.budget".into());
    }
    let d: Doc = serde_json::from_str(s).map_err(|e| format!("doc.syntax {e}"))?;
    d.compile(false)?;
    Ok(d)
}
impl Doc {
    pub fn compile(&self, ordered: bool) -> Result<Vec<Step<'_>>> {
        if self.experimental != 1 {
            return Err("doc.version".into());
        }
        if self.history.len() > 128
            || self.parameters.len() > 64
            || self.roots.is_empty()
            || self.roots.len() > 32
            || serde_json::to_vec_pretty(self).unwrap().len() > 1048576
        {
            return Err("doc.budget".into());
        }
        let mut ids = Set::new();
        for id in self
            .parameters
            .iter()
            .map(|p| &p.id)
            .chain(self.history.iter().map(|f| &f.id))
        {
            if id.is_empty()
                || id.len() > 32
                || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            {
                return Err("doc.id".into());
            }
            if !ids.insert(id) {
                return Err(format!("doc.duplicate {id}"));
            }
        }
        let defs: Map<_, _> = self
            .parameters
            .iter()
            .map(|p| (p.id.as_str(), &p.expr))
            .collect();
        let mut values = Map::new();
        for id in defs.keys() {
            resolve(id, &defs, &mut Set::new(), &mut values)?;
        }
        let mut ports = Map::new();
        let mut todo: Vec<_> = self.history.iter().collect();
        if !ordered {
            todo.sort_by_key(|f| &f.id);
        }
        for f in &todo {
            if f.label.len() > 128 {
                return Err(format!("doc.label {}", f.id));
            }
            for id in f.op.inputs().0 {
                if !todo.iter().any(|g| g.id == id) {
                    return Err(format!("ref.missing {} {id}", f.id));
                }
            }
        }
        let mut steps = vec![];
        while !todo.is_empty() {
            let pos = todo
                .iter()
                .position(|f| f.op.inputs().0.iter().all(|id| ports.contains_key(id)))
                .ok_or_else(|| format!("feature.cycle {}", todo[0].id))?;
            if ordered && pos != 0 {
                return Err(format!("history.forward {}", todo[0].id));
            }
            let f = todo.remove(pos);
            let (deps, params) = f.op.inputs();
            let err = |code: &str| format!("{code} {}", f.id);
            let mut args = vec![];
            for p in params {
                let &(unit, x) = values
                    .get(p)
                    .ok_or_else(|| format!("param.missing {} {p}", f.id))?;
                let want = if matches!(f.op, Op::Turn(..)) {
                    Unit::Deg
                } else {
                    Unit::Mm
                };
                if unit != want {
                    return Err(format!("param.units {} {p} {want:?} {unit:?}", f.id));
                }
                args.push(x);
            }
            use Op::*;
            use Port::*;
            let input: Vec<_> = deps.iter().map(|id| ports[id]).collect();
            let port = match (&f.op, input.as_slice(), args.as_slice()) {
                (Box(..) | Round(..), [], [w, d, h, rest @ ..]) => {
                    if [*w, *d, *h]
                        .into_iter()
                        .any(|x| !(0.1..=1000.).contains(&x))
                    {
                        return Err(err("shape.size"));
                    }
                    let r = rest.first().copied().unwrap_or_default();
                    if !rest.is_empty() && (r < 0.05 || 2. * r + 0.01 >= w.min(*d)) {
                        return Err(err("shape.radius"));
                    }
                    Body(*w, *d, *h, r)
                }
                (Fillet(..), [Body(w, d, h, 0.)], [r]) => {
                    if *r < 0.05 || 2. * r + 0.01 >= w.min(*d) {
                        return Err(err("shape.radius"));
                    }
                    Body(*w, *d, *h, *r)
                }
                (Drill(..), [], [diam, h]) if *diam >= 0.1 && *h >= 0.1 => Tool(diam / 2., *h),
                (Pattern(..) | Bore(..), [Body(w, d, h, r), Tool(rad, z)], [x, y]) => {
                    let gap = rad + 0.01;
                    if z != h
                        || x.abs() + gap > w / 2. - r
                        || y.abs() + gap > d / 2. - r
                        || (matches!(f.op, Pattern(..)) && (*x < gap || *y < gap))
                    {
                        return Err(err("shape.holes"));
                    }
                    Solid
                }
                (Move(..) | Turn(..), [Body(..) | Solid], _)
                | (Common(..), [Body(..) | Solid, Body(..) | Solid], _) => Solid,
                _ => return Err(err("port.type")),
            };
            ports.insert(f.id.as_str(), port);
            steps.push(Step {
                f,
                deps,
                args,
                port,
            });
        }
        let mut roots = Set::new();
        for id in &self.roots {
            if !roots.insert(id)
                || !matches!(ports.get(id.as_str()), Some(Port::Body(..) | Port::Solid))
            {
                return Err(format!("root.invalid {id}"));
            }
        }
        Ok(steps)
    }
}
