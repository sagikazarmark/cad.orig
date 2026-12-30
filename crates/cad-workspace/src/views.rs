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
    pub preview_height: Signal<Option<i32>>,
    pub appearance: Signal<Appearance>,
    pub meter: Signal<bool>,
    pub inspection: Signal<Option<(Geometry, String)>>,
    pub marker: Signal<Option<Marker>>,
    pub dimensions: Signal<Vec<dioxus_viewport::Dimension>>,
    /// Passive annotation anchored to one retained scene, including during a draft.
    pub edge: Signal<Option<(Geometry, dioxus_viewport::Dimension)>>,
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
                label{"Clip above world Z (mm)" input{id:"clip-height",class:"input input-sm w-full",r#type:"number",placeholder:"Off",value:a.clip_z.map(|z|z.to_string()).unwrap_or_default(),
                    oninput:move |e|appearance.write().clip_z=e.value().parse::<f32>().ok().filter(|z|z.is_finite())
                }}
                small{"Visual only · no cap, shadow or picking while clipped. Clear to reset."}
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
                details{class:"render-details",
                summary{class:"cursor-pointer","Advanced rendering"}
                label{input{id:"meter",r#type:"checkbox",checked:meter(),onchange:move |e|meter.set(e.checked())}" FPS · CPU submissions"}
                label{"Resolution ×{a.scale} DPR"
                    input{id:"resolution",r#type:"range",min:"0.5",max:"1.5",step:"0.05",value:"{a.scale}",oninput:move |e|if let Ok(v)=e.value().parse(){appearance.write().scale=v}}
                }
                label{input{id:"msaa",r#type:"checkbox",checked:a.msaa,onchange:move |e|appearance.write().msaa=e.checked()}" 4× MSAA"}
                small{"Fast 65% · Balanced native · High 125% with AA priority. Check FPS for effective targets."}
                label{"All views · {a.budget_mib} MiB including resize"
                    input{id:"target-budget",class:"w-full",r#type:"range",min:"128",max:"512",step:"32",value:"{a.budget_mib}",oninput:move |e|if let Ok(v)=e.value().parse(){appearance.write().budget_mib=v}}
                }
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
    let mut views_open = use_signal(|| false);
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
            "data-expanded":views_open(),
            onkeydown:move |e|if e.key()==Key::Escape && views_open(){
                e.stop_propagation();
                views_open.set(false);
                crate::focus::focus("more-views".into());
            },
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
                    {icon(Icon::Reset)} span{"Reset view"}
                }
            }
            button{id:"more-views",class:"btn btn-sm",aria_expanded:views_open(),
                onclick:move |_|views_open.toggle(),"Views"}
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

pub struct PickEvent {
    pub hit: Option<Hit>,
    pub displayed: Geometry,
    pub view: Option<(Pose, Projection)>,
}

#[component]
pub fn Panel(
    views: u32,
    mesh: Geometry,
    ghost: Option<Geometry>,
    engine: CadEngine,
    trial: Signal<Option<crate::assembly::Trial>>,
    onmanipulate: EventHandler<(Manipulation, Geometry)>,
    ondimension: EventHandler<u32>,
    overlay: crate::assembly::Overlay,
    selection: Signal<Option<Hit>>,
    whole: bool,
    edges: bool,
    #[props(default)] perspective: bool,
    #[props(default=Orientation::Isometric)] orientation: Orientation,
    camera: Option<Signal<Pose>>,
    debug: bool,
    onpick: EventHandler<PickEvent>,
) -> Element {
    let Settings {
        appearance,
        meter,
        inspection,
        marker,
        dimensions,
        edge,
        ..
    } = use_context();
    let mut pacing = use_signal(Pacing::default);
    let mut idle = use_signal(|| None::<Timeout>);
    let mut badge = use_signal(|| "Idle".to_owned());
    let mut details = use_signal(String::new);
    let mut latest = use_signal(|| None::<Frame>);
    // Each panel can orbit independently, including the auxiliary views.
    // A hit belongs to the submitted camera, not a pending camera update.
    let mut submitted = use_signal(|| None);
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
    let (mesh, mut overlay) = trial
        .read()
        .as_ref()
        .map(|t| (t.mesh.clone(), t.overlay.clone()))
        .unwrap_or((mesh, overlay));
    let temporary = inspection();
    let mesh = temporary.as_ref().map_or(mesh, |t| t.0.clone());
    let displayed = mesh.clone();
    let annotations = if temporary.is_some() || overlay.locked {
        Vec::new()
    } else if let Some((source, line)) = edge.read().as_ref()
        && std::rc::Rc::ptr_eq(&source.0, &displayed.0)
        && !line.editable
        && appearance.read().clip_z.is_none()
    {
        vec![line.clone()]
    } else if camera.is_some() && engine.can_export() {
        dimensions()
    } else {
        Vec::new()
    };
    if temporary.is_none()
        && let Some(m) = marker()
    {
        overlay.markers.push(m);
    }
    let marking_edge = annotations.iter().any(|d| !d.editable);
    let narrow = || {
        web_sys::window()
            .unwrap()
            .inner_width()
            .unwrap()
            .as_f64()
            .unwrap_or_default()
            <= 740.
    };
    let mut compact = use_signal(narrow);
    use_hook(move || {
        let window = web_sys::window().unwrap();
        std::rc::Rc::new(gloo_events::EventListener::new(
            &window,
            "resize",
            move |_| compact.set(narrow()),
        ))
    });
    let dock = compact() && !marking_edge && !annotations.is_empty();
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
            class: "relative min-h-0 min-w-0", class:if marking_edge{"marked-edge"}, "data-frame": "{data}",
            aria_label: if camera.is_some() { "Main view".to_owned() } else { format!("{orientation:?} view") },
            if orientation != Orientation::Isometric {
                span { class: "caption pointer-events-none absolute top-2 left-3 z-1 text-xs tracking-wide uppercase",
                    "{orientation:?}"
                }
            }
            if debug { span { hidden: true, class: "adapter", "{adapter}" } }
            if let Some((_,label))=&temporary {
                strong{class:"trial-status absolute bottom-2 right-2 bg-warning text-warning-content rounded px-2 z-1 pointer-events-none","{label} · display only"}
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
            if dock {
                div{class:"dimension-dock",
                    for d in &annotations{
                        {let id=d.id;rsx!{button{onclick:move |_|ondimension.call(id),"{d.label}"}}}
                    }
                }
            }
            Viewport {
                label:if camera.is_some(){"Main view".to_owned()}else{format!("{orientation:?} view")},
                dimensions:if dock{Vec::new()}else{annotations},
                ondimension:move |id:u32|{
                    if dimensions.peek().iter().any(|d| d.id == id && d.editable) && engine.can_export() {
                        ondimension.call(id);
                    }
                },
                appearance:Appearance{views,..appearance()},inspection_only:temporary.is_some(),
                gizmo:overlay.gizmo, markers:overlay.markers, locked:overlay.locked,
                onmanipulate:move |event|onmanipulate.call((event,base.clone())),
                mesh, ghost, selection, camera, orientation, projection, uncached, whole_part: whole, show_edges: edges,
                onselect: move |hit:Option<Hit>|{
                    let view = (*submitted.peek()).and_then(|(revision,pose,mode)| {
                        (hit.map(|h|h.revision)==revision && mode==projection).then_some((pose,mode))
                    });
                    onpick.call(PickEvent{hit,displayed:displayed.clone(),view});
                }, onready: move |s| adapter.set(s),
                onframe: move |frame: Frame| {
                    submitted.set(Some((frame.revision,frame.pose,projection)));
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
    ready: bool,
) -> Element {
    let [a, b] = mesh.0.bounds();
    let size = format!(
        "≈ {:.2} × {:.2} × {:.2} mm",
        b[0] - a[0],
        b[1] - a[1],
        b[2] - a[2]
    );
    let references = mesh
        .0
        .bodies()
        .iter()
        .filter(|body| parts[body.part.0 as usize]["reference"] == true)
        .count();
    let printable = mesh.0.bodies().len() - references;
    let selected = selection()
        .filter(|h| {
            mesh.0.bodies().iter().any(|b| {
                b.visible
                    && b.mesh.revision == h.revision
                    && b.instance == h.instance
                    && b.part == h.part
            })
        })
        .map(|h| h.part.0 as usize);
    rsx! {
        if ready {
            p {id:"print-quantity",class:"text-xs font-semibold tabular-nums",
                "Design: {printable} " if printable==1 {"part"} else {"parts"}
                if references>0 {
                    " · {references} " if references==1 {"reference excluded"} else {"references excluded"}
                }
            }
        }
        details { class: "measure mb-1 text-xs text-base-content/75 tabular-nums",
            summary{class:"cursor-pointer","Preview bounds · approximate"}
            if mesh.0.bodies().iter().any(|b| b.visible) { "{size} · preview bounds" } else { span {"All parts hidden"} }
            br {}
            "Faceted preview sizes are approximate. Use design dimensions for fit."
        }
        for (i, p) in parts.iter().enumerate() {
            {
                let id = p["id"].as_str().unwrap_or_default();
                let name = p["name"].as_str().unwrap_or_default();
                let n = mesh.0.bodies().iter().filter(|b| b.part.0 as usize == i).count();
                let part_id=id.to_owned();
                let visible = !hidden.read().contains(&part_id);
                let selected = selected == Some(i);
                let body = mesh.0.bodies().iter().find(|b| b.part.0 as usize == i).unwrap();
                let hit = Hit {
                    revision: body.mesh.revision, part: body.part, instance: body.instance,
                    face: preview::FaceId(body.mesh.faces[0]), triangle: 0, distance: 0., position: [0.; 3],
                };
                let dimensions = (0..3)
                    .map(|j| format!("{:.2}", p["bounds"][1][j].as_f64().unwrap() - p["bounds"][0][j].as_f64().unwrap()))
                    .collect::<Vec<_>>().join(" × ");
                rsx! {
                    div { class: "part flex min-w-0 items-center gap-2", inert:(!ready).then_some(""),
                        {visibility(name,visible,move |show| {
                            if show {
                                hidden.write().retain(|v| *v != part_id);
                            } else {
                                hidden.write().push(part_id.clone());
                                if selected { selection.set(None); }
                            }
                        })}
                        Button {
                            "data-part": "{id}", value: "{id}", aria_pressed: "{selected}", disabled: !visible||!ready,
                            size: ButtonSize::Sm, color: if selected { ButtonColor::Primary } else { ButtonColor::Default },
                            class: "h-auto min-w-0 flex-1 flex-col items-start gap-1 px-2 py-2 text-left whitespace-normal wrap-anywhere",
                            onclick: move |_| { if ready && visible {whole.set(true); selection.set(Some(hit));} },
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
        if parts.len()>1 && let Some(index)=selected {
            if mesh.0.bodies().iter().filter(|b|b.part.0 as usize==index).count()>1 {
                small {"Isolation shows every copy of this part."}
            }
            button {id:"isolate-part",class:"btn btn-sm",disabled:!ready,onclick:move |_|{
                hidden.set(parts.iter().enumerate().filter(|(i,_)|*i!=index)
                    .filter_map(|(_,p)|p["id"].as_str().map(str::to_owned)).collect());
            },"Isolate selected part"}
        }
        if !hidden.read().is_empty() {
            button {id:"restore-parts",class:"btn btn-sm",onclick:move |_|hidden.set(Vec::new()),"Show all parts"}
        }
    }
}

// The direct exporter uses local print poses and 5 mm gaps. Rotating
// bounding boxes gives an estimate; Prepare checks actual production meshes.
fn row_size(parts: &[Value], manifest: &Value) -> Option<[f64; 2]> {
    let mut width = 0.;
    let mut depth = 0_f64;
    let mut count = 0;
    for instance in manifest["instances"].as_array()? {
        let part = parts.get(instance["part"].as_u64()? as usize)?;
        if part["reference"] == true {
            continue;
        }
        let [lo, hi]: [[f64; 3]; 2] = serde_json::from_value(part["bounds"].clone()).ok()?;
        let angles: [f64; 3] = serde_json::from_value(part["print"]["rotation"].clone()).ok()?;
        let [(sx, cx), (sy, cy), (sz, cz)] = angles.map(|a| a.to_radians().sin_cos());
        let span = |weights: [f64; 3]| {
            (0..3)
                .map(|i| (hi[i] - lo[i]) * weights[i].abs())
                .sum::<f64>()
        };
        width += span([cz * cy, cz * sy * sx - sz * cx, cz * sy * cx + sz * sx]);
        depth = depth.max(span([
            sz * cy,
            sz * sy * sx + cz * cx,
            sz * sy * cx - cz * sx,
        ]));
        count += 1;
    }
    (count > 1).then_some([width + 5. * f64::from(count - 1), depth])
}

#[component]
pub fn ExportPanel(
    desk: crate::projects::Desk,
    engine: CadEngine,
    ready: bool,
    embedded: bool,
    children: Element,
    parts: Vec<Value>,
    mut target: Signal<Option<String>>,
    onarrange: Option<EventHandler<()>>,
) -> Element {
    let mut format = use_signal(|| ExportFormat::Step);
    let target_value = use_hook(|| ReadSignal::from(target));
    let target_binding = dioxus_parameters::use_select_binding(None);
    let format_binding = dioxus_parameters::use_select_binding(Some(ExportFormat::Step));
    // NativeSelect reserves "" for its placeholder. "*" cannot be a part ID.
    // Even a single placed occurrence can have distinct world and local
    // STEP/GLB exports. Only collapse the choice for an identity pose.
    let manifest = engine.manifest();
    let single = parts.len() == 1
        && parts[0]["reference"] == false
        && manifest["instances"].as_array().is_some_and(|instances| {
            instances.len() == 1
                && ["translation", "rotation"].iter().all(|key| {
                    instances[0]["pose"][*key]
                        .as_array()
                        .is_some_and(|v| v.len() == 3 && v.iter().all(|n| n.as_f64() == Some(0.)))
                })
        });
    let whole = if single {
        format!(
            "{} · whole design",
            parts[0]["name"].as_str().unwrap_or("Part")
        )
    } else {
        "Full assembly".to_owned()
    };
    let mut targets = vec![NativeSelectOption::new(String::new(), whole).form_value("*")];
    for p in parts.iter().filter(|p| p["reference"] == false) {
        let id = p["id"].as_str().unwrap_or_default();
        let name = p["name"].as_str().unwrap_or_default();
        let label = if single {
            format!("{name} · part only")
        } else {
            name.to_owned()
        };
        targets.push(NativeSelectOption::new(id.to_owned(), label).form_value(id));
    }
    let full = target.read().as_deref().is_none_or(str::is_empty);
    let row = if full && !single {
        row_size(&parts, &manifest)
    } else {
        None
    };
    let formats = [
        (ExportFormat::Step, "STEP · edit in CAD"),
        (ExportFormat::Stl, "STL · print mesh"),
        (
            ExportFormat::ThreeMf,
            if row.is_some() {
                "3MF · unarranged row"
            } else {
                "3MF · print mesh"
            },
        ),
        (ExportFormat::Glb, "GLB · display"),
        (ExportFormat::Manifest, "Manifest · JSON"),
    ]
    .map(|(ext, label)| NativeSelectOption::new(ext, label).form_value(ext.extension()));
    let download = move |ext, part| desk.download(ext, part);
    let scope = if single || !full {
        "Single part ×1"
    } else {
        "Whole design"
    };
    let ext = format().extension().to_uppercase();
    let fit = desk.library.fit(&desk.design.read(), &manifest);
    let instances = manifest["instances"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|i| {
            i["part"]
                .as_u64()
                .and_then(|n| parts.get(n as usize))
                .is_some_and(|p| p["reference"] == false)
        })
        .collect::<Vec<_>>();
    let count = instances.len();
    let mut hidden = parts
        .iter()
        .filter(|p| p["reference"] == false && desk.hidden.read().iter().any(|id| p["id"] == *id))
        .filter_map(|p| p["name"].as_str())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if desk.design.read().model == "assembly" {
        let editor = desk.assembly();
        let design = desk.design.read();
        for item in design.parameters["instances"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if instances.iter().any(|i| i["id"] == item["id"])
                && editor.hidden.read().iter().any(|id| item["id"] == *id)
            {
                hidden.push(item["name"].as_str().unwrap_or_default().to_owned());
            }
        }
    }
    let hidden = hidden.join(", ");
    rsx! {
        div { class: "manufacture mt-5 grid min-w-0 content-start gap-2.5 border-t border-base-300 pt-4",
            h2 { id:"export-heading", tabindex:"-1", class: "panel-title", {icon(Icon::Export)} "Export" }
            if let Some(arrange)=onarrange && (desk.library.plan_summary().is_some() || desk.application().editor(&desk.design.read().model)!=crate::services::Editor::Inspect){
                button{class:"btn btn-sm h-auto py-2",disabled:!ready,onclick:move |_|arrange.call(()),
                    if let Some(plan)=desk.library.plan_summary(){"Prepare · {plan}"}else{"Prepare arranged plates"}
                    if count>1{" · Whole design ×{count}"}
                }
            }
            if let Some(reason)=fit.warning(){
                p{class:"limit-warning",role:"status","{reason} Test prototypes require confirmation."}
                if desk.design.read().model=="assembly" && matches!(fit,cad_documents::fit::Fit::Unchecked(_)){
                    button{class:"btn btn-sm",disabled:!ready,onclick:move |_|engine.export(ExportFormat::Interference,None),"Check all assembly pairs"}
                }
            }else if desk.design.read().model=="assembly" && ready {
                p{role:"status","Assembly checked · no solid overlap detected."}
            }
            if single{p{class:"text-sm","Keep Design JSON for editing. Choose STEP for CAD or GLB for viewing."}}
            {children}
            div { class: "grid min-w-0 gap-1",hidden:single && full,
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
            if format()==ExportFormat::Step && !single {
                p {class:"text-xs text-base-content/75",
                    "Whole-design STEP keeps assembly positions. Part STEP uses local coordinates."
                }
            } else if matches!(format(), ExportFormat::Stl | ExportFormat::ThreeMf) {
                if let Some([w,h])=row{
                    div{id:"layout-print-row",class:"scope-choice",role:"status",
                        strong{{format!("Unarranged row · about {w:.1} × {h:.1} mm")}}
                        if w.max(h)>256.{
                            div{{format!("Estimated overrun on a 256 mm A1 bed: {:.1} mm. Use Prepare to arrange the copies.",w.max(h)-256.)}}
                        }
                    }
                }
                p {class:"text-xs text-base-content/75",
                    "Check scale and bed placement in your slicer. Test the fit of critical dimensions before a full print."
                }
            }
            if embedded {
                p { id:"source-export", role:"status", class:"rounded-field bg-warning text-warning-content p-2 text-xs",
                    "ZIP and Manifest include original STEP text and private headers, even for hidden or reference-only parts. For manufacturing only, select STL or 3MF and use Download."
                }
            }
            if !hidden.is_empty(){
                p{class:"limit-warning",role:"status",if full{"Includes hidden parts: {hidden}. Select a single part under Geometry to export it alone."}else{"Whole design includes hidden parts: {hidden}."}}
            }
            Button {
                id: "export", class: "primary", color: if desk.application().editor(&desk.design.read().model)==crate::services::Editor::Inspect{ButtonColor::Default}else{ButtonColor::Primary}, disabled: !ready,
                aria_describedby: (embedded && format()==ExportFormat::Manifest).then_some("source-export"),
                onclick: move |_| download(format(), target().filter(|id| !id.is_empty())),
                svg { class: "size-4", "aria-hidden": "true", view_box: "0 0 24 24", fill: "none",
                    stroke: "currentColor", stroke_width: 2, stroke_linecap: "round", stroke_linejoin: "round",
                    path { d: "M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5" }
                }
                if fit.warning().is_some() && !matches!(format(),ExportFormat::Manifest|ExportFormat::Glb) {"Test prototype · {ext} · {scope}"}else{"Download {ext} · {scope}"}
            }
            Button {
                id: "bundle", size: ButtonSize::Sm, disabled: !ready,
                aria_describedby: embedded.then_some("source-export"),
                onclick: move |_| download(ExportFormat::Zip, None),
                {icon(Icon::Package)} if fit.warning().is_some(){"Test prototype · ZIP"}else{"All files · ZIP"} if count>1{" · Whole design ×{count}"}
            }
            p { class: "text-xs leading-relaxed text-base-content/75",
                "Full-quality exports ignore visibility."
                if count>1 && !full {" Geometry selects one part for Download. Prepare starts from the whole design ({count} pieces) or its saved quantities."}
            }
        }
    }
}

impl crate::projects::Desk {
    /// Direct files and specialist bundles share the same revision and fit gate.
    pub fn download(self, ext: ExportFormat, part: Option<String>) {
        let engine = self.engine;
        let job = engine.accepted_job(&self.design.peek());
        spawn(async move {
            if !self.library.check_head(true).await {
                return;
            }
            let mut name = self.library.output_name(&self.design.peek());
            if !self.library.active() {
                name.push_str(&format!("-build-{}", engine.manifest()["revision"]));
            }
            if let Some(id) = &part {
                name.push('-');
                name.extend(
                    id.chars()
                        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')),
                );
            }
            match ext {
                ExportFormat::Manifest => name.push_str("-manifest"),
                ExportFormat::Prototype => name.push_str(".prototype"),
                _ => (),
            }
            if job.is_some()
                && job == engine.accepted_job(&self.design.peek())
                && engine.can_export()
                && !self.prepare.active()
                && !self.pending()
            {
                let mark = if matches!(ext, ExportFormat::Manifest | ExportFormat::Glb) {
                    ""
                } else if let Some(mark) = self
                    .library
                    .check_fit(&self.design.peek(), &engine.manifest())
                {
                    mark
                } else {
                    return;
                };
                name.push_str(mark);
                let payload = if ext == ExportFormat::Zip && !mark.is_empty() {
                    Some(mark.into())
                } else {
                    part
                };
                engine.export_named(ext, payload, Some(name));
            }
        });
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub camera: Signal<Pose>,
    pub multi: Signal<bool>,
    perspective: Signal<bool>,
    edges: Signal<bool>,
    generation: Signal<u32>,
}

pub fn use_view() -> View {
    use_context_provider(|| Settings {
        preview_height: Signal::new(None),
        appearance: Signal::new(preferences().unwrap_or_default()),
        meter: Signal::new(false),
        inspection: Signal::new(None),
        marker: Signal::new(None),
        dimensions: Signal::new(Vec::new()),
        edge: Signal::new(None),
    });
    View {
        camera: use_signal(|| Pose::oriented(Orientation::Isometric)),
        multi: use_signal(|| crate::query().has("multi")),
        perspective: use_signal(|| false),
        edges: use_signal(|| true),
        generation: use_signal(|| 0),
    }
}

/// This scene is display-only. Retained manufacturing jobs never see its edits.
pub fn visible_geometry(
    engine: CadEngine,
    hidden: &[String],
    suppressed: &[String],
    exploded: bool,
    decorate: Option<impl FnOnce(&Value, &mut [preview::Body])>,
) -> Option<Geometry> {
    let scene = engine.preview()?;
    let spread = exploded && scene.bodies().len() > 1;
    if hidden.is_empty() && suppressed.is_empty() && !spread && decorate.is_none() {
        return Some(Geometry(scene));
    }
    let source = engine.manifest();
    let mut bodies = scene.bodies().to_vec();
    if let Some(f) = decorate {
        f(&source, &mut bodies);
    }
    let [lo, hi] = scene.bounds();
    let offset = (hi[2] - lo[2]).max(10.) * 0.75;
    for b in &mut bodies {
        let id = &source["instances"][b.instance.0 as usize]["id"];
        let part = &source["parts"][b.part.0 as usize]["id"];
        b.visible = !hidden.iter().any(|v| part == v) && !suppressed.iter().any(|v| id == v);
        if spread {
            b.translation[2] += offset * b.part.0 as f32;
        }
    }
    Scene::new(bodies).ok().map(Geometry::from)
}

#[component]
pub fn Stage(
    mut measurement: Signal<crate::measure::Measurement>,
    view: View,
    reserved_views: u32,
    engine: CadEngine,
    mesh: Option<Geometry>,
    /// Optional X-ray feature edges in the same world coordinates as the solid.
    ghost: Option<Geometry>,
    overlay: crate::assembly::Overlay,
    trial: Signal<Option<crate::assembly::Trial>>,
    selection: Signal<Option<Hit>>,
    whole: bool,
    busy: bool,
    debug: bool,
    valid: bool,
    stale: bool,
    onpick: EventHandler<PickEvent>,
    ondimension: EventHandler<u32>,
    onmanipulate: EventHandler<(Manipulation, Geometry)>,
) -> Element {
    use daisy::components::loading::Loading;
    let stale = stale && mesh.is_some();
    let View {
        camera,
        generation,
        edges,
        perspective,
        multi,
    } = view;
    rsx! {
            article { id:"model-preview", tabindex:"-1", class: "flex min-h-0 min-w-0 flex-col", aria_label: "Model preview",
                div {inert:busy.then_some(""),Controls { camera, generation, edges, perspective, multi }}
                if let Some(g) = mesh {
                    // Dioxus diffs keys in fragments. Reset must replace every
                    // mounted surface, including one with a lost GPU context.
                    for epoch in [generation()] {
                        div {
                            key: "{epoch}", "data-theme": "dark",
                            class: "stage bg-base-300 text-base-content", class: if multi() { "three" },
                            Panel {
                                views: reserved_views,
                                engine, trial, ondimension, onmanipulate, overlay:overlay.clone(),
                                mesh: g.clone(), ghost:ghost.clone(), camera, selection, whole, edges: edges(),
                                perspective: perspective(), debug, onpick,
                            }
                            if multi() {
                                for orientation in [Orientation::Top, Orientation::Front] {
                                    Panel {
                                        views: reserved_views,
                                        engine, trial, ondimension, onmanipulate, overlay:overlay.clone(),
                                        key: "{orientation:?}", mesh: g.clone(), ghost:ghost.clone(), orientation, selection,
                                        whole, edges: edges(), debug, onpick,
                                    }
                                }
                            }
                        }
                    }
                } else {
                    div { class: "waiting grid flex-1 place-content-center gap-3 text-center",
                        if engine.failure().is_some() {
                            if valid { "CAD could not prepare the preview" } else { "Check the highlighted parameters" }
                        } else {
                            Loading { aria_hidden: "true", class: "mx-auto text-primary" }
                            "Preparing geometry…"
                        }
                    }
                }
                div { class: "hint px-2 py-[13px] text-center text-xs",
                    if stale {
                        strong { id:"stale-preview", role:"status", "Preview out of date · export paused" }
                    } else if measurement.read().active {
                        strong{id:"measure-hint",role:"status",{measurement.read().instruction()}}
                        button{class:"btn btn-sm",onclick:move |_|measurement.set(Default::default()),"Done"}
                    } else {
                        {icon(Icon::Mouse)}
                        span { class: "pointer-coarse:hidden", "Drag to orbit · Shift + drag to pan · Scroll to zoom" }
                        span { class: "hidden pointer-coarse:inline", "Drag to orbit · Tap a face to select" }
                    }
                }
            }

    }
}
