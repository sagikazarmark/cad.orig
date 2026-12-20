mod files;
mod views;

use cad_runtime::{ExportFormat, use_cad_engine};
use dioxus::{prelude::*, web::WebEventExt};
use dioxus_parameters::ParameterForm;
use dioxus_viewport::{Geometry, Hit, Orientation, Pose, Scene};
use parameters::Design;
use serde_json::Value;
use wasm_bindgen::JsCast;

fn main() {
    std::panic::set_hook(Box::new(|p| {
        web_sys::console::error_1(&p.to_string().into())
    }));
    dioxus::launch(app);
}

fn query() -> web_sys::UrlSearchParams {
    web_sys::UrlSearchParams::new_with_str(&web_sys::window().unwrap().location().search().unwrap())
        .unwrap()
}

fn app() -> Element {
    let catalog = use_hook(generators::catalog);
    let debug = use_hook(|| query().has("debug"));
    let engine = use_cad_engine();
    let mut design = use_signal(|| {
        let id = query().get("model").unwrap_or_default();
        let spec = catalog.iter().find(|s| s.id == id).unwrap_or(&catalog[0]);
        let d = spec.defaults.clone();
        engine.generate(Some(d.clone()));
        d
    });
    let mut message = use_signal(String::new);
    let mut import_id = use_signal(|| 0u64);
    let mut multi = use_signal(|| query().has("multi"));
    let mut edges = use_signal(|| true);
    let mut perspective = use_signal(|| false);
    let mut exploded = use_signal(|| false);
    let mut camera = use_signal(|| Pose::oriented(Orientation::Isometric));
    let mut selection = use_signal(|| None::<Hit>);
    let mut whole = use_signal(|| false);
    let mut hidden = use_signal(Vec::<usize>::new);
    let mut generation = use_signal(|| 0u32);
    let mut target = use_signal(String::new);
    let mut format = use_signal(|| ExportFormat::Step);
    let mut dark = use_signal(|| false);
    let mut revision_key = use_signal(|| 0usize);
    let mut edit = move |next: Design| {
        import_id += 1;
        message.set(String::new());
        if *design.peek() == next {
            return;
        }
        if design.peek().model != next.model {
            camera.set(Pose::oriented(Orientation::Isometric));
            exploded.set(false);
        }
        selection.set(None);
        hidden.set(vec![]);
        target.set(String::new());
        let valid = !generators::validate(&next).iter().any(|d| !d.warning);
        engine.generate(valid.then(|| next.clone()));
        design.set(next);
    };
    let current = design();
    let spec = catalog
        .iter()
        .find(|s| s.id == current.model)
        .unwrap()
        .clone();
    let valid = !spec.validate(&current).iter().any(|d| !d.warning);
    let manifest = engine.manifest();
    let mesh = use_memo(move || {
        let scene = engine.preview()?;
        let hidden = hidden.read();
        let spread = exploded() && scene.bodies().len() > 1;
        if hidden.is_empty() && !spread {
            return Some(Geometry(scene));
        }
        let mut bodies = scene.bodies().to_vec();
        let [lo, hi] = scene.bounds();
        let offset = (hi[2] - lo[2]).max(10.) * 0.75;
        for b in &mut bodies {
            b.visible = !hidden.contains(&(b.part.0 as usize));
            if spread {
                b.translation[2] += offset * b.part.0 as f32;
            }
        }
        Scene::new(bodies).ok().map(Geometry::from)
    });
    let parts = manifest["parts"].as_array().cloned().unwrap_or_default();
    let status = engine.status();
    let ready =
        engine.can_export() && valid && manifest["configuration"] == serde_json::json!(&current);
    let info = if debug {
        engine.diagnostics()
    } else {
        String::new()
    };
    let theme = if dark() { "dark" } else { "light" };
    rsx! {
        style { {dioxus_parameters::CSS} }
        main { class:"{theme}", "data-engine": "{info}",
            header {
                div { class:"brand",
                    svg {view_box:"0 0 36 36",width:32,height:32,fill:"none",stroke:"currentColor",stroke_width:2.5,
                        path {d:"M18 2 33 10.5V26L18 34 3 26V10.5ZM3 10.5 18 19 33 10.5M18 19V34M10.5 15 25.5 6.25M10.5 15V23L18 27"}
                    }
                    "Part Studio"
                }
                select {id:"model",aria_label:"Generator",value:"{spec.id}",
                    onchange:move |e|{
                        if let Some(s)=generators::catalog().into_iter().find(|s|s.id==e.value()){
                            edit(s.defaults);
                        }
                    },
                    for s in catalog { option {value:"{s.id}", "{s.name}"} }
                }
                div { class:"actions",
                    label {class:"file", "Open JSON"
                        input {id:"import",r#type:"file",accept:".json",aria_label:"Open JSON",
                            onchange:move |e|{
                                let input=e.data().as_web_event().target().unwrap().unchecked_into::<web_sys::HtmlInputElement>();
                                let Some(file)=input.files().and_then(|list|list.get(0)) else{return};
                                input.set_value("");
                                import_id+=1;
                                let id=import_id();
                                spawn(async move {
                                    let result=files::load(file).await;
                                    if import_id()!=id{return;}
                                    match result {
                                        Ok(d)=>{revision_key+=1;edit(d);}
                                        Err(m)=>message.set(m)
                                    }
                                });
                            }
                        }
                    }
                    button {id:"save",disabled:!valid, onclick:move |_|{
                        if files::save(&design()).is_err(){message.set("Could not save this configuration".into());}
                    },"Save JSON"}
                    button {id:"theme",title:"Switch theme",aria_label:"Switch theme",onclick:move |_|dark.toggle(),"◐"}
                }
            }
            aside {class:"inputs",
                h1 {"Parameters"}
                p {class:"description","{spec.description}"}
                if !message().is_empty(){div{role:"alert","{message}"}}
                ParameterForm{key:"{spec.id}-{revision_key}", spec:spec.clone(),value:current,onchange:edit}
            }
            article {
                nav {aria_label:"Viewport",
                    select {aria_label:"Standard view",id:"orientation",value:"",
                        onchange:move |e|{
                            let o=match e.value().as_str(){"Front"=>Orientation::Front,"Side"=>Orientation::Side,"Top"=>Orientation::Top,_=>Orientation::Isometric};
                            camera.set(Pose::oriented(o));
                            let element=e.data().as_web_event().target().unwrap();
                            let _=js_sys::Reflect::set(&element,&"value".into(),&"".into());
                        },
                        option {value:"",disabled:true,"View"}
                        for label in ["Isometric","Front","Side","Top"]{option{value:label,"{label}"}}
                    }
                    button {id:"fit",onclick:move |_|camera.write().fit(),"Fit"}
                    button {id:"reset-view",onclick:move |_|{
                        camera.set(Pose::oriented(Orientation::Isometric));generation+=1;
                    },"Reset"}
                    button {id:"projection",aria_pressed:"{perspective}",onclick:move |_|perspective.toggle(),"Perspective"}
                    button {id:"edges",aria_pressed:"{edges}",onclick:move |_|edges.toggle(),"Edges"}
                    button {id:"multi",aria_pressed:"{multi}",onclick:move |_|multi.toggle(),"3 views"}
                }
                if let Some(g)=mesh(){
                    div {class:if multi() {"stage three"}else{"stage"}, key:"{generation}",
                        views::Panel {mesh:g.clone(),camera,selection,whole:whole(),edges:edges(),perspective:perspective(),debug,
                            onpick:move |_|whole.set(false)}
                        if multi(){
                            for orientation in [Orientation::Top,Orientation::Front]{
                                views::Panel {key:"{orientation:?}",mesh:g.clone(),orientation,selection,whole:whole(),edges:edges(),debug,
                                    onpick:move |_|whole.set(false)}
                            }
                        }
                    }
                }else{div{class:"waiting",if valid {"Preparing geometry…"}else{"Check the highlighted parameters"}}}
                div {class:"hint","Drag to orbit · Shift + drag to pan · Scroll to zoom"}
            }
            aside {class:"output",
                h2 {"Assembly"}
                if parts.len()>1 {
                    button {id:"explode",aria_pressed:"{exploded}",onclick:move |_|exploded.toggle(),"Exploded view"}
                }
                if let Some(g)=mesh(){
                    views::Parts{mesh:g,parts:parts.clone(),selection,whole,hidden}
                }
                if let Some(h)=selection() {
                    if !whole() {p {class:"measure","Face {h.face.0} · instance {h.instance.0}"}}
                    button {onclick:move |_|selection.set(None),"Clear selection"}
                }
                div {class:"manufacture",
                    h2 {"Export"}
                    label {"Geometry"
                        select {id:"target",value:"{target}",onchange:move |e|target.set(e.value()),
                            option{value:"","Full assembly"}
                            for part in parts.iter().filter(|p|p["reference"]==false) {
                                option{value:part["id"].as_str().unwrap_or_default(),{part["name"].as_str().unwrap_or_default()}}
                            }
                        }
                    }
                    label {"Format"
                        select {id:"format",onchange:move |e|format.set(match e.value().as_str(){
                            "stl"=>ExportFormat::Stl,"glb"=>ExportFormat::Glb,"3mf"=>ExportFormat::ThreeMf,
                            "manifest"=>ExportFormat::Manifest,_=>ExportFormat::Step
                        }),
                            for (ext,label) in [("step","STEP · exact"),("stl","STL · print mesh"),("3mf","3MF · print layout"),("glb","GLB · display"),("manifest","Manifest · JSON")]{
                                option{value:ext,"{label}"}
                            }
                        }
                    }
                    button {class:"primary",id:"export",disabled:!ready,onclick:move |_|{
                        let id=target();
                        engine.export(format(),(!id.is_empty()).then_some(id));
                    },"Download"}
                    button {id:"bundle",disabled:!ready,onclick:move |_|engine.export(ExportFormat::Zip,None),"All files · ZIP"}
                    p {"Exports use full quality. Hiding a part only changes the preview."}
                }
            }
            footer {
                span {class:if ready{"dot ready"}else{"dot"}}
                output {role:"status","{status}"}
                if engine.failure().is_some() || debug{
                    button {id:"restart",onclick:move |_|engine.restart(),"Restart CAD"}
                }
                span { class:"units","Millimetres"}
            }
            if debug {details {class:"debug",summary {"Diagnostics"} pre { {serde_json::to_string_pretty(&serde_json::from_str::<Value>(&info).unwrap()).unwrap()} }}}
        }
    }
}
