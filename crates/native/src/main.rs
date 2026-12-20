mod host;
mod paint;

use dioxus::prelude::*;
use preview::{Hit, Orientation, Pose, Projection, Scene};
use std::{cell::RefCell, rc::Rc, time::Instant};

type Shared = Rc<RefCell<Lab>>;
const PROJECTION: [Projection; 2] = [Projection::Perspective, Projection::Orthographic];
const HOME: [Orientation; 2] = [Orientation::Isometric, Orientation::Top];

struct Lab {
    name: &'static str,
    gap: &'static str,
    revision: u32,
    scene: Scene,
    selected: Option<Hit>,
    pose: [Pose; 2],
    edges: bool,
    error: Option<String>,
    paints: u64,
    draws: u64,
}

fn generate(name: &str, gap: &str, revision: u32) -> Result<Scene, String> {
    let start = Instant::now();
    let gauge = model::generate(name, gap, revision, || {
        start.elapsed().as_secs_f64() * 1000.
    })
    .map_err(|e| e.to_string())?;
    let packet = gauge.packet;
    eprintln!(
        "generate rev={revision} model={name} gap_mm={gap} triangles={} bounds={:?} elapsed_ms={:.2}",
        packet.faces.len(),
        packet.bounds,
        start.elapsed().as_secs_f64() * 1000.
    );
    Ok(Scene::single(packet))
}

impl Lab {
    fn new() -> Result<Self, String> {
        Ok(Self {
            name: "nuc7",
            gap: "0.30",
            revision: 1,
            scene: generate("nuc7", "0.30", 1)?,
            selected: None,
            pose: HOME.map(Pose::oriented),
            edges: true,
            error: None,
            paints: 0,
            draws: 0,
        })
    }

    fn rebuild(&mut self, switch: bool) {
        let name = match (switch, self.name) {
            (true, "nuc7") => "nuc8",
            (true, _) => "nuc7",
            _ => self.name,
        };
        let gap = match (switch, self.gap) {
            (false, "0.30") => "0.60",
            (false, _) => "0.30",
            _ => self.gap,
        };
        match generate(name, gap, self.revision + 1) {
            Ok(scene) => {
                self.name = name;
                self.gap = gap;
                self.scene = scene;
                self.revision += 1;
                self.selected = None;
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn pick(&mut self, index: usize, aspect: f32, x: f32, y: f32) {
        let camera = self.pose[index].view(&self.scene, aspect, PROJECTION[index]);
        self.selected = self.scene.pick(&camera, x, y);
        eprintln!("pick view={index} uv={x:.4},{y:.4} hit={:?}", self.selected);
    }
}

fn main() -> Result<(), String> {
    host::run(Rc::new(RefCell::new(Lab::new()?)))
}

#[test]
fn rebuild_clears_hits_and_keeps_cameras() {
    let mut lab = Lab::new().unwrap();
    lab.pose[0].wheel(-100.);
    let cameras = lab.pose;
    for (revision, width) in [(1, 123.6), (2, 125.6), (3, 126.2)] {
        if revision != 1 {
            lab.rebuild(revision == 2);
        }
        assert!(lab.error.is_none());
        assert!(lab.selected.is_none());
        assert_eq!(lab.pose, cameras);
        let [lo, hi] = lab.scene.bounds();
        assert!((hi[0] - lo[0] - width).abs() < 0.01);
        lab.pick(1, 1., 0.5, 0.25);
        let hit = lab.selected.unwrap();
        assert_eq!(hit.revision, revision);
        assert!((hit.position[2] - 5.).abs() < 0.01);
    }
}

fn app() -> Element {
    let lab = consume_context::<Shared>();
    let left = paint::use_view(lab.clone(), 0);
    let right = paint::use_view(lab.clone(), 1);
    let state = lab.borrow();
    let title = format!(
        "{}   /   {} mm per side   /   rev {}",
        state.name.to_uppercase(),
        state.gap,
        state.revision
    );
    let status = match (&state.error, state.selected) {
        (Some(message), _) => message.clone(),
        (_, Some(hit)) => {
            let [x, y, z] = hit.position;
            format!(
                "Face {}   /   X {x:.2}   Y {y:.2}   Z {z:.2} mm",
                hit.face.0
            )
        }
        _ => "Click a face in either view".to_string(),
    };
    drop(state);
    let action = |apply: fn(&mut Lab)| {
        let lab = lab.clone();
        let update = dioxus_core::schedule_update();
        move |_: MouseEvent| {
            apply(&mut lab.borrow_mut());
            update();
        }
    };
    let button = "padding:8px 14px; background:#bde7e8; color:#10344a; border:0; font-size:15px;";
    rsx! {
        div {style:"padding:16px; background:#e9f1f3; color:#10344a; font-size:16px;",
            div {style:"font-size:21px; font-weight:bold; height:40px;", "Fit Lab    /    {title}"}
            div {style:"display:flex; gap:10px; height:36px;",
                button {style:button, onclick:action(|s| s.rebuild(true)), "Switch gauge"}
                button {style:button, onclick:action(|s| s.rebuild(false)), "Change gap"}
                button {style:button, onclick:action(|s| s.pose.iter_mut().for_each(Pose::fit)), "Fit both"}
                button {style:button, onclick:action(|s| s.pose = HOME.map(Pose::oriented)), "Reset views"}
                button {style:button, onclick:action(|s| s.edges = !s.edges), "Edges"}
            }
            div {style:"display:flex; gap:12px; margin-top:16px; height:32px;",
                div {style:"width:calc(50vw - 30px);", "Perspective"}
                div {style:"width:calc(50vw - 30px);", "Orthographic"}
            }
            div {style:"display:flex; gap:12px;",
                div {style:"display:grid; overflow:hidden; width:calc(50vw - 30px); height:calc(100vh - 252px);",
                    canvas {style:"display:block; width:100%; height:100%;", "data-view":"0", "src":"{left}"}
                }
                div {style:"display:grid; overflow:hidden; width:calc(50vw - 30px); height:calc(100vh - 252px);",
                    canvas {style:"display:block; width:100%; height:100%;", "data-view":"1", "src":"{right}"}
                }
            }
            div {style:"margin-top:12px; font-weight:bold; height:30px;", "{status}"}
            div {"Drag to orbit   /   Shift-drag to pan   /   Scroll to zoom   /   Click background to clear"}
        }
    }
}
