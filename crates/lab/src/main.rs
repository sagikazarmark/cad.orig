mod scenes;
use cad_runtime::{ExportFormat, use_cad_engine};
use dioxus::{prelude::*, web::WebEventExt};
use dioxus_viewport::*;
use preview::Packet;
use serde_json::json;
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
    let q = query();
    rsx! {
        header {
            strong {"CAD  /  M0.5"}
            nav {
                for (href, text) in [("?mesh","Mesh"),("?multi","Three views"),("?cad","Gauge"),("?bench","Benchmark")] {
                    a { href, "{text}" }
                }
            }
        }
        if q.has("cad") { Generator {} }
        else if q.has("multi") { Multi {} }
        else if q.has("bench") && q.has("gauges") { RepeatedGauges {} }
        else if q.has("bench") { Benchmark {} }
        else { Viewer {} }
    }
}

#[component]
fn Viewer() -> Element {
    let mut mesh = use_signal(|| Geometry::from(Scene::single(Packet::fixed())));
    let mut error = use_signal(String::new);
    let mut request = use_signal(|| 0);
    let mut selection = use_signal(|| None);
    rsx! {
        main {
            Panel { mesh: mesh(), selection }
            aside {
                h1 {"Mesh inspection"}
                p {"Start with the wedge or open a binary STL in millimetres. STL face keys identify individual triangles."}
                label {"Open binary STL"
                    input { r#type:"file", accept:".stl", onchange:move |event| {
                        let input = event.data().as_web_event().target().unwrap().unchecked_into::<web_sys::HtmlInputElement>();
                        let Some(file) = input.files().and_then(|list| list.get(0)) else { return };
                        request += 1;
                        let id = request();
                        spawn(async move {
                            let result = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await;
                            if request()!=id { return; }
                            match result.map_err(|_| "File read failed".to_string())
                                .and_then(|b| Packet::binary_stl(&js_sys::Uint8Array::new(&b).to_vec()))
                                .and_then(|mut p|{p.revision=id;Scene::try_single(p)}) {
                                Ok(scene) => {
                                    error.set(String::new());
                                    selection.set(None);
                                    mesh.set(scene.into());
                                }
                                Err(e) => error.set(e),
                            }
                        });
                    }}
                }
                output {role:"status","{error}"}
                Selection { selection }
            }
        }
    }
}

#[component]
fn Multi() -> Element {
    let mut second = use_signal(|| false);
    let mut visible = use_signal(|| true);
    let mut linked = use_signal(|| true);
    let mut mounted = use_signal(|| true);
    let mut parts = use_signal(|| false);
    let shared = use_signal(|| None);
    let front = use_signal(|| None);
    let top = use_signal(|| None);
    let scene = use_memo(move || Geometry::from(scenes::assembly(second(), visible())));
    // The host owns all three signals, including any currently unlinked
    // or unmounted panel. Never revive an old hit when a revision returns.
    use_effect(move || {
        let current = scene();
        for mut selection in [shared, front, top] {
            let hit = *selection.peek();
            if hit.is_some_and(|h| !current.0.contains_hit(h)) {
                selection.set(None);
            }
        }
    });
    rsx! {
        main {
            div {class:"multiple",
                Panel { mesh:scene(), selection:shared, whole_part:parts() }
                div {class:"pair",
                    Panel { mesh:scene(), orientation:Orientation::Front, selection:if linked(){shared}else{front}, whole_part:parts() }
                    if mounted() {
                        Panel { mesh:scene(), orientation:Orientation::Top, selection:if linked(){shared}else{top}, whole_part:parts() }
                    }
                }
            }
            aside {
                h1 {"Two bodies"}
                button { onclick:move |_| second.toggle(), "Change spacing" }
                button { onclick:move |_| visible.toggle(), if visible() {"Hide blue"} else {"Show blue"} }
                button { onclick:move |_| linked.toggle(), if linked() {"Unlink selection"} else {"Link selection"} }
                button { onclick:move |_| parts.toggle(), if parts() {"Select faces"} else {"Select parts"} }
                button { onclick:move |_| mounted.toggle(), if mounted() {"Unmount top"} else {"Mount top"} }
                Selection { selection:shared }
            }
        }
    }
}

fn gauge(device: &str, gap: &str) -> Option<parameters::Design> {
    let clearance = gap.parse::<f64>().ok()?;
    (matches!(device, "nuc7" | "nuc8") && (0.0..=1.0).contains(&clearance)).then(|| {
        parameters::Design {
            format_version: 1,
            model: "nuc-gauge".into(),
            model_version: 1,
            parameters: json!({ "device": device, "clearance": clearance }),
        }
    })
}

