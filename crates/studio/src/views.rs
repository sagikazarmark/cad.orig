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
use serde_json::{Value, json};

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
    let mut standard = use_signal(|| None::<Orientation>);
    let standard_value = use_hook(|| ReadSignal::from(standard));
    let standard_binding = dioxus_parameters::use_select_binding(None);
    use_effect(move || {
        if let Some(view) = standard()
            && camera() != Pose::oriented(view)
        {
            standard.set(None);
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
            class: "flex flex-wrap items-center justify-center gap-2 px-2 py-[9px]",
            Join {
                NativeSelect {
                    id: "orientation", class: "join-item w-28", aria_label: "Standard view",
                    placeholder: "View", size: NativeSelectSize::Sm, options: choices.to_vec(),
                    value: standard_value, binding:standard_binding,
                    on_change: move |next: Option<Orientation>| {
                        if let Some(view) = next {
                            camera.set(Pose::oriented(view));
                        }
                        standard.set(next);
                    },
                }
                Button {
                    id: "fit", class: "join-item", size: ButtonSize::Sm,
                    onclick: move |_| camera.write().fit(),
                    "Fit"
                }
                Button {
                    id: "reset-view", class: "join-item", size: ButtonSize::Sm,
                    onclick: move |_| {
                        camera.set(Pose::oriented(Orientation::Isometric));
                        generation += 1;
                    },
                    "Reset"
                }
            }
            Join {
                Toggle {
                    id: "projection", size: ToggleSize::Sm,
                    class: "join-item aria-pressed:bg-primary aria-pressed:text-primary-content",
                    pressed: Some(perspective()), on_pressed_change: move |on| perspective.set(on),
                    "Perspective"
                }
                Toggle {
                    id: "edges", size: ToggleSize::Sm,
                    class: "join-item aria-pressed:bg-primary aria-pressed:text-primary-content",
                    pressed: Some(edges()), on_pressed_change: move |on| edges.set(on),
                    "Edges"
                }
                Toggle {
                    id: "multi", size: ToggleSize::Sm,
                    class: "join-item aria-pressed:bg-primary aria-pressed:text-primary-content",
                    pressed: Some(multi()), on_pressed_change: move |on| multi.set(on),
                    "3 views"
                }
            }
        }
    }
}

#[component]
pub fn Panel(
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
    let mut draws = use_signal(|| 0u64);
    let mut bytes = use_signal(|| 0u64);
    let mut data = use_signal(String::new);
    let mut adapter = use_signal(String::new);
    let uncached = use_hook(|| crate::query().has("uncached"));
    let base = mesh.clone();
    let (mesh, overlay) = editor
        .trial
        .read()
        .as_ref()
        .map(|t| (t.mesh.clone(), t.overlay.clone()))
        .unwrap_or((mesh, overlay));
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
            Viewport {
                gizmo:overlay.gizmo, markers:overlay.markers, locked:overlay.locked,
                onmanipulate:move |event|editor.manipulate(event,&base),
                mesh, selection, camera, orientation, projection, uncached, whole_part: whole, show_edges: edges,
                onselect: onpick, onready: move |s| adapter.set(s),
                onframe: move |frame: Frame| {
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
                            "triangles":triangles
                        }).to_string());
                    }
                },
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
                let [r, g, b] = body.color.map(|v| (255. * v) as u8);
                let dimensions = (0..3)
                    .map(|j| format!("{:.1}", p["bounds"][1][j].as_f64().unwrap() - p["bounds"][0][j].as_f64().unwrap()))
                    .collect::<Vec<_>>().join(" × ");
                rsx! {
                    div { class: "part flex min-w-0 items-center gap-2",
                        input {
                            r#type:"checkbox",class:"checkbox checkbox-sm checkbox-primary",
                            title: "Show {name}", aria_label: "Show {name}",
                            checked:visible,
                            onchange: move |event| {
                                if !event.checked() {
                                    hidden.write().push(part_id.clone());
                                    if selected { selection.set(None); }
                                } else {
                                    hidden.write().retain(|v| *v != part_id);
                                }
                            },
                        }
                        Button {
                            "data-part": "{id}", value: "{id}", aria_pressed: "{selected}", disabled: !visible,
                            size: ButtonSize::Sm, color: if selected { ButtonColor::Primary } else { ButtonColor::Default },
                            class: "h-auto min-w-0 flex-1 flex-col items-start gap-1 px-2 py-2 text-left whitespace-normal wrap-anywhere",
                            onclick: move |_| { whole.set(true); selection.set(Some(hit)); },
                            span {
                                span {
                                    class: "chip mr-1.5 inline-block size-2.5 rounded-xs ring-1 ring-current/20",
                                    style: "background:rgb({r},{g},{b})", aria_hidden: "true",
                                }
                                "{name}"
                                if n > 1 { " ×{n}" }
                                if p["reference"] == true { " · reference" }
                            }
                            small { class: "text-[11px] font-normal tabular-nums", "{dimensions} mm" }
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
            h2 { class: "text-base font-semibold tracking-tight", "Export" }
            if layout {
                p {class:"text-xs", "Private: Save JSON, Manifest and All files ZIP contain source. ZIP includes BOM text + JSON. Assembly STEP uses world coordinates; part prints use local bed poses."}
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
                "All files · ZIP"
            }
            p { class: "text-xs leading-relaxed text-base-content/75",
                "Exports use full quality. Hiding a part only changes the preview."
            }
        }
    }
}
