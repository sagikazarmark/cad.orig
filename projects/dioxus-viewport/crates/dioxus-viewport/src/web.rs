use crate::gizmo::{Framing, Gesture, Projected};
use crate::{Gizmo, Manipulation, Marker};
use dioxus::{prelude::*, web::WebEventExt};
use dioxus_viewport_core::render::{Metrics, Style};
use dioxus_viewport_core::{Camera, Hit, Orientation, Pose, Projection, Scene};
#[cfg(all(feature = "three-d", not(any(feature = "webgpu", feature = "webgl"))))]
use dioxus_viewport_three_d::Web;
#[cfg(any(feature = "webgpu", feature = "webgl"))]
use dioxus_viewport_wgpu::Web;
use gloo_events::{EventListener, EventListenerOptions};
use gloo_render::{AnimationFrame, request_animation_frame};
use std::rc::{Rc, Weak};
use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, KeyboardEvent as Key, PointerEvent as Pointer};

mod overlay;

/// Cheap prop equality even for multi-million triangle meshes.
#[derive(Clone)]
pub struct Geometry(pub Rc<Scene>);

impl From<Scene> for Geometry {
    fn from(scene: Scene) -> Self {
        Self(Rc::new(scene))
    }
}
impl PartialEq for Geometry {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Timings are CPU wall times in ms. Submission does not wait for GPU completion.
#[derive(Clone, Debug)]
pub struct Frame {
    pub css: [f64; 2],
    pub pixels: [u32; 2],
    pub samples: u32,
    pub gesture: bool,
    pub submitted: f64,
    pub submit_ms: f64,
    pub upload_ms: f64,
    pub uploaded: u64,
    pub gpu: Metrics,
    pub bounds: [[f32; 3]; 2],
    pub revision: Option<u32>,
    pub pose: Pose,
    pub selected: Option<Hit>,
    pub pick_ms: Option<f64>,
}

struct Surface {
    canvas: HtmlCanvasElement,
    gpu: Web,
    geometry: Option<Geometry>,
    _lost: EventListener,
}

#[derive(Clone, Copy, PartialEq)]
struct Screen {
    camera: Camera,
    size: [f64; 2],
}

fn now() -> f64 {
    web_sys::window().unwrap().performance().unwrap().now()
}

impl Surface {
    fn render(
        &mut self,
        mesh: Geometry,
        framing: Framing,
        style: Style,
        appearance: crate::Appearance,
    ) -> Result<Option<(Frame, Screen)>, String> {
        let c = &self.canvas;
        let dpr = web_sys::window().unwrap().device_pixel_ratio();
        let rect = c.get_bounding_client_rect();
        let css = [rect.width(), rect.height()];
        let scale = (dpr * appearance.scale.clamp(0.5, 1.5))
            .min(4096. / css[0].max(css[1]))
            .min((4_000_000. / (css[0] * css[1])).sqrt());
        let [mut w, h] = css.map(|n| (n * scale).round() as u32);
        if w == 0 || h == 0 {
            return Ok(None);
        }
        w = w.min(4_000_000 / h);
        #[cfg(any(feature = "webgpu", feature = "webgl"))]
        let samples = self.gpu.appearance(appearance, u64::from(w) * u64::from(h));
        #[cfg(not(any(feature = "webgpu", feature = "webgl")))]
        let samples = 1;
        if c.width() != w || c.height() != h {
            c.set_width(w);
            c.set_height(h);
        }
        let (uploaded, upload_ms) = if self.geometry.as_ref() != Some(&mesh) {
            let start = now();
            let bytes = self.gpu.upload_scene(&mesh.0)?;
            self.geometry = Some(mesh.clone());
            (bytes, now() - start)
        } else {
            (0, 0.)
        };
        let start = now();
        let cam = framing.camera(w as f32 / h as f32);
        self.gpu.draw(w, h, &cam, style)?;
        let submitted = now();
        Ok(Some((
            Frame {
                css,
                pixels: [w, h],
                samples,
                gesture: false,
                submitted,
                submit_ms: submitted - start,
                upload_ms,
                uploaded,
                gpu: self.gpu.metrics(),
                bounds: mesh.0.bounds(),
                revision: mesh.0.bodies().first().map(|b| b.mesh.revision),
                pose: framing.pose,
                selected: style.selected,
                pick_ms: None,
            },
            Screen {
                camera: cam,
                size: [rect.width(), rect.height()],
            },
        )))
    }
}

struct Drag {
    scene: Weak<Scene>,
    id: i32,
    x: f32,
    y: f32,
    distance: f32,
    pan: bool,
}

struct Handle {
    id: i32,
    canvas: HtmlCanvasElement,
    size: [f64; 2],
    gesture: Gesture,
    report: EventHandler<Manipulation>,
    _escape: EventListener,
    _blur: EventListener,
}

type Active = Signal<Option<Handle>>;

fn cancel(mut active: Active) {
    let handle = active.write().take();
    if let Some(h) = handle {
        let _ = h.canvas.release_pointer_capture(h.id);
        h.report.call(Manipulation::Cancel);
    }
}

fn pointer(ev: &Pointer, rect: &web_sys::DomRect) -> [f64; 2] {
    [
        f64::from(ev.client_x()) - rect.left(),
        f64::from(ev.client_y()) - rect.top(),
    ]
}

fn begin(
    mut active: Active,
    ev: &Pointer,
    canvas: &HtmlCanvasElement,
    size: [f64; 2],
    gesture: Gesture,
    report: EventHandler<Manipulation>,
) {
    let id = ev.pointer_id();
    // Capture on the persistent canvas: even a disappearing or clipped SVG
    // handle must continue delivering moves and release outside the viewport.
    if canvas.set_pointer_capture(id).is_err() || !canvas.has_pointer_capture(id) {
        return;
    }
    let window = web_sys::window().unwrap();
    active.set(Some(Handle {
        id,
        canvas: canvas.clone(),
        size,
        gesture,
        report,
        _escape: EventListener::new_with_options(
            &window,
            "keydown",
            EventListenerOptions::run_in_capture_phase(),
            move |event| {
                if event.dyn_ref::<Key>().is_some_and(|k| k.key() == "Escape") {
                    cancel(active);
                }
            },
        ),
        _blur: EventListener::new(&window, "blur", move |_| cancel(active)),
    }));
    report.call(Manipulation::Begin);
}

fn advance(mut active: Active, ev: &Pointer, release: bool) {
    let mut guard = active.write();
    let Some(h) = guard.as_mut().filter(|h| h.id == ev.pointer_id()) else {
        return;
    };
    let rect = h.canvas.get_bounding_client_rect();
    if h.size != [rect.width(), rect.height()] {
        drop(guard);
        cancel(active);
        return;
    }
    let report = h.report;
    let movement = h.gesture.update(pointer(ev, &rect));
    if release {
        guard.take();
    }
    drop(guard);
    if let Some(m) = movement {
        report.call(m);
    }
    if release {
        report.call(Manipulation::End);
    }
}

/// Pass the same `selection` signal to link views, or omit it for local selection.
/// A `camera` signal allows external fit/reset and optionally linked navigation.
/// `orientation` sets the initial pose of an uncontrolled camera.
#[component]
pub fn Viewport(
    mesh: Geometry,
    #[props(default)] appearance: crate::Appearance,
    #[props(default)] inspection_only: bool,
    /// Diagnostic mode, fixed for the lifetime of this mount.
    #[props(default)]
    uncached: bool,
    #[props(default = Orientation::Isometric)] orientation: Orientation,
    #[props(default = Projection::Orthographic)] projection: Projection,
    #[props(default = true)] show_axes: bool,
    #[props(default)] show_edges: bool,
    #[props(default)] whole_part: bool,
    camera: Option<Signal<Pose>>,
    selection: Option<Signal<Option<Hit>>>,
    gizmo: Option<Gizmo>,
    onmanipulate: Option<EventHandler<Manipulation>>,
    #[props(default)] markers: Vec<Marker>,
    /// Set on all linked views from Begin through End/Cancel. Holds the last
    /// unlocked framing and suspends navigation, picking and new gestures.
    #[props(default)]
    locked: bool,
    onselect: Option<EventHandler<Option<Hit>>>,
    onready: Option<EventHandler<String>>,
    onframe: Option<EventHandler<Frame>>,
) -> Element {
    let local_pose = use_signal(|| Pose::oriented(orientation));
    let mut pose = camera.unwrap_or(local_pose);
    let local_hit = use_signal(|| None);
    let mut hit = selection.unwrap_or(local_hit);
    let mut surface = use_signal(|| None::<Surface>);
    let mut error = use_signal(String::new);
    let mut screen = use_signal(|| None::<Screen>);
    let mut drag = use_signal(|| None::<Drag>);
    let active = use_signal(|| None::<Handle>);
    let mut framing = use_signal(|| Framing {
        bounds: mesh.0.bounds(),
        pose: *pose.peek(),
        projection,
    });
    use_drop(move || cancel(active));
    use_effect(use_reactive(&locked, move |locked| {
        if locked
            && let Some(d) = drag.write().take()
            && let Some(s) = &*surface.peek()
        {
            let _ = s.canvas.release_pointer_capture(d.id);
        }
    }));
    let mut pick_time = use_signal(|| None::<f64>);
    let mut size_change = use_signal(|| 0u64);
    let mut ready = use_signal(|| false);
    // Both handles cancel on drop, including during an in-flight component removal.
    let mut pending = use_signal(|| None::<AnimationFrame>);
    let mut latest = use_signal(|| None);
    let mut watcher = use_signal(|| None::<EventListener>);
    let mut dpi_change = use_signal(|| 0u64);
    use_effect(move || {
        dpi_change();
        let window = web_sys::window().unwrap();
        let query = format!("(resolution: {}dppx)", window.device_pixel_ratio());
        if let Ok(Some(media)) = window.match_media(&query) {
            watcher.set(Some(EventListener::new(&media, "change", move |_| {
                dpi_change += 1
            })));
        }
    });

    use_effect(use_reactive(
        (
            &mesh,
            &projection,
            &show_edges,
            &whole_part,
            &pose,
            &hit,
            &(locked, appearance),
        ),
        move |(mesh, projection, edges, whole_part, pose, mut hit, (locked, appearance))| {
            let view = framing.write().update(
                Framing {
                    bounds: mesh.0.bounds(),
                    pose: pose(),
                    projection,
                },
                locked,
            );
            if !ready() {
                return;
            }
            size_change();
            dpi_change();
            let mut selected = hit();
            if let Some(h) = selected
                && !mesh.0.contains_hit(h)
            {
                selected = None;
                hit.set(None);
            }
            let style = Style {
                selected,
                whole_part,
                edges,
            };
            // Replace the input, never the scheduled frame. Cancelling RAF on
            // every pointermove starves drawing during a continuous drag.
            let scheduled = latest.peek().is_some();
            latest.set(Some((mesh, view, style, appearance)));
            if scheduled {
                return;
            }
            pending.set(Some(request_animation_frame(move |_| {
                let Some((mesh, view, style, appearance)) = latest.write().take() else {
                    return;
                };
                let result = surface
                    .write()
                    .as_mut()
                    .map(|s| s.render(mesh, view, style, appearance));
                match result {
                    Some(Ok(Some((mut frame, drawn)))) => {
                        if *screen.peek() != Some(drawn) {
                            screen.set(Some(drawn));
                        }
                        frame.pick_ms = pick_time.write().take();
                        frame.gesture = drag.peek().is_some() || active.peek().is_some() || locked;
                        if let Some(report) = onframe {
                            report.call(frame);
                        }
                    }
                    Some(Err(message)) => error.set(message),
                    _ => {}
                }
            })));
        },
    ));
    let drawn = screen();
    let cue = drawn.map_or([0.; 6], |s| s.camera.axes);
    let abort = move |e: PointerEvent| {
        let id = e.data().pointer_id();
        if active.peek().as_ref().is_some_and(|h| h.id == id) {
            cancel(active);
        }
        if drag.peek().as_ref().is_some_and(|d| d.id == id) {
            drag.set(None);
        }
    };
    let start = move |ev: Pointer, axis: usize, rotation: bool, frame: Projected| {
        if locked
            || ev.button() != 0
            || !ev.is_primary()
            || active.peek().is_some()
            || drag.peek().is_some()
        {
            return;
        }
        if let (Some(s), Some(report), Some(gizmo), Some(drawn)) =
            (&*surface.peek(), onmanipulate, gizmo, drawn)
        {
            let rect = s.canvas.get_bounding_client_rect();
            if drawn.size == [rect.width(), rect.height()]
                && let Some(g) =
                    Gesture::start(frame, axis, rotation, gizmo.snap, pointer(&ev, &rect))
            {
                begin(active, &ev, &s.canvas, drawn.size, g, report);
            }
        }
    };
    rsx! {
        div { class:"cad-viewport", style:"position:relative;width:100%;height:100%;overflow:hidden",
            onwheel: move |e| {
                e.prevent_default();
                if locked || active.peek().is_some() { return; }
                let wheel = e.data().as_web_event();
                let unit = match wheel.delta_mode() { 1 => 16., 2 => 500., _ => 1. };
                pose.write().wheel((wheel.delta_y()*unit) as f32);
            },
            canvas {
                style:"display:block;width:100%;height:100%;touch-action:none",
                onmounted: move |e| async move {
                    let Ok(canvas) = e.data().as_web_event().dyn_into::<HtmlCanvasElement>() else {
                        error.set("Expected an HTML canvas".into());
                        return;
                    };
                    let lost = EventListener::new(&canvas, "webglcontextlost", move |_| {
                        cancel(active);
                        error.set("WebGL context lost. Remount to retry.".into());
                    });
                    match Web::new(canvas.clone()).await {
                        Ok(mut gpu) => {
                            gpu.set_uncached(uncached);
                            if let Some(report) = onready { report.call(gpu.diagnostics()); }
                            surface.set(Some(Surface { canvas, gpu, geometry: None, _lost: lost }));
                            ready.set(true);
                        }
                        Err(message) => error.set(message),
                    }
                },
                onresize: move |_| {
                    if active.peek().as_ref().is_some_and(|h| {
                        let r = h.canvas.get_bounding_client_rect();
                        h.size != [r.width(), r.height()]
                    }) { cancel(active); }
                    size_change += 1;
                },
                oncontextmenu: move |e| e.prevent_default(),
                onpointerdown: move |e| {
                    if locked || active.peek().is_some() || drag.peek().is_some() { return; }
                    let ev = e.data().as_web_event();
                    if let Some(s) = &*surface.peek() && let Some(shown) = &s.geometry {
                        if s.canvas.set_pointer_capture(ev.pointer_id()).is_err() { return; }
                        drag.set(Some(Drag { scene: Rc::downgrade(&shown.0),
                            id: ev.pointer_id(), x: ev.client_x() as f32,
                            y: ev.client_y() as f32, distance: 0., pan: ev.shift_key() || ev.button()!=0 }));
                    }
                },
                onpointermove: move |e| {
                    let ev = e.data().as_web_event();
                    if active.peek().is_some() { return advance(active, &ev, false); }
                    if locked { return; }
                    if let Some(d) = drag.write().as_mut()
                        && ev.pointer_id() == d.id && let Some(s) = &*surface.peek() {
                        let rect = s.canvas.get_bounding_client_rect();
                        let h = rect.height() as f32;
                        if h <= 0. {return;}
                        let (x,y) = (ev.client_x() as f32, ev.client_y() as f32);
                        let (dx,dy) = (x-d.x, y-d.y);
                        d.distance += dx.hypot(dy);
                        (d.x,d.y) = (x,y);
                        pose.write().drag(dx/h, dy/h, rect.width() as f32 / h, d.pan);
                    }
                },
                onpointercancel: abort,
                onlostpointercapture: abort,
                onpointerup: move |e| {
                    let ev = e.data().as_web_event();
                    if active.peek().is_some() { return advance(active, &ev, true); }
                    if locked || !drag.peek().as_ref().is_some_and(|d| d.id == ev.pointer_id()) { return; }
                    if let Some(d) = drag.write().take()
                        && !inspection_only && appearance.clip_z.is_none()
                        && d.distance < 4.
                        && let Some(drawn) = drawn
                        && let Some(s) = &*surface.peek()
                        && s.geometry.as_ref() == Some(&mesh)
                        && d.scene.upgrade().is_some_and(|scene| Rc::ptr_eq(&scene, &mesh.0)) {
                        let rect = s.canvas.get_bounding_client_rect();
                        if rect.width() == 0. || rect.height() == 0. {return;}
                        let x = (f64::from(ev.client_x()) - rect.left()) / rect.width();
                        let y = (f64::from(ev.client_y()) - rect.top()) / rect.height();
                        let t = now();
                        let value = mesh.0.pick(&drawn.camera, x as f32, y as f32);
                        pick_time.set(Some(now()-t));
                        hit.set(value);
                        if let Some(report) = onselect { report.call(value); }
                    }
                }
            }
            if let Some(drawn) = drawn {
                {overlay::render(drawn, gizmo, &markers, start)}
            }
            if show_axes && ready() {
                svg { view_box:"0 0 100 100", style:"position:absolute;bottom:4px;left:4px;width:90px;pointer-events:none",
                    for i in 0..3 {
                        g { color: ["#ff887d","#9adf8d","#7bc4ff"][i],
                            line { x1:"50", y1:"50", x2:50.+cue[2*i]*32., y2:50.+cue[2*i+1]*32.,
                                stroke:"currentColor", stroke_width:"2" }
                            text { x:46.+cue[2*i]*43., y:54.+cue[2*i+1]*43.,
                                fill:"currentColor", font_size:"13", {["X","Y","Z"][i]} }
                        }
                    }
                }
            }
            if !error.read().is_empty() {
                output { role:"alert", style:"position:absolute;inset:10%;color:#ffc7ab", "{error}" }
            }
        }
    }
}
