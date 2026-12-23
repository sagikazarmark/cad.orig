use super::*;
use dioxus_viewport::{Appearance, Frame};

// Revolve a closed stepped annular section, splitting each hard edge.
fn ring(bore: f32, radius: f32) -> Mesh {
    let mut positions = vec![];
    let mut normals = vec![];
    let mut triangles = vec![];
    let mut faces = vec![];
    let section = [
        (bore, 0.),
        (radius, 0.),
        (radius, 6.),
        (radius * 0.68, 6.),
        (radius * 0.68, 3.),
        (bore, 3.),
        (bore, 0.),
    ];
    for (face, pair) in section.windows(2).enumerate() {
        let [(a, z), (b, h)] = [pair[0], pair[1]];
        let base = positions.len() as u32;
        for i in 0..96 {
            let (s, c) = (std::f32::consts::TAU * i as f32 / 96.).sin_cos();
            let radial = Vec3::new(c, s, 0.);
            let n = (radial * (h - z) - Vec3::Z * (b - a)).normalize();
            for (r, t) in pair {
                positions.push((radial * *r + Vec3::Z * *t).into());
                normals.push(n.into());
            }
            let j = base + i * 2;
            let k = base + (i + 1) % 96 * 2;
            triangles.extend([[j, k, j + 1], [j + 1, k, k + 1]]);
            faces.extend([face as u32; 2]);
        }
    }
    let mut m = Mesh::new(1, positions, normals, triangles, faces).unwrap();
    m.edges = m.feature_edges();
    m
}

fn scene() -> Geometry {
    let mut parts = vec![];
    let small = Arc::new(ring(0.65, 4.));
    for (i, (m, t)) in [
        (Arc::new(ring(3., 16.)), [0., 0., 0.]),
        (small.clone(), [-12., 0., 6.]),
        (small, [12., 0., 6.]),
    ]
    .into_iter()
    .enumerate()
    {
        let mut b = Body::new(m, InstanceId(i as u32), PartId(u32::from(i > 0)));
        b.translation = t;
        parts.push(b);
    }
    // Thin diagonal ribbon over the cavity.
    let m = Mesh::indexed(
        vec![
            [-9., -9., 7.],
            [-8.75, -9., 7.],
            [9., 9., 7.],
            [8.75, 9., 7.],
        ],
        vec![[0, 1, 2], [0, 2, 3]],
        vec![[0., 0., 1.]; 4],
    )
    .unwrap();
    parts.push(Body::new(Arc::new(m), InstanceId(3), PartId(2)));
    Scene::new(parts).unwrap().into()
}

#[component]
pub fn Compare() -> Element {
    let mesh = use_hook(scene);
    let mut camera = use_signal(|| Pose::oriented(Orientation::Isometric));
    let selection = use_signal(|| None::<Hit>);
    let mut preset = use_signal(|| "High");
    let readings = [(); 2].map(|_| use_signal(String::new));
    let submissions = [(); 2].map(|_| use_signal(|| 0u64));
    let mut edges = use_signal(|| true);
    let base = Appearance {
        views: 2,
        ..Default::default()
    };
    let studio = Appearance {
        lights: Some([0.35, 0.55, 0.22, 0.19]),
        ..base
    };
    let candidate = match preset() {
        "Light only" => studio,
        "Key shadows" => Appearance {
            directional: true,
            ..studio
        },
        "AA only" => Appearance { msaa: true, ..base },
        "Scale only" => Appearance {
            scale: 1.25,
            ..base
        },
        "Fast" => Appearance {
            scale: 0.65,
            ..base
        },
        "High" => Appearance {
            scale: 1.25,
            msaa: true,
            ..studio
        },
        _ => base,
    };
    rsx! {
        nav{
            for name in ["Fast","Light only","Key shadows","AA only","Scale only","High","Legacy"]{
                button{aria_pressed:preset()==name,onclick:move |_|preset.set(name),"{name}"}
            }
            button{onclick:move |_|edges.toggle(),"Toggle edges"}
            button{onclick:move |_|camera.set(Pose::oriented(Orientation::Isometric)),"Reset cameras"}
        }
        div{style:"display:grid;grid-template-columns:repeat(2,minmax(0,1fr));height:64vh;gap:8px",
            for (i,appearance) in [base,candidate].into_iter().enumerate(){
                section{key:"{i}",style:"grid-area:auto",
                    Viewport{mesh:mesh.clone(),camera,selection,appearance,show_edges:edges(),
                        label:if i==0{"Classic view".to_owned()}else{format!("Comparison: {}",preset())},
                        onframe:move |f:Frame|{
                            let mut text=readings[i];
                            let mut count=submissions[i];
                            count+=1;
                            text.set(format!("{}×{} · {}× AA · {:.1} MiB · {:.2} ms CPU submit",f.pixels[0],f.pixels[1],f.samples,f.targets.bytes as f64/1048576.,f.submit_ms));
                        }}
                    small{"data-submissions":submissions[i]().to_string(),
                        if i==0{"Classic"}else{"{preset}"} br{} {readings[i]()}}
                }
            }
        }
    }
}
