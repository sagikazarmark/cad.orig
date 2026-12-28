//! On-demand wireframes share world coordinates, scale and orientation.
//! The second document gets its own display worker, never an export job.
use super::*;
use preview::Scene;
use std::fmt::Write;

fn outline(scene: &Scene, axes: [usize; 2], origin: [f32; 2], scale: f32) -> Option<String> {
    let mut path = String::new();
    // Bound the optional mesh analysis and the size of the SVG on mobile.
    let mut triangles = 100_000usize;
    let mut segments = 20_000usize;
    for body in scene.bodies().iter().filter(|b| b.visible) {
        let derived;
        let edges = if body.mesh.edges.is_empty() {
            triangles = triangles.checked_sub(body.mesh.triangles.len())?;
            derived = body.mesh.feature_edges();
            &derived
        } else {
            &body.mesh.edges
        };
        segments = segments.checked_sub(edges.len())?;
        for line in edges {
            let [[x, y], [u, v]] = line.map(|p| {
                let [a, b] = axes.map(|i| {
                    body.translation[i] + (0..3).map(|k| p[k] * body.rotation[k][i]).sum::<f32>()
                });
                [(a - origin[0]) * scale, (origin[1] - b) * scale]
            });
            write!(path, "M{x:.2} {y:.2}L{u:.2} {v:.2}").ok()?;
        }
    }
    (!path.is_empty()).then_some(path)
}

fn pair(scenes: [&Scene; 2], labels: &[String; 2], axes: [usize; 2]) -> Element {
    let [a, b] = scenes.map(Scene::bounds);
    let low = axes.map(|i| a[0][i].min(b[0][i]));
    let high = axes.map(|i| a[1][i].max(b[1][i]));
    let scale = 190. / (high[0] - low[0]).max(high[1] - low[1]).max(0.001);
    let origin = [(low[0] + high[0]) / 2., (low[1] + high[1]) / 2.];
    let [Some(before), Some(after)] = scenes.map(|s| outline(s, axes, origin, scale)) else {
        return rsx! {p{role:"status","Wireframes unavailable for this mesh. Use the parameter differences above."}};
    };
    rsx! {
        div{class:"grid grid-cols-2 gap-2",
            for (name,path) in labels.iter().zip([before,after]){
                figure{class:"min-w-0",
                    svg{class:"w-full text-primary",view_box:"-100 -100 200 200",role:"img","aria-label":"{name} · projected edges",
                        path{d:path,stroke:"currentColor",stroke_width:1.35,fill:"none"}
                    }
                    figcaption{class:"break-words","{name}"}
                }
            }
        }
    }
}

#[component]
pub(super) fn Wireframes(
    desk: Desk,
    other: Design,
    current: Design,
    names: [String; 2],
) -> Element {
    let probe = cad_runtime::use_cad_engine();
    let mut view = use_signal(|| 0);
    use_effect(use_reactive(&other, move |design| {
        probe.display(design, false)
    }));
    if desk.engine.accepted_job(&current).is_none() {
        return rsx! {p{role:"status","Finish the current design to compare its accepted shape."}};
    }
    let (Some(a), Some(b)) = (
        probe.preview().filter(|_| probe.showing(&other, false)),
        desk.engine.preview(),
    ) else {
        // Subscribe even when the first scene has not arrived yet.
        return rsx! {p{role:"status","Comparison · {probe.status()}"}};
    };
    rsx! {
        div{class:"flex gap-1 my-2",
            for (i,label) in ["Top","Front","Right"].into_iter().enumerate(){
                button{class:"btn btn-sm",aria_pressed:view()==i,onclick:move |_|view.set(i),"{label}"}
            }
        }
        {pair([&a,&b],&names,[[0,1],[0,2],[1,2]][view()])}
        small{"Same scale · includes hidden edges. Check fit separately."}
    }
}
