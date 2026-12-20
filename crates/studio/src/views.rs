use dioxus::prelude::*;
use dioxus_viewport::*;
use serde_json::{Value, json};

#[component]
pub fn Panel(
    mesh: Geometry,
    selection: Signal<Option<Hit>>,
    whole: bool,
    edges: bool,
    #[props(default)] perspective: bool,
    #[props(default=Orientation::Isometric)] orientation: Orientation,
    camera: Option<Signal<Pose>>,
    debug: bool,
    onpick: EventHandler<Option<Hit>>,
) -> Element {
    let mut draws = use_signal(|| 0u64);
    let mut bytes = use_signal(|| 0u64);
    let mut data = use_signal(String::new);
    let mut adapter = use_signal(String::new);
    let revision = mesh.0.bodies()[0].mesh.revision;
    let triangles = mesh
        .0
        .bodies()
        .iter()
        .filter(|b| b.visible)
        .map(|b| b.mesh.triangles.len())
        .sum::<usize>();
    let projection = if perspective {
        Projection::Perspective
    } else {
        Projection::Orthographic
    };
    rsx! {
        section {"data-frame":"{data}",
            if orientation!=Orientation::Isometric{span{class:"caption","{orientation:?}"}}
            if debug {span {hidden:true,class:"adapter","{adapter}"}}
            Viewport{mesh,selection,camera,orientation,projection,whole_part:whole,show_edges:edges,
                onselect:onpick,
                onready:move |s|adapter.set(s),
                onframe:move |frame:Frame|{
                    if debug{
                        draws+=1;
                        bytes+=frame.uploaded;
                        data.set(json!({"revision":revision,"draws":draws(),"submitted":frame.submitted,"uploadMs":frame.upload_ms,
                            "uploaded":frame.uploaded,"totalBytes":bytes(),"submitMs":frame.submit_ms,"pickMs":frame.pick_ms,
                            "hit":frame.selected.map(|h|json!({"part":h.part.0,"instance":h.instance.0,"face":h.face.0})),
                            "triangles":triangles}).to_string());
                    }
                }
            }
        }
    }
}

#[component]
pub fn Parts(
    mesh: Geometry,
    parts: Vec<Value>,
    mut selection: Signal<Option<Hit>>,
    mut whole: Signal<bool>,
    mut hidden: Signal<Vec<usize>>,
) -> Element {
    let [a, b] = mesh.0.bounds();
    let size = format!(
        "{:.1} × {:.1} × {:.1} mm",
        b[0] - a[0],
        b[1] - a[1],
        b[2] - a[2]
    );
    rsx! {
        p {class:"measure", if mesh.0.bodies().iter().any(|b|b.visible) {"{size}"} else {"All parts hidden"}}
        for (i,p) in parts.iter().enumerate() {
            {
                let id=p["id"].as_str().unwrap_or_default();
                let name=p["name"].as_str().unwrap_or_default();
                let n=mesh.0.bodies().iter().filter(|b|b.part.0 as usize==i).count();
                let visible=!hidden.read().contains(&i);
                let selected=selection().is_some_and(|h|h.part.0 as usize==i);
                let body=mesh.0.bodies().iter().find(|b|b.part.0 as usize==i).unwrap();
                let hit=Hit{revision:body.mesh.revision,part:body.part,instance:body.instance,
                    face:preview::FaceId(body.mesh.faces[0]),triangle:0,distance:0.,position:[0.;3]};
                let [r,g,b]=body.color.map(|v|(255.*v)as u8);
                let dimensions=(0..3).map(|j|format!("{:.1}",p["bounds"][1][j].as_f64().unwrap()-p["bounds"][0][j].as_f64().unwrap())).collect::<Vec<_>>().join(" × ");
                rsx!{
                    div {class:"part",
                        input {r#type:"checkbox",title:"Show {name}",aria_label:"Show {name}",checked:visible,
                            onchange:move |_|{
                                if visible {hidden.write().push(i);if selected{selection.set(None);}}
                                else {hidden.write().retain(|v|*v!=i);}
                            }
                        }
                        button {"data-part":"{id}", value:"{id}",aria_pressed:"{selected}",disabled:!visible,
                            onclick:move |_|{whole.set(true);selection.set(Some(hit));},
                            span {class:"chip",style:"background:rgb({r},{g},{b})"}
                            "{name}"
                            if n>1 {" ×{n}"}
                            if p["reference"]==true {" · reference"}
                            small {"{dimensions} mm"}
                        }
                    }
                }
            }
        }
    }
}
