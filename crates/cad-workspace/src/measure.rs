use daisy::components::button::{Button, ButtonSize};
use dioxus::prelude::*;
use dioxus_viewport::Marker;

#[derive(Default)]
pub struct Measurement {
    pub active: bool,
    points: Vec<([f64; 3], &'static str)>,
}

impl Measurement {
    pub fn push(&mut self, point: [f64; 3], analytic: bool) {
        self.add(point, if analytic { "anchor" } else { "mesh" });
    }

    fn add(&mut self, point: [f64; 3], source: &'static str) {
        if self.points.len() == 2 {
            self.points.clear();
        }
        self.points.push((point, source));
    }

    pub fn markers(&self) -> Vec<Marker> {
        self.points
            .iter()
            .enumerate()
            .map(|(i, (point, _))| Marker {
                origin: *point,
                axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
                label: ["A", "B"][i].into(),
            })
            .collect()
    }

    fn summary(&self) -> String {
        // Normalize only the displayed digits. Distances use the original picks.
        let coord = |n: f64| if n.abs() < 0.0005 { 0. } else { n };
        let mut lines = String::new();
        for (i, (point, source)) in self.points.iter().enumerate() {
            let [x, y, z] = point.map(coord);
            let label = ["A", "B"][i];
            lines.push_str(&format!("{label} ({source}) {x:.3}, {y:.3}, {z:.3}\n"));
        }
        if let [(a, ana), (b, anb)] = self.points.as_slice() {
            let [x, y, z] = [0, 1, 2].map(|i| b[i] - a[i]);
            let distance = x.hypot(y).hypot(z);
            let [x, y, z] = [x, y, z].map(coord);
            let source = if *ana == "anchor" && *anb == "anchor" {
                "Analytic"
            } else if *ana != "mesh" && *anb != "mesh" {
                "Entered coordinates"
            } else {
                "Mesh estimate"
            };
            lines.push_str(&format!(
                "ΔXYZ {x:.3}, {y:.3}, {z:.3}\n{source} · {distance:.3} mm"
            ));
        }
        lines
    }

    pub(crate) fn instruction(&self) -> String {
        match self.points.len() {
            0 => "Pick the first point".into(),
            1 => "Pick the second point".into(),
            _ => self.summary().lines().last().unwrap_or_default().into(),
        }
    }
}

#[component]
pub fn Measure(
    mut measurement: Signal<Measurement>,
    available: bool,
    #[props(default)] anchors: bool,
    children: Element,
) -> Element {
    let mut xyz = use_signal(|| [String::new(), String::new(), String::new()]);
    let point = move || {
        let [x, y, z] = xyz().map(|t| {
            t.trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && v.abs() <= 100000.)
        });
        Some([x?, y?, z?])
    };
    let m = measurement.read();
    rsx! {
        Button {size:ButtonSize::Sm, id:"measure",aria_pressed:"{m.active}", disabled:!available && !m.active,
            onclick:move |_|{
                let active=!measurement.peek().active;
                measurement.set(Measurement {active,..Default::default()});
            }, if m.active {"End measurement"}else{"Measure"}}
        if m.active && available {
            div {class:"grid gap-2 min-w-0 text-xs",
                if anchors {
                    "Pick two surface points or use anchors on the selected row. World XYZ in mm."
                } else {
                    "Pick two points on the preview. Mesh estimates use world XYZ in mm."
                }
                {children}
                details{
                    summary{"Enter a point · world coordinates (mm)"}
                    div{class:"grid grid-cols-3 gap-1",for (i,axis) in ["X","Y","Z"].into_iter().enumerate(){
                        label{"{axis}" input{class:"input input-sm w-full",r#type:"number",step:"any",value:"{xyz.read()[i]}",oninput:move |e|xyz.write()[i]=e.value()}}
                    }}
                    button{class:"btn btn-sm",disabled:point().is_none(),onclick:move |_|if let Some(p)=point(){measurement.write().add(p,"entered");},
                        if m.points.len()==1{"Set point B"}else{"Set point A"}
                    }
                }
                output {id:"distance",class:"whitespace-pre-line tabular-nums",aria_live:"polite","{m.summary()}"}
            }
        }
    }
}
