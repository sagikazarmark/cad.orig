use crate::icons::{Icon, icon};
use cad_runtime::{CadEngine, ExportFormat};
use daisy::components::{
    button::{Button, ButtonColor, ButtonSize},
    join::Join,
    label::{Label, LabelAppearance},
    native_select::{NativeSelect, NativeSelectOption, NativeSelectSize},
    toggle::{Toggle, ToggleSize},
};
use dioxus::prelude::*;
use dioxus_viewport::*;
use gloo_timers::callback::Timeout;
use serde_json::{Value, json};

#[derive(Clone, Copy)]
pub struct Settings {
    pub appearance: Signal<Appearance>,
    pub meter: Signal<bool>,
    pub inspection: Signal<Option<(Geometry, String)>>,
    pub marker: Signal<Option<Marker>>,
    pub dimensions: Signal<Vec<dioxus_viewport::Dimension>>,
}

const PREF: &str = "studio.display.1";
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}
pub fn preferences() -> Option<Appearance> {
    let text = storage()?.get_item(PREF).ok()??;
    if text.len() > 512 {
        return None;
    }
    let (scale, msaa, budget_mib, lights, camera_light, specular, shadow): (
        f64,
        bool,
        u32,
        Option<[f32; 4]>,
        bool,
        f32,
        bool,
    ) = serde_json::from_str(&text).ok()?;
    if !(0.5..=1.5).contains(&scale)
        || !(128..=512).contains(&budget_mib)
        || !lights
            .into_iter()
            .flatten()
            .chain([specular])
            .all(|x| (0.0..=1.).contains(&x))
    {
        return None;
    }
    Some(Appearance {
        scale,
        msaa,
        budget_mib,
        lights,
        camera_light,
        specular,
        shadow,
        ..Default::default()
    })
}

