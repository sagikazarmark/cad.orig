use crate::document::{Op, Result, Step};
use cadrum::{Boolean, DVec3 as V, Edge, Mesh, Solid, SurfaceKind, Tessellation};
use serde_json::{Value, json};

fn rounded(w: f64, d: f64, h: f64, r: f64) -> std::result::Result<Solid, cadrum::Error> {
    let c = V::new(w / 2. - r, d / 2. - r, 0.);
    let mut wire = vec![];
    let dirs = [V::X, V::Y, -V::X, -V::Y, V::X];
    for pair in dirs.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let o = (a + b) * c;
        wire.push(Edge::line((a - b) * c + a * r, o + a * r)?);
        wire.push(Edge::arc_3pts(
            o + a * r,
            o + (a + b).normalize() * r,
            o + b * r,
        )?);
    }
    Solid::extrude(&wire, V::Z * h)
}

fn vertical(s: &Solid) -> Vec<&Edge> {
    let mut edges: Vec<_> = s
        .iter_edge()
        .filter(|e| {
            let v = e.end_point() - e.start_point();
            v.z.abs() > 1e-6
                && v.truncate().length() < 1e-6
                && e.start_tangent().normalize().z.abs() > 1. - 1e-9
        })
        .collect();
    edges.sort_by(|a, b| {
        let (p, q) = (a.start_point(), b.start_point());
        p.x.total_cmp(&q.x).then(p.y.total_cmp(&q.y))
    });
    edges
}
fn require(n: usize, want: usize) -> Result<()> {
    match n {
        n if n == want => Ok(()),
        0 => Err("ref.missing".into()),
        _ => Err(format!("ref.ambiguous wanted {want} got {n}")),
    }
}
pub fn construct(step: &Step, deps: &[&Solid], calls: &mut usize) -> Result<Solid> {
    let p = &step.args;
    let id = &step.f.id;
    let error = |e: cadrum::Error| format!("build.kernel {id} {e:?}");
    *calls += 1;
    Ok(match step.f.op {
        Op::Box(..) => Solid::cube(
            V::new(-p[0] / 2., -p[1] / 2., 0.),
            V::new(p[0] / 2., p[1] / 2., p[2]),
        ),
        Op::Round(..) => {
            *calls += 8;
            rounded(p[0], p[1], p[2], p[3]).map_err(error)?
        }
        Op::Fillet(..) => {
            let edges = vertical(deps[0]);
            require(edges.len(), 4).map_err(|s| format!("{s} {id}"))?;
            deps[0].fillet_edges(p[0], edges).map_err(error)?
        }
        Op::Drill(..) => {
            *calls += 1;
            Solid::cylinder(p[0] / 2., V::Z * (p[1] + 2.)).translate(-V::Z)
        }
        Op::Pattern(_, _, _, _, true) => {
            *calls -= 1;
            deps[0].shallow()
        }
        Op::Pattern(..) | Op::Bore(..) => {
            let signs: &[(f64, f64)] = if matches!(step.f.op, Op::Bore(..)) {
                &[(1., 1.)]
            } else {
                &[(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)]
            };
            let tools: Vec<_> = signs
                .iter()
                .map(|(x, y)| deps[1].shallow().translate(V::new(x * p[0], y * p[1], 0.)))
                .collect();
            *calls += tools.len();
            tools
                .iter()
                .fold(Boolean::from(deps[0]), |b, t| b - t)
                .build()
                .map_err(error)?
        }
        Op::Turn(..) => deps[0].shallow().rotate_z(p[0].to_radians()),
        Op::Move(..) => deps[0].shallow().translate(V::X * p[0]),
        Op::Common(..) => (deps[0] * deps[1]).build().map_err(error)?,
    })
}
pub fn mesh(s: &Solid) -> Mesh {
    Solid::mesh(
        [s],
        Tessellation {
            deflection_linear: 0.025,
            deflection_angular: 0.12,
            relative_linear: false,
        },
    )
    .unwrap()
}
pub fn step(s: &Solid) -> Vec<u8> {
    let mut v = vec![];
    Solid::write_step([s], &mut v, Default::default()).unwrap();
    v
}
fn top(s: &Solid, z: f64) -> Vec<u64> {
    s.iter_face()
        .filter(|f| {
            f.surface().is_some_and(|p| {
                matches!(p.kind, SurfaceKind::Plane)
                    && (p.origin.z - z).abs() < 1e-6
                    && f.project(f.center()).1.z > 1. - 1e-9
            })
        })
        .map(|f| f.id())
        .collect()
}
pub fn probe() -> Value {
    let a = Solid::cube(V::ZERO, V::splat(10.));
    let sphere = Solid::sphere(2.);
    let cone = Solid::cone(2., 1., V::Z * 5.);
    let chamfer = a.chamfer_edges(1., vertical(&a)).unwrap();
    let mirror = cone.mirror(V::ZERO, V::Z);
    let b = a.shallow().translate(V::X * 6.);
    let union = (&a + &b).build().unwrap();
    let common = (&a * &b).build().unwrap();
    assert!((union.volume() - 1600.).abs() < 1e-6 && (common.volume() - 400.).abs() < 1e-6);
    assert!(mirror.center().z < 0. && sphere.volume() > 30. && chamfer.volume() < 1000.);
    // Slot down to z=6: split the top, keep one solid.
    let slot = Solid::cube(V::new(4., -1., 6.), V::new(6., 11., 11.));
    let split = (&a - &slot).build().unwrap();
    let old = top(&a, 10.);
    let new = top(&split, 10.);
    require(old.len(), 1).unwrap();
    require(new.len(), 2).unwrap();
    let images = split
        .iter_history()
        .filter(|[out, src]| old.contains(src) && new.contains(out))
        .count();
    let restored = (&split + &Solid::cube(V::new(4., 0., 5.), V::new(6., 10., 10.)))
        .build()
        .unwrap();
    let cleaned = restored.clean().unwrap();
    let merged = top(&cleaned, 10.);
    let before = top(&restored, 10.);
    let sources = cleaned
        .iter_history()
        .filter(|[out, src]| merged.contains(out) && before.contains(src))
        .count();
    let data = step(&split);
    let imported = Solid::read_step(&mut data.as_slice(), Default::default()).unwrap();
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].iter_history().count(), 0);
    let fillet = a.fillet_edges(1., vertical(&a)).unwrap();
    let corner = |s: &Solid| {
        vertical(s)
            .iter()
            .filter(|e| e.start_point().truncate().length() < 1e-6)
            .count()
    };
    assert_eq!((corner(&a), corner(&fillet)), (1, 0));
    for w in [100., 120.] {
        let box_ = Solid::cube(V::new(-w / 2., -30., 0.), V::new(w / 2., 30., 5.));
        require(vertical(&box_).len(), 4).unwrap();
        assert!(require(vertical(&box_).len(), 1).is_err());
    }
    let m = mesh(&split);
    assert_eq!(m.face_ids.len() * 3, m.indices.len());
    assert!(
        m.face_ids
            .iter()
            .all(|id| split.iter_face().filter(|f| f.id() == *id).count() == 1)
    );
    let prism = rounded(100., 60., 5., 4.).unwrap();
    let unique = prism
        .iter_face()
        .map(|f| f.id())
        .collect::<std::collections::BTreeSet<_>>();
    let pm = mesh(&prism);
    let cap_ids = |z: f64| {
        pm.indices
            .as_chunks::<3>()
            .0
            .iter()
            .zip(&pm.face_ids)
            .filter(|(tri, _)| tri.iter().all(|i| (pm.vertices[*i].z - z).abs() < 1e-6))
            .map(|(_, id)| *id)
            .collect::<std::collections::BTreeSet<_>>()
    };
    let caps = [cap_ids(0.), cap_ids(5.)];
    assert!(caps.iter().all(|s| s.len() == 1));
    let moved = prism.shallow().translate(V::X * 5.);
    let merged_boolean = (&prism + &moved).build().unwrap();
    let painted = merged_boolean.iter_history().count();
    json!({"prism_faces":prism.iter_face().count(),"unique_ids":unique.len(),
        "caps_distinct":caps[0]!=caps[1],"union_pairs":painted,
        "sphere":sphere.volume(),"cone":cone.volume(),"mirror_z":mirror.center().z,
        "chamfer":chamfer.volume(),"union":union.volume(),"common":common.volume(),
        "box_edges":a.iter_edge().count(),"slot_top":[old.len(),new.len()],"slot_history":images,
        "merge_top":[before.len(),merged.len()],"clean_history":sources,
        "single_top":require(new.len(),1).unwrap_err(),"corner":require(corner(&fillet),1).unwrap_err(),
        "fillet_pairs":fillet.iter_history().count(),"step_pairs":imported[0].iter_history().count(),
        "triangle_join":m.face_ids.len(),"shallow_same_face":top(&b,10.)==old})
}