// A panel may be unmounted while its host receives a new preview. Keep
// the last valid selection until the accepted scene actually changes.
fn use_preview_selection(scene: Memo<Option<Geometry>>) -> Signal<Option<Hit>> {
    let mut selection = use_signal(|| None);
    use_effect(move || {
        let current = scene();
        let hit = *selection.peek();
        if hit.is_some_and(|h| !current.is_some_and(|mesh| mesh.0.contains_hit(h))) {
            selection.set(None);
        }
    });
    selection
}

#[component]
fn Generator() -> Element {
    let engine = use_cad_engine();
    let mut model = use_signal(|| "nuc7".to_string());
    let mut gap = use_signal(|| "0.30".to_string());
    let mut shown = use_signal(|| true);
    use_effect(move || engine.generate(gauge(&model(), &gap())));
    let mesh = use_memo(move || engine.preview().map(Geometry));
    let selection = use_preview_selection(mesh);
    let trace = engine.diagnostics();
    let dimensions = engine
        .preview()
        .map(|p| {
            let [a, b] = p.bounds();
            format!(
                "r{} · {:.2} × {:.2} × {:.2} mm",
                p.bodies()[0].mesh.revision,
                b[0] - a[0],
                b[1] - a[1],
                b[2] - a[2]
            )
        })
        .unwrap_or_default();
    rsx! {
        main {
            if shown() && mesh().is_some() { Panel { mesh:mesh().unwrap(), selection } }
            else { div {class:"empty","Waiting for viewport"} }
            aside {
                h1 {"NUC fit gauge"}
                label {"Case"
                    select { name:"model", value:model, onchange:move |e| model.set(e.value()),
                        option { value:"nuc7","NUC7" } option { value:"nuc8","NUC8" }
                    }
                }
                label {"Side gap · mm"
                    input { name:"gap", r#type:"number", min:"0", max:"1", step:"any", value:gap,
                        oninput:move |e| gap.set(e.value()) }
                }
                button { onclick:move |_| {model.set("nuc7".into());gap.set("0.30".into());}, "Reset inputs" }
                button { onclick:move |_| engine.restart(), "Restart CAD" }
                output {role:"status", "data-engine":trace, {engine.status()} }
                output {class:"dimensions", "{dimensions}"}
                h3 {"Download"}
                for (format,label) in [(ExportFormat::Step,"STEP"),(ExportFormat::Stl,"STL"),(ExportFormat::Glb,"GLB")] {
                    button {disabled:!engine.can_export(), onclick:move |_| engine.export(format, None), "{label}"}
                }
                p {"STEP and STL in mm · GLB in metres"}
                button { onclick:move |_| shown.toggle(), if shown() {"Unmount"} else {"Mount"} }
                Selection { selection }
            }
        }
    }
}

#[component]
fn RepeatedGauges() -> Element {
    let engine = use_cad_engine();
    use_effect(move || engine.generate(gauge("nuc7", "0.15")));
    let scene = use_memo(move || {
        engine.preview().and_then(|p| {
            Scene::try_single(p.bodies().first()?.mesh.stress())
                .ok()
                .map(Geometry::from)
        })
    });
    let selection = use_preview_selection(scene);
    rsx! {
        main {
            if let Some(mesh) = scene() {
                Panel { mesh, selection, edges:false, telemetry:true, legacy_pose:true }
            } else { div {class:"empty","Waiting for CAD"} }
            aside {
                h1 {"64 gauges"}
                p {"NUC7 · 0.15 mm per side · merged mesh"}
                output {role:"status", {engine.status()} }
                button { onclick:move |_| engine.restart(), "Restart CAD" }
                Selection { selection }
            }
        }
    }
}

#[component]
fn Benchmark() -> Element {
    let mut size = use_signal(|| 2000u32);
    let mut mode = use_signal(|| "mesh".to_string());
    let mut replace = use_signal(|| 0u32);
    let scene = use_memo(move || {
        replace();
        Geometry::from(scenes::stress(size(), &mode()))
    });
    let mut selection = use_signal(|| None);
    rsx! {
        main {
            Panel { mesh:scene(), selection, edges:false, telemetry:true }
            aside {
                h1 {"Rendering benchmark"}
                label {"Target triangles"
                    select { name:"size", value:"{size}", onchange:move |e| {
                        selection.set(None);
                        size.set(e.value().parse().unwrap());
                    },
                        for n in [2000,100000,500000,1000000,5000000] {option {value:"{n}", "{n}"}}
                    }
                }
                select { name:"mode", value:mode, onchange:move |e| {
                    selection.set(None);
                    mode.set(e.value());
                },
                    for m in ["mesh","objects","instances"] {option {value:m,"{m}"}}
                }
                button { onclick:move |_| replace+=1, "Replace model" }
                a { href:"?bench&gauges", "Compare 64 gauges (requires CAD worker)" }
                p {"Build: "}
                for b in ["webgpu","webgl","auto"] {
                    a {href:"../{b}/?bench","{b} "}
                }
                p {"Run scripts/bench.mjs for automated comparisons and JSON export. Large tests can exhaust browser memory."}
                Selection { selection }
            }
        }
    }
}

