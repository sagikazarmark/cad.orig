use super::{Gizmo, Marker, Pointer, Projected, Screen};
use dioxus::{prelude::*, web::WebEventExt};
use std::fmt::Write;

const COLORS: [&str; 3] = ["#ff887d", "#9adf8d", "#7bc4ff"];
const INK: &str = "#122334";
const LETTERS: [&str; 3] = ["X", "Y", "Z"];

pub(super) fn render(
    screen: Screen,
    gizmo: Option<Gizmo>,
    markers: &[Marker],
    start: impl Fn(Pointer, usize, bool, Projected) + Copy + 'static,
) -> Element {
    if gizmo.is_none() && markers.is_empty() {
        return rsx! {};
    }
    let project = |origin, axes| Projected::new(screen.camera, screen.size, origin, axes);
    let frame = gizmo.and_then(|g| project(g.origin, g.axes));
    let [width, height] = screen.size;
    let length = (width.min(height) * 0.32).clamp(48., 80.);
    rsx! {
        svg {
            "aria-hidden": "true",
            style: "position:absolute;inset:0;width:100%;height:100%;pointer-events:none;touch-action:none;user-select:none",
            view_box: "0 0 {width} {height}",
            for marker in markers {
                if let Some(p) = project(marker.origin, marker.axes) {
                    g { "data-marker": "{marker.label}",
                        for i in 0..3 {
                            if let Some(end) = p.tip(i, 17.) {
                                line { x1:p.center[0], y1:p.center[1], x2:end[0], y2:end[1],
                                    stroke: COLORS[i], stroke_width:"2.5", stroke_linecap:"round" }
                            }
                        }
                        circle { cx:p.center[0], cy:p.center[1], r:4, fill:INK, stroke:"white", stroke_width:"1.5" }
                        text { x:p.center[0]+7., y:p.center[1]-9., style:"paint-order:stroke;stroke-linejoin:round",
                            fill:"white", stroke:INK, stroke_width:"3", font_size:"11", "{marker.label}" }
                    }
                }
            }
            if let Some(p) = frame {
                for i in 0..3 {
                    if let Some(points) = p.ring(i, length * 0.57) {
                        {
                            let mut path = String::with_capacity(1000);
                            for [x,y] in points {
                                let _ = write!(path, "{x:.2},{y:.2} ");
                            }
                            // Put the grab point between axes, on the wider diagonal.
                            let [cx,cy] = p.center;
                            let extent = |[x,y]: [f64;2]| (x-cx).hypot(y-cy);
                            let [x,y] = if extent(points[8]) >= extent(points[24]) { points[8] } else { points[24] };
                            let down = move |e: PointerEvent| {
                                e.prevent_default();
                                start(e.data().as_web_event(), i, true, p)
                            };
                            rsx! {
                                g { fill:"none", stroke_linejoin:"round",
                                    polygon { points:"{path}", stroke:INK, stroke_width:"4", opacity:"0.64" }
                                    polygon { points:"{path}", stroke:COLORS[i], stroke_width:"2" }
                                    polygon { points:"{path}", stroke:"transparent", stroke_width:"10",
                                        style:"pointer-events:stroke;cursor:grab", onpointerdown:down }
                                    circle { "data-handle": ["rx","ry","rz"][i], cx:x, cy:y, r:5,
                                        fill:INK, stroke:COLORS[i], stroke_width:"2.5",
                                        style:"pointer-events:all;cursor:grab", onpointerdown:down }
                                }
                            }
                        }
                    }
                }
                for i in 0..3 {
                    if let Some([x,y]) = p.tip(i, length) {
                        {
                            let down = move |e: PointerEvent| {
                                e.prevent_default();
                                start(e.data().as_web_event(), i, false, p)
                            };
                            rsx! {
                                g { stroke_linecap:"round",
                                    line { x1:p.center[0], y1:p.center[1], x2:x, y2:y,
                                        stroke:INK, stroke_width:"5", opacity:"0.8" }
                                    line { x1:p.center[0], y1:p.center[1], x2:x, y2:y,
                                        stroke:COLORS[i], stroke_width:"2.5" }
                                    line { x1:(x+p.center[0])/2., y1:(y+p.center[1])/2., x2:x, y2:y,
                                        stroke:"transparent", stroke_width:"11", style:"pointer-events:stroke;cursor:move",
                                        onpointerdown:down }
                                    circle { "data-handle": ["tx","ty","tz"][i], cx:x, cy:y, r:10,
                                        fill:COLORS[i], stroke:INK, stroke_width:"1.5",
                                        style:"pointer-events:all;cursor:move", onpointerdown:down }
                                    text { x:x, y:y+4., fill:INK, font_size:"11", font_weight:"bold",
                                        text_anchor:"middle", {LETTERS[i]} }
                                }
                            }
                        }
                    }
                }
                circle { cx:p.center[0], cy:p.center[1], r:4, fill:"white", stroke:INK, stroke_width:"2" }
                if !p.all_available() {
                    text { x:width-8., y:height-9., text_anchor:"end", style:"paint-order:stroke;stroke-linejoin:round",
                        fill:"white", stroke:INK, stroke_width:"3", font_size:"11", "Orbit for more handles" }
                }
            }
        }
    }
}