#[component]
fn Quality() -> Element {
    let Settings {
        mut appearance,
        mut meter,
        ..
    } = use_context();
    let a = appearance();
    let mut message = use_signal(String::new);
    let studio = [0.35, 0.55, 0.22, 0.19];
    rsx! {
        details{class:"relative",
            summary{class:"btn btn-sm",title:"Display settings",{icon(Icon::Display)} span{"Display"}}
            div{class:"display-settings absolute left-0 top-full z-10 bg-base-100 shadow-lg rounded-box p-3 grid gap-2 text-sm max-h-[50dvh] overflow-auto w-64",
                label{input{id:"meter",r#type:"checkbox",checked:meter(),onchange:move |e|meter.set(e.checked())}" FPS · CPU submissions"}
                div{class:"flex flex-wrap gap-1",
                    for (preset,scale,msaa,lights) in [("Fast",0.65,false,None),("Balanced",1.,false,Some(studio)),("High",1.25,true,Some(studio)),("Legacy reset",1.,false,None)]{
                        button{class:"btn btn-xs",onclick:move |_|{
                            if preset=="Legacy reset" {
                                appearance.set(Appearance::default());
                                message.set(if storage().is_some_and(|s|s.remove_item(PREF).is_ok()){"Preferences cleared"}else{"Session reset · storage unavailable"}.to_owned());
                            } else {
                                appearance.set(Appearance{scale,msaa,lights,budget_mib:a.budget_mib,..Default::default()});
                            }
                        },"{preset}"}
                    }
                }
                label{"Resolution ×{a.scale} DPR"
                    input{id:"resolution",r#type:"range",min:"0.5",max:"1.5",step:"0.05",value:"{a.scale}",oninput:move |e|if let Ok(v)=e.value().parse(){appearance.write().scale=v}}
                }
                label{input{id:"msaa",r#type:"checkbox",checked:a.msaa,onchange:move |e|appearance.write().msaa=e.checked()}" 4× MSAA"}
                small{"Fast 65% · Balanced native · High 125% with AA priority. Check FPS for effective targets."}
                label{"All views · {a.budget_mib} MiB including resize"
                    input{id:"target-budget",class:"w-full",r#type:"range",min:"128",max:"512",step:"32",value:"{a.budget_mib}",oninput:move |e|if let Ok(v)=e.value().parse(){appearance.write().budget_mib=v}}
                }
                div{class:"flex flex-wrap gap-1",
                    for (name,lights,spec) in [("Classic",None,0.),("Studio",Some(studio),0.09),("Matte",Some([0.48,0.4,0.22,0.]),0.),("Technical",Some([0.44,0.48,0.17,0.04]),0.04),("Satin metal",Some([0.23,0.58,0.21,0.26]),0.64)]{
                        button{class:"btn btn-xs",aria_pressed:"{lights==a.lights}",onclick:move |_|appearance.set(Appearance{lights,specular:spec,..a}),"{name}"}
                    }
                }
                if let Some(weights)=a.lights {
                    label{input{r#type:"checkbox",checked:a.camera_light,onchange:move |e|appearance.write().camera_light=e.checked()}" Camera-relative lights (off: world)"}
                    label{"Specular {a.specular}" input{class:"w-full",r#type:"range",min:"0",max:"1",step:"0.01",value:"{a.specular}",oninput:move |e|if let Ok(v)=e.value().parse(){appearance.write().specular=v}}}
                    for (i,key) in ["Ambient","Key","Fill","Rim"].into_iter().enumerate(){
                        label{"{key} {weights[i]}" input{class:"w-full",r#type:"range",min:"0",max:"1",step:"0.01",value:"{weights[i]}",
                            oninput:move |e|if let Ok(v)=e.value().parse() && let Some(l)=appearance.write().lights.as_mut(){l[i]=v}
                        }}
                    }
                }
                label{input{id:"shadow",r#type:"checkbox",checked:a.shadow,onchange:move |e|appearance.write().shadow=e.checked()}" Simulated ground shadow"}
                if a.lights.is_some(){
                    label{input{id:"directional",r#type:"checkbox",checked:a.directional,onchange:move |e|appearance.write().directional=e.checked()}" Experimental key shadows · 1024², replaces ground; off while clipped"}
                }
                button{class:"btn btn-xs",onclick:move |_|{
                    let text=json!([a.scale,a.msaa,a.budget_mib,a.lights,a.camera_light,a.specular,a.shadow]).to_string();
                    message.set(if storage().is_some_and(|s|s.set_item(PREF,&text).is_ok()){"Display saved on this device"}else{"Storage unavailable · session only"}.into());
                },"Remember display on device"}
                small{role:"status","{message}"}
                label{"Clip above world Z (mm)" input{class:"input input-sm w-full",r#type:"number",placeholder:"Off",value:a.clip_z.map(|z|z.to_string()).unwrap_or_default(),
                    oninput:move |e|appearance.write().clip_z=e.value().parse::<f32>().ok().filter(|z|z.is_finite())
                }}
                small{"Visual only · no cap, shadow or picking while clipped. Clear to reset."}
            }
        }
    }
}

fn counters(c: Counters) -> Value {
    let writes =
        |w: Writes| json!({"bytes":w.bytes,"uploads":w.uploads,"allocations":w.allocations});
    json!({
        "geometry":writes(c.geometry), "instances":writes(c.instances), "uniforms":writes(c.uniforms),
        "hits":c.hits, "misses":c.misses, "evictions":c.evictions,
    })
}

#[component]
pub fn Controls(
    mut camera: Signal<Pose>,
    mut generation: Signal<u32>,
    mut edges: Signal<bool>,
    mut perspective: Signal<bool>,
    mut multi: Signal<bool>,
) -> Element {
    // Keep a pick through consecutive arrow presses on classic native selects.
    // Once orbit/pan/zoom changes the pose, the same preset can be picked again.
    let mut standard = use_signal(|| Some(Orientation::Isometric));
    let standard_value = use_hook(|| ReadSignal::from(standard));
    let standard_binding = dioxus_parameters::use_select_binding(Some(Orientation::Isometric));
    use_effect(move || {
        let pose = camera();
        let active = [
            Orientation::Isometric,
            Orientation::Front,
            Orientation::Side,
            Orientation::Top,
        ]
        .into_iter()
        .find(|&view| pose == Pose::oriented(view));
        if active != *standard.peek() {
            standard.set(active);
        }
    });
    let choices = [
        (Orientation::Isometric, "Isometric"),
        (Orientation::Front, "Front"),
        (Orientation::Side, "Side"),
        (Orientation::Top, "Top"),
    ]
    .map(|(view, label)| NativeSelectOption::new(view, label).form_value(label));
    rsx! {
        nav {
            aria_label: "Viewport",
            class: "view-tools flex flex-wrap items-center justify-center",
            Quality{}
            Join {
                NativeSelect {
                    id: "orientation", class: "join-item w-32", aria_label: "Orientation",
                    placeholder: "Orientation", size: NativeSelectSize::Sm, options: choices.to_vec(),
                    value: standard_value, binding:standard_binding,
                    on_change: move |next: Option<Orientation>| {
                        if let Some(view) = next {
                            camera.set(Pose::oriented(view));
                        }
                        standard.set(next);
                    },
                }
                Button {
                    id: "fit", title:"Fit model to view", class: "join-item", size: ButtonSize::Sm,
                    onclick: move |_| camera.write().fit(),
                    {icon(Icon::Fit)} span{"Fit"}
                }
                Button {
                    id: "reset-view", title:"Reset view", class: "join-item", size: ButtonSize::Sm,
                    onclick: move |_| {
                        camera.set(Pose::oriented(Orientation::Isometric));
                        generation += 1;
                    },
                    {icon(Icon::Reset)} span{"Reset"}
                }
            }
            Join {
                Toggle {
                    id: "projection", title:"Perspective", size: ToggleSize::Sm,
                    class: "join-item aria-pressed:bg-primary aria-pressed:text-primary-content",
                    pressed: Some(perspective()), on_pressed_change: move |on| perspective.set(on),
                    {icon(Icon::Perspective)} span{"Perspective"}
                }
                Toggle {
                    id: "edges", title:"Edges", size: ToggleSize::Sm,
                    class: "join-item aria-pressed:bg-primary aria-pressed:text-primary-content",
                    pressed: Some(edges()), on_pressed_change: move |on| edges.set(on),
                    {icon(Icon::Edges)} span{"Edges"}
                }
                Toggle {
                    id: "multi", title:"3 views", size: ToggleSize::Sm,
                    class: "join-item aria-pressed:bg-primary aria-pressed:text-primary-content",
                    pressed: Some(multi()), on_pressed_change: move |on| multi.set(on),
                    {icon(Icon::Views)} span{"3 views"}
                }
            }
        }
    }
}

#[component]
pub fn Panel(
    views: u32,
    mesh: Geometry,
    editor: crate::assembly::Editor,
    overlay: crate::assembly::Overlay,
    selection: Signal<Option<Hit>>,
    whole: bool,
    edges: bool,
    #[props(default)] perspective: bool,
    #[props(default=Orientation::Isometric)] orientation: Orientation,
    camera: Option<Signal<Pose>>,
    debug: bool,
    onpick: EventHandler<Option<Hit>>,
) -> Element {
    let Settings {
        appearance,
        meter,
        inspection,
        marker,
        dimensions,
    } = use_context();
    let mut pacing = use_signal(Pacing::default);
    let mut idle = use_signal(|| None::<Timeout>);
    let mut badge = use_signal(|| "Idle".to_owned());
    let mut details = use_signal(String::new);
    let mut latest = use_signal(|| None::<Frame>);
    let reset = move || {
        idle.set(None);
        pacing.write().reset();
        badge.set("Idle".into());
    };
    use_hook(move || {
        std::rc::Rc::new(gloo_events::EventListener::new(
            &web_sys::window().unwrap().document().unwrap(),
            "visibilitychange",
            {
                let mut reset = reset;
                move |_| reset()
            },
        ))
    });
    let mut reset = reset;
    use_effect(move || {
        meter();
        reset();
    });
    let mut draws = use_signal(|| 0u64);
    let mut bytes = use_signal(|| 0u64);
    let mut data = use_signal(String::new);
    let mut adapter = use_signal(String::new);
    let uncached = use_hook(|| crate::query().has("uncached"));
    let base = mesh.clone();
    let (mesh, mut overlay) = editor
        .trial
        .read()
        .as_ref()
        .map(|t| (t.mesh.clone(), t.overlay.clone()))
        .unwrap_or((mesh, overlay));
    let temporary = inspection();
    let mesh = temporary.as_ref().map_or(mesh, |t| t.0.clone());
    if temporary.is_none()
        && let Some(m) = marker()
    {
        overlay.markers.push(m);
    }
    let instances = mesh.0.bodies().iter().filter(|b| b.visible).count();
    let tolerance = mesh.0.bodies().first().and_then(|b| b.tessellation);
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
        section {
            class: "relative min-h-0 min-w-0", "data-frame": "{data}",
            aria_label: if camera.is_some() { "Main view".to_owned() } else { format!("{orientation:?} view") },
            if orientation != Orientation::Isometric {
                span { class: "caption pointer-events-none absolute top-2 left-3 z-1 text-[11px] tracking-widest uppercase",
                    "{orientation:?}"
                }
            }
            if debug { span { hidden: true, class: "adapter", "{adapter}" } }
            if let Some((_,label))=&temporary {
                strong{class:"absolute bottom-2 right-2 bg-warning text-warning-content rounded px-2 z-1 pointer-events-none","{label} · display only"}
            }
            if meter(){
                details{class:"absolute top-2 right-2 z-1 text-xs bg-base-100/95 rounded-box p-2 max-h-full max-w-[90%] overflow-auto",
                    summary{class:"cursor-pointer tabular-nums fps","{badge}"}
                    p{class:"max-w-60","{adapter}"}
                    pre{class:"whitespace-pre-wrap","{details}"}
                    p{"{instances} visible · {triangles} triangles"}
                    if let Some(t)=tolerance {p{"Mesh {t.linear} mm / {t.angular} rad"}}
                    p{"Per view · CPU submission, excludes GPU completion and display."}
                    button{class:"btn btn-xs",onclick:move |_|{
                        if let Some(f)=latest.peek().as_ref(){
                            let text=json!({"submitted_ms":f.submitted,"submit_ms":f.submit_ms,"upload_ms":f.upload_ms,"triangles":triangles,"instances":instances,"pixels":f.pixels,"samples":f.samples,"total":counters(f.gpu.total),"reading":badge(),"requested":f.targets.requested,"targetBytes":f.targets.bytes,"limit":f.targets.limit,"unsupportedAA":f.targets.unsupported,"backend":adapter(),"css":f.css,"dpr":web_sys::window().unwrap().device_pixel_ratio()}).to_string();
                            let _=crate::files::save_text("viewport.json",&text);
                        }
                    },"Save metrics"}
                }
            }
            Viewport {
                label:if camera.is_some(){"Main view".to_owned()}else{format!("{orientation:?} view")},
                dimensions:if temporary.is_none() && !overlay.locked && camera.is_some() && editor.engine.can_export(){
                    dimensions()
                }else{Vec::new()},
                ondimension:move |id:u32|{
                    if let Some(key)=["width","depth","height"].get(id as usize)
                        && dimensions.peek().iter().any(|d|d.id==id && d.editable)
                        && editor.engine.can_export() {
                        crate::part::click("show-inspector");
                        crate::part::focus(format!("dim-{key}"));
                    }
                },
                appearance:Appearance{views,..appearance()},inspection_only:temporary.is_some(),
                gizmo:overlay.gizmo, markers:overlay.markers, locked:overlay.locked,
                onmanipulate:move |event|editor.manipulate(event,&base),
                mesh, selection, camera, orientation, projection, uncached, whole_part: whole, show_edges: edges,
                onselect: onpick, onready: move |s| adapter.set(s),
                onframe: move |frame: Frame| {
                    if *meter.peek() {
                        let report=pacing.write().submit(frame.submitted,frame.gesture);
                        if report {
                            badge.set(pacing.peek().sample().map_or_else(||"Collecting…".into(),|s|format!("{:.1} FPS · {:.1}/{:.1} ms",s.fps,s.median_ms,s.p95_ms)));
                            let window=pacing.peek().sample().map_or(String::new(),|s|format!("median / p95 · {} frames / {:.0} ms\n",s.frames,s.window_ms));
                            let [w,h]=frame.pixels;
                            let [x,y]=frame.css;
                            let dpr=web_sys::window().unwrap().device_pixel_ratio();
                            let gpu=frame.gpu;
                            let t=frame.targets;
                            let [rw,rh]=t.requested;
                            let aa=if t.unsupported {" · 4× colour/depth resolve unsupported"}else{""};
                            details.set(format!("{window}{x:.0}×{y:.0} CSS · DPR {dpr:.2}\n{rw}×{rh} requested → {w}×{h}\n{} · {} B targets\nscale {:.2} · {}× samples{aa}\nupload {:.2} · submit {:.2} · pick {:?} ms\n{} uploads · {} cache entries\n{} B estimated buffers",t.limit,t.bytes,w as f64/x/dpr,frame.samples,frame.upload_ms,frame.submit_ms,frame.pick_ms,gpu.total.geometry.uploads,gpu.entries,gpu.resident_bytes));
                        }
                        latest.set(Some(frame.clone()));
                        if report || idle.peek().is_none(){
                            let check=move ||{
                                let now=web_sys::window().unwrap().performance().unwrap().now();
                                if latest.peek().as_ref().is_some_and(|f|now-f.submitted>=990.){pacing.write().reset();badge.set("Idle".into());}
                                else {idle.set(Some(Timeout::new(350,move ||{
                                    let now=web_sys::window().unwrap().performance().unwrap().now();
                                    if latest.peek().as_ref().is_some_and(|f|now-f.submitted>=990.) {
                                        pacing.write().reset();
                                        badge.set("Idle".into());
                                    }
                                })));}
                            };
                            idle.set(Some(Timeout::new(1000,check)));
                        }
                    }
                    if debug {
                        draws += 1;
                        bytes += frame.uploaded;
                        let gpu = frame.gpu;
                        data.set(json!({
                            "revision":frame.revision, "draws":draws(), "submitted":frame.submitted,
                            "bounds":frame.bounds, "uncached":gpu.uncached,
                            "frame":counters(gpu.frame), "total":counters(gpu.total),
                            "entries":gpu.entries, "residentBytes":gpu.resident_bytes,
                            "inactiveBytes":gpu.inactive_bytes, "inactivePacketBytes":gpu.inactive_packet_bytes,
                            "uploadMs":frame.upload_ms, "uploaded":frame.uploaded, "totalBytes":bytes(),
                            "submitMs":frame.submit_ms, "pickMs":frame.pick_ms,
                            "hit":frame.selected.map(|h|json!({"part":h.part.0,"instance":h.instance.0,"face":h.face.0})),
                            "triangles":triangles,"css":frame.css,"pixels":frame.pixels,"samples":frame.samples,
                            "requested":frame.targets.requested,"targetBytes":frame.targets.bytes,"limit":frame.targets.limit,"unsupportedAA":frame.targets.unsupported
                        }).to_string());
                    }
                },
            }
        }
    }
}

pub fn visibility(name: &str, visible: bool, mut onchange: impl FnMut(bool) + 'static) -> Element {
    rsx! {
        label {class:"visibility",
            input {
                r#type:"checkbox", aria_label: "Show {name}",
                title: if visible {"Hide {name}"} else {"Show {name}"},
                checked:visible, onchange:move |event| onchange(event.checked()),
            }
            svg {"aria-hidden":"true",view_box:"0 0 24 24",fill:"none",stroke:"currentColor",stroke_width:"1.8",stroke_linecap:"round",
                path{d:"M2 12Q12-4 22 12Q12 28 2 12Z"}
                circle{cx:"12",cy:"12",r:"3"}
                if !visible{path{d:"M3 3l18 18"}}
            }
        }
    }
}

pub fn part_icon(color: [f32; 3]) -> Element {
    let [r, g, b] = color.map(|v| (255. * v) as u8);
    rsx! {
        span { class:"chip", style:"color:rgb({r},{g},{b})", aria_hidden:"true",
            {icon(Icon::Edges)}
        }
    }
}

#[component]
pub fn Parts(
    mesh: Geometry,
    parts: Vec<Value>,
    mut selection: Signal<Option<Hit>>,
    mut whole: Signal<bool>,
    mut hidden: Signal<Vec<String>>,
) -> Element {
    let [a, b] = mesh.0.bounds();
    let size = format!(
        "{:.1} × {:.1} × {:.1} mm",
        b[0] - a[0],
        b[1] - a[1],
        b[2] - a[2]
    );
    rsx! {
        p { class: "measure mb-1 text-xs text-base-content/75 tabular-nums",
            if mesh.0.bodies().iter().any(|b| b.visible) { "{size}" } else { "All parts hidden" }
        }
        for (i, p) in parts.iter().enumerate() {
            {
                let id = p["id"].as_str().unwrap_or_default();
                let name = p["name"].as_str().unwrap_or_default();
                let n = mesh.0.bodies().iter().filter(|b| b.part.0 as usize == i).count();
                let part_id=id.to_owned();
                let visible = !hidden.read().contains(&part_id);
                let selected = selection().is_some_and(|h| h.part.0 as usize == i);
                let body = mesh.0.bodies().iter().find(|b| b.part.0 as usize == i).unwrap();
                let hit = Hit {
                    revision: body.mesh.revision, part: body.part, instance: body.instance,
                    face: preview::FaceId(body.mesh.faces[0]), triangle: 0, distance: 0., position: [0.; 3],
                };
                let dimensions = (0..3)
                    .map(|j| format!("{:.1}", p["bounds"][1][j].as_f64().unwrap() - p["bounds"][0][j].as_f64().unwrap()))
                    .collect::<Vec<_>>().join(" × ");
                rsx! {
                    div { class: "part flex min-w-0 items-center gap-2",
                        {visibility(name,visible,move |show| {
                            if show {
                                hidden.write().retain(|v| *v != part_id);
                            } else {
                                hidden.write().push(part_id.clone());
                                if selected { selection.set(None); }
                            }
                        })}
                        Button {
                            "data-part": "{id}", value: "{id}", aria_pressed: "{selected}", disabled: !visible,
                            size: ButtonSize::Sm, color: if selected { ButtonColor::Primary } else { ButtonColor::Default },
                            class: "h-auto min-w-0 flex-1 flex-col items-start gap-1 px-2 py-2 text-left whitespace-normal wrap-anywhere",
                            onclick: move |_| { whole.set(true); selection.set(Some(hit)); },
                            span {
                                {part_icon(body.color)}
                                "{name}"
                                if n > 1 { " ×{n}" }
                                if p["reference"] == true { " · reference" }
                            }
                            small { class: "text-xs font-normal tabular-nums", "{dimensions} mm" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn ExportPanel(
    engine: CadEngine,
    ready: bool,
    embedded: bool,
    layout: bool,
    field: bool,
    coupon: bool,
    parts: Vec<Value>,
    mut target: Signal<Option<String>>,
) -> Element {
    let mut format = use_signal(|| ExportFormat::Step);
    let target_value = use_hook(|| ReadSignal::from(target));
    let target_binding = dioxus_parameters::use_select_binding(None);
    let format_binding = dioxus_parameters::use_select_binding(Some(ExportFormat::Step));
    // NativeSelect reserves "" for its placeholder. "*" cannot be a part ID.
    let mut targets = vec![NativeSelectOption::new(String::new(), "Full assembly").form_value("*")];
    for p in parts.iter().filter(|p| p["reference"] == false) {
        let id = p["id"].as_str().unwrap_or_default();
        let name = p["name"].as_str().unwrap_or_default();
        targets.push(NativeSelectOption::new(id.to_owned(), name).form_value(id));
    }
    let formats = [
        (ExportFormat::Step, "STEP · exact"),
        (ExportFormat::Stl, "STL · print mesh"),
        (ExportFormat::ThreeMf, "3MF · print layout"),
        (ExportFormat::Glb, "GLB · display"),
        (ExportFormat::Manifest, "Manifest · JSON"),
    ]
    .map(|(ext, label)| NativeSelectOption::new(ext, label).form_value(ext.extension()));
    rsx! {
        div { class: "manufacture mt-5 grid min-w-0 content-start gap-2.5 border-t border-base-300 pt-4",
            h2 { id:"export-heading", tabindex:"-1", class: "panel-title", {icon(Icon::Export)} "Export" }
            if layout {
                p {class:"text-xs", "Private: Design JSON, Manifest and All files ZIP contain source. ZIP includes BOM text + JSON. Assembly STEP uses world coordinates; part prints use local bed poses."}
                if coupon {
                    button {id:"prototype",class:"btn btn-primary btn-sm h-auto py-2",disabled:!ready,
                        onclick:move |_| engine.export(ExportFormat::Prototype,None),
                        "Coupon ZIP · 3MF + STLs"
                    }
                } else if field {
                    p {class:"text-xs text-warning-content bg-warning p-2 rounded-field","Field exceeds A1. Choose Fit coupon for the bench plate."}
                } else {
                    p {class:"text-xs","Select a part for one bed-flat STL or 3MF. The full row can exceed A1. World STEP is for assembly review."}
                }
            }
            div { class: "grid min-w-0 gap-1",
                Label { html_for: "target", appearance: LabelAppearance::None, class: "text-xs font-medium", "Geometry" }
                NativeSelect {
                    id: "target", class: "w-full min-w-0", size: NativeSelectSize::Sm,
                    options: targets, value: target_value, binding:target_binding, disabled: !ready,
                    on_change: move |next| target.set(next),
                }
            }
            div { class: "grid min-w-0 gap-1",
                Label { html_for: "format", appearance: LabelAppearance::None, class: "text-xs font-medium", "Format" }
                NativeSelect {
                    id: "format", class: "w-full min-w-0", size: NativeSelectSize::Sm,
                    options: formats.to_vec(), binding:format_binding,
                    on_change: move |next| {
                        if let Some(ext) = next { format.set(ext); }
                    },
                }
            }
            if embedded {
                p { id:"source-export", role:"status", class:"rounded-field bg-warning text-warning-content p-2 text-xs",
                    "ZIP and Manifest include original STEP text and private headers, even for hidden or reference-only parts. For manufacturing only, select STL or 3MF and use Download."
                }
            }
            Button {
                id: "export", class: "primary", color: ButtonColor::Primary, disabled: !ready,
                aria_describedby: (embedded && format()==ExportFormat::Manifest).then_some("source-export"),
                onclick: move |_| engine.export(format(), target().filter(|id| !id.is_empty())),
                svg { class: "size-4", "aria-hidden": "true", view_box: "0 0 24 24", fill: "none",
                    stroke: "currentColor", stroke_width: 2, stroke_linecap: "round", stroke_linejoin: "round",
                    path { d: "M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5" }
                }
                "Download"
            }
            Button {
                id: "bundle", size: ButtonSize::Sm, disabled: !ready,
                aria_describedby: embedded.then_some("source-export"),
                onclick: move |_| engine.export(ExportFormat::Zip, None),
                {icon(Icon::Package)} "All files · ZIP"
            }
            p { class: "text-xs leading-relaxed text-base-content/75",
                "Full-quality exports ignore visibility."
            }
        }
    }
}