#[component]
fn Selection(selection: Signal<Option<Hit>>) -> Element {
    rsx! {
        h3 {"Selection"}
        output {class:"selection",
            if let Some(h) = selection() {
                {format!("Face {} · part {} · instance {} · [{:.2}, {:.2}, {:.2}] mm",
                    h.face.0,h.part.0,h.instance.0,h.position[0],h.position[1],h.position[2])}
            } else {"None"}
        }
        p {"Drag to orbit · Shift-drag to pan · Scroll to zoom · Click to pick"}
    }
}

#[derive(Default)]
struct Stats {
    frames: u32,
    uploads: u32,
    bytes: u64,
    data: String,
}

#[component]
fn Panel(
    mesh: Geometry,
    selection: Signal<Option<Hit>>,
    #[props(default=Orientation::Isometric)] orientation: Orientation,
    #[props(default = true)] edges: bool,
    #[props(default)] whole_part: bool,
    #[props(default)] telemetry: bool,
    #[props(default)] legacy_pose: bool,
) -> Element {
    let home = if legacy_pose {
        Pose::default()
    } else {
        Pose::oriented(orientation)
    };
    let mut camera = use_signal(|| home);
    let mut outline = use_signal(|| edges);
    let mut perspective = use_signal(|| false);
    let mut adapter = use_signal(String::new);
    let mut stats = use_signal(Stats::default);
    let count: usize = mesh
        .0
        .bodies()
        .iter()
        .filter(|b| b.visible)
        .map(|b| b.mesh.faces.len())
        .sum();
    let revision = mesh.0.bodies()[0].mesh.revision;
    let data = stats.read().data.clone();
    rsx! {
        section { "data-frame": data,
            div { class:"stage",
                // The gauge benchmark predates the Isometric preset. Use
                // its original pose only when the canvas handled Home.
                onkeydown:move |event| {
                    if legacy_pose && !event.default_action_enabled()
                        && event.data().as_web_event().key()=="Home" {
                        camera.set(home);
                    }
                },
                Viewport {
                    mesh, camera, selection, orientation, whole_part, show_edges:outline(),
                    label:format!("{orientation:?} view"),
                    projection:if perspective(){Projection::Perspective}else{Projection::Orthographic},
                    onready:move |s| adapter.set(s),
                    onframe:move |f:Frame| {
                        let mut s = stats.write();
                        s.frames += 1;
                        s.uploads += u32::from(f.uploaded>0);
                        s.bytes += f.uploaded;
                        s.data = json!({
                            "frames":s.frames,"uploads":s.uploads,"totalBytes":s.bytes,
                            "submitted":f.submitted,"submitMs":f.submit_ms,"uploadMs":f.upload_ms,
                            "bytes":f.uploaded,"pickMs":f.pick_ms,"hit":f.selected.map(|h| [h.instance.0,h.part.0,h.face.0]),
                            "pose":format!("{:?}",f.pose),"triangles":count,"revision":revision
                        }).to_string();
                    }
                }
            }
            div {class:"toolbar",
                button {onclick:move |_| camera.write().fit(),"Fit"}
                button {onclick:move |_| camera.set(home), "Reset"}
                for o in [Orientation::Isometric,Orientation::Front,Orientation::Side,Orientation::Top] {
                    button { onclick:move |_| camera.set(Pose::oriented(o)), "{o:?}" }
                }
                button {onclick:move |_| outline.toggle(), if outline() {"Shaded"} else {"Edges"}}
                button {onclick:move |_| perspective.toggle(), if perspective() {"Orthographic"} else {"Perspective"}}
            }
            small {class:"adapter","{adapter}"}
            if telemetry && !data.is_empty() {
                Metrics { data:data.clone(), adapter: adapter() }
            }
        }
    }
}

#[component]
fn Metrics(data: String, adapter: String) -> Element {
    let frame: serde_json::Value = serde_json::from_str(&data).unwrap();
    let ms = frame["submitMs"].as_f64().unwrap_or_default();
    let summary = format!(
        "{} triangles · {} submissions · {:.2} ms CPU on last draw · {} bytes uploaded in {} geometry updates",
        frame["triangles"], frame["frames"], ms, frame["totalBytes"], frame["uploads"]
    );
    let sample = json!({"frame":frame,"adapter":adapter,"dpr":web_sys::window().unwrap().device_pixel_ratio()});
    let encoded = js_sys::encode_uri_component(&sample.to_string());
    rsx! {
        output { "{summary}" }
        a { download:"frame.json", href:"data:application/json,{encoded}", "Save frame sample" }
    }
}
