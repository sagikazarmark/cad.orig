//! Temporary example for a disposable copy of the facade. See reentry646.mjs.
use dioxus::prelude::*;
use dioxus_viewport::{Frame, prelude::*};

fn main() {
    dioxus::web::launch::launch_cfg(app, Default::default());
}

fn app() -> Element {
    let mesh = use_hook(|| Geometry::from(Scene::single(Mesh::fixed())));
    let camera = use_signal(|| Pose::oriented(Orientation::Isometric));
    let mut second = use_signal(|| true);
    let mut count = use_signal(|| 0u32);
    let readings = [(); 2].map(|_| use_signal(|| (0u32, 0f32)));
    rsx! {
        button { onclick:move |_|second.toggle(), "Toggle second" }
        output { "{count}" }
        for i in 0..2 {
            if i==0 || second() {
                section { key:"{i}", style:"width: 540px;height: 320px;",
                    Viewport { mesh:mesh.clone(),camera,
                        onselect:move |hit:Option<Hit>| {
                            if hit.is_some() {
                                count+=1;
                                let blur=web_sys::Event::new("blur").unwrap();
                                web_sys::window().unwrap().dispatch_event(&blur).unwrap();
                            }
                        },
                        onframe:move |f:Frame| {
                            let mut reading=readings[i];
                            let n=reading.peek().0+1;
                            reading.set((n,f.pose.yaw));
                        }
                    }
                }
            }
            pre { {format!("{:?}", readings[i]())} }
        }
    }
}
