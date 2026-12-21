//! A Dioxus Web host. Scene identity controls uploads; each mount owns its surface.
use dioxus::{prelude::*, web::WebEventExt};
use gloo_events::EventListener;
use gloo_render::{AnimationFrame, request_animation_frame};
pub use preview::{Hit, Orientation, Pose, Projection, Scene};
use std::rc::{Rc, Weak};
pub use view_wgpu::{Counters, Metrics, Writes};
use view_wgpu::{Style, Web};
use wasm_bindgen::JsCast;
use web_sys::HtmlCanvasElement;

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

fn now() -> f64 {
    web_sys::window().unwrap().performance().unwrap().now()
}

impl Surface {
    fn render(
        &mut self,
        mesh: Geometry,
        pose: Pose,
        projection: Projection,
        style: Style,
    ) -> Result<Option<(Frame, [f32; 6])>, String> {
        let c = &self.canvas;
        let dpr = web_sys::window().unwrap().device_pixel_ratio();
        let rect = c.get_bounding_client_rect();
        let [w, h] = [rect.width(), rect.height()].map(|n| (n * dpr).round() as u32);
        if w == 0 || h == 0 {
            return Ok(None);
        }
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
        let cam = pose.view(&mesh.0, w as f32 / h as f32, projection);
        self.gpu.draw(w, h, &cam, style)?;
        let submitted = now();
        Ok(Some((
            Frame {
                submitted,
                submit_ms: submitted - start,
                upload_ms,
                uploaded,
                gpu: self.gpu.metrics(),
                bounds: mesh.0.bounds(),
                revision: mesh.0.bodies().first().map(|b| b.mesh.revision),
                pose,
                selected: style.selected,
                pick_ms: None,
            },
            cam.axes,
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

/// Pass the same `selection` signal to link views, or omit it for local selection.
/// A `camera` signal allows external fit/reset and optionally linked navigation.
/// `orientation` sets the initial pose of an uncontrolled camera.
#[component]
pub fn Viewport(
    mesh: Geometry,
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
    let mut axes = use_signal(|| [0.; 6]);
    let mut drag = use_signal(|| None::<Drag>);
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
        (&mesh, &projection, &show_edges, &whole_part, &pose, &hit),
        move |(mesh, projection, edges, whole_part, pose, mut hit)| {
            if !ready() {
                return;
            }
            size_change();
            dpi_change();
            let pose = pose();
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
            latest.set(Some((mesh, pose, projection, style)));
            if scheduled {
                return;
            }
            pending.set(Some(request_animation_frame(move |_| {
                let Some((mesh, pose, projection, style)) = latest.write().take() else {
                    return;
                };
                let result = surface
                    .write()
                    .as_mut()
                    .map(|s| s.render(mesh, pose, projection, style));
                match result {
                    Some(Ok(Some((mut frame, cue)))) => {
                        axes.set(cue);
                        frame.pick_ms = pick_time.write().take();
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
    let cue = axes();
    rsx! {
        div { class:"cad-viewport", style:"position:relative;width:100%;height:100%;overflow:hidden",
            canvas {
                style:"display:block;width:100%;height:100%;touch-action:none",
                onmounted: move |e| async move {
                    let Ok(canvas) = e.data().as_web_event().dyn_into::<HtmlCanvasElement>() else {
                        error.set("Expected an HTML canvas".into());
                        return;
                    };
                    let lost = EventListener::new(&canvas, "webglcontextlost", move |_| {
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
                onresize: move |_| size_change += 1,
                oncontextmenu: move |e| e.prevent_default(),
                onwheel: move |e| {
                    e.prevent_default();
                    let wheel = e.data().as_web_event();
                    let unit = match wheel.delta_mode() { 1 => 16., 2 => 500., _ => 1. };
                    pose.write().wheel((wheel.delta_y()*unit) as f32);
                },
                onpointerdown: move |e| {
                    let ev = e.data().as_web_event();
                    if let Some(s) = &*surface.peek() && let Some(shown) = &s.geometry {
                        let _ = s.canvas.set_pointer_capture(ev.pointer_id());
                        drag.set(Some(Drag { scene: Rc::downgrade(&shown.0),
                            id: ev.pointer_id(), x: ev.client_x() as f32,
                            y: ev.client_y() as f32, distance: 0., pan: ev.shift_key() || ev.button()!=0 }));
                    }
                },
                onpointermove: move |e| {
                    let ev = e.data().as_web_event();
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
                onpointercancel: move |_| drag.set(None),
                onpointerup: move |e| {
                    let ev = e.data().as_web_event();
                    if let Some(d) = drag.write().take()
                        && d.id == ev.pointer_id() && d.distance < 4.
                        && let Some(s) = &*surface.peek()
                        && s.geometry.as_ref() == Some(&mesh)
                        && d.scene.upgrade().is_some_and(|scene| Rc::ptr_eq(&scene, &mesh.0)) {
                        let rect = s.canvas.get_bounding_client_rect();
                        if rect.width() == 0. || rect.height() == 0. {return;}
                        let x = (f64::from(ev.client_x()) - rect.left()) / rect.width();
                        let y = (f64::from(ev.client_y()) - rect.top()) / rect.height();
                        let cam = pose().view(&mesh.0, (rect.width()/rect.height()) as f32, projection);
                        let t = now();
                        let value = mesh.0.pick(&cam, x as f32, y as f32);
                        pick_time.set(Some(now()-t));
                        hit.set(value);
                        if let Some(report) = onselect { report.call(value); }
                    }
                }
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
