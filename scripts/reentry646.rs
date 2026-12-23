//! Temporary example for a disposable copy of the facade. See reentry646.mjs.
use dioxus::prelude::*;
use dioxus_viewport::{Appearance, Frame, prelude::*};

fn main() {
    dioxus::web::launch::launch_cfg(app, Default::default());
}

fn app() -> Element {
    let mesh = use_hook(|| Geometry::from(Scene::single(Mesh::fixed())));
    let camera = use_signal(|| Pose::oriented(Orientation::Isometric));
    let mut second = use_signal(|| true);
    let mut visible = use_signal(|| true);
    let mut count = use_signal(|| 0u32);
    let mut invalid = use_signal(|| false);
    let mut clipped = use_signal(|| false);
    let mut width = use_signal(|| true);
    let selection = use_signal(|| None::<Hit>);
    let readings = [(); 2].map(|_| use_signal(|| (0u32, 0f32)));
    let gizmo = Gizmo {
        origin: [45., 30., 19.],
        axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        snap: false,
    };
    let mut dimensions = vec![
        Dimension {
            id: 17,
            anchors: [[0., 0., 0.], [90., 0., 0.]],
            label: "Width".into(),
            editable: true,
        },
        Dimension {
            id: 18,
            anchors: [[0., 0., 0.], [0., 60., 0.]],
            label: "Depth".into(),
            editable: true,
        },
    ];
    if !width() {
        dimensions.remove(0);
    }
    let markers = vec![Marker {
        origin: [90., 60., 38.],
        axes: gizmo.axes,
        label: "Measured".into(),
    }];
    rsx! {
        button { onclick:move |_|second.toggle(), "Toggle second" }
        button { id:"fail", onclick:move |_|invalid.set(true), "Fail second" }
        button { id:"remove", onclick:move |_|width.set(false), "Remove width" }
        button { id:"clip", onclick:move |_|clipped.toggle(), "Clip" }
        button { id:"both", onclick:move |_|visible.toggle(), "Toggle both" }
        output { "{count}" }
        span { id:"selected", {selection().is_some().to_string()} }
        for i in 0..2 {
            if visible() && (i==0 || second()) {
                section { key:"{i}", style:"width: 540px;height: 320px;",
                    Viewport { mesh:mesh.clone(),camera,gizmo,selection,
                        onhover:move |hit:Option<Hit>| {
                            let name=format!("host-hover-{i}-{}",hit.is_some());
                            let event=web_sys::Event::new(&name).unwrap();
                            web_sys::window().unwrap().dispatch_event(&event).unwrap();
                        },
                        dimensions:dimensions.clone(),markers:markers.clone(),
                        ondimension:move |id:u32| {
                            let event=web_sys::Event::new(&format!("host-edit-{i}-{id}")).unwrap();
                            web_sys::window().unwrap().dispatch_event(&event).unwrap();
                        },
                        appearance:Appearance{
                            clip_z:clipped().then_some(-1.),
                            scale:if i==1 && invalid(){0.}else{1.},
                            views:2,
                            ..Default::default()
                        },
                        onerror:move |_:String| {
                            let event=web_sys::Event::new(&format!("host-error-{i}")).unwrap();
                            web_sys::window().unwrap().dispatch_event(&event).unwrap();
                        },
                        onmanipulate:move |event:Manipulation| {
                            let name=match event {
                                Manipulation::Begin=>"begin",
                                Manipulation::Move{..}=>"move",
                                Manipulation::Cancel=>"cancel",
                                Manipulation::End=>"end",
                            };
                            let event=web_sys::Event::new(&format!("host-{name}")).unwrap();
                            web_sys::window().unwrap().dispatch_event(&event).unwrap();
                        },
                        onselect:move |hit:Option<Hit>| {
                            let event=web_sys::Event::new(&format!("host-select-{i}-{}",hit.is_some())).unwrap();
                            web_sys::window().unwrap().dispatch_event(&event).unwrap();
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
                            let window=web_sys::window().unwrap();
                            let p=f.pose;
                            window.document().unwrap().set_title(&format!(
                                "{i} {} {} {} {} {}",p.yaw,p.pitch,p.zoom,p.pan[0],p.pan[1]));
                            window.dispatch_event(&web_sys::Event::new("host-frame").unwrap()).unwrap();
                        }
                    }
                }
            }
            pre { {format!("{:?}", readings[i]())} }
        }
    }
}
