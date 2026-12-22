use crate::{document::*, kernel};
use cadrum::{Mesh, Solid};
use serde::Serialize;
use std::{collections::BTreeMap, rc::Rc};

#[derive(Default, Serialize)]
pub struct Work {
    pub hits: usize,
    pub evaluated: Vec<String>,
    pub calls: usize,
    pub meshes: usize,
    pub handles: usize,
}
#[derive(Default)]
pub struct Cache {
    entries: BTreeMap<String, Rc<Entry>>,
    order: Vec<String>,
}
pub struct Entry {
    op: Op,
    args: Vec<f64>,
    solid: Solid,
    mesh: std::cell::OnceCell<Mesh>,
}
pub type Output = Vec<(String, Rc<Entry>)>;
fn make(step: &Step, next: &Cache, work: &mut Work) -> Result<Rc<Entry>> {
    let deps: Vec<_> = step
        .deps
        .iter()
        .map(|id| &next.entries[*id].solid)
        .collect();
    work.evaluated.push(step.f.id.clone());
    let solid = kernel::construct(step, &deps, &mut work.calls)?;
    Ok(Rc::new(Entry {
        op: step.f.op.clone(),
        args: step.args.clone(),
        solid,
        mesh: Default::default(),
    }))
}
fn same(old: &Entry, step: &Step) -> bool {
    old.op == step.f.op && old.args == step.args
}

// Simple alternative: execute a tape, checkpoint each prefix.
fn tape(steps: &[Step], old: &Cache, work: &mut Work) -> Result<Cache> {
    let mut next = Cache::default();
    let mut prefix = true;
    for (i, s) in steps.iter().enumerate() {
        let id = &s.f.id;
        prefix &= old.order.get(i) == Some(id) && same(&old.entries[id], s);
        let result = if prefix {
            work.hits += 1;
            old.entries[id].clone()
        } else {
            make(s, &next, work)?
        };
        next.entries.insert(id.clone(), result);
        next.order.push(id.clone());
    }
    Ok(next)
}

// Dependencies are already in topological order. An Rc is only a local
// generation token; no OCCT pointers or ephemeral IDs cross this boundary.
fn graph(steps: &[Step], old: &Cache, work: &mut Work) -> Result<Cache> {
    let mut next = Cache::default();
    for s in steps {
        let id = &s.f.id;
        let reusable = old.entries.get(id).filter(|entry| {
            same(entry, s)
                && s.deps.iter().all(|d| {
                    old.entries
                        .get(*d)
                        .is_some_and(|e| Rc::ptr_eq(e, &next.entries[*d]))
                })
        });
        let result = if let Some(hit) = reusable {
            work.hits += 1;
            hit.clone()
        } else {
            make(s, &next, work)?
        };
        next.entries.insert(id.clone(), result);
    }
    Ok(next)
}

pub fn run(doc: &Doc, mode: &str, cache: &mut Cache, work: &mut Work) -> Result<Output> {
    let steps = doc.compile(mode == "tape")?;
    let next = match mode {
        "tape" => tape(&steps, cache, work)?,
        "graph" => graph(&steps, cache, work)?,
        "full" => {
            let mut fresh = Cache::default();
            for step in &steps {
                let built = make(step, &fresh, work)?;
                fresh.entries.insert(step.f.id.clone(), built);
            }
            fresh
        }
        _ => unreachable!(),
    };
    let mut out = vec![];
    for id in &doc.roots {
        let e = &next.entries[id];
        e.mesh.get_or_init(|| {
            work.meshes += 1;
            kernel::mesh(&e.solid)
        });
        out.push((id.clone(), e.clone()));
    }
    *cache = next;
    Ok(out)
}
impl Cache {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}
impl Entry {
    pub fn export(&self, stl: bool) -> Vec<u8> {
        if !stl {
            return kernel::step(&self.solid);
        }
        let mut v = vec![];
        self.mesh.get().unwrap().write_stl(&mut v).unwrap();
        v
    }
    fn stamp(&self) -> (i64, usize, Vec<[[i64; 3]; 3]>) {
        let mesh = self.mesh.get().unwrap();
        let q = |x: f64| (x * 1e6).round() as i64;
        let mut triangles: Vec<_> = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|tri| {
                let mut t = tri.map(|i| mesh.vertices[i].to_array().map(q));
                let j = (0..3).min_by_key(|i| t[*i]).unwrap();
                t.rotate_left(j);
                t
            })
            .collect();
        triangles.sort_unstable();
        (
            q(self.solid.volume()),
            self.solid.iter_face().count(),
            triangles,
        )
    }
}
pub fn compare(a: &Result<Output>, b: &Result<Output>) {
    match (a, b) {
        (Err(x), Err(y)) => assert_eq!(x, y),
        (Ok(x), Ok(y)) => {
            assert_eq!(x.len(), y.len());
            for ((id, e), (other, f)) in x.iter().zip(y) {
                assert_eq!(id, other);
                assert!(e.stamp() == f.stamp(), "oracle mismatch: {id}");
            }
        }
        _ => panic!(
            "error/success mismatch {:?} {:?}",
            a.as_ref().err(),
            b.as_ref().err()
        ),
    }
}
