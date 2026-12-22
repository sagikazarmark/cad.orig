use super::Editor;
use daisy::components::button::{Button, ButtonSize};
use dioxus::prelude::*;
use dioxus_viewport::Marker;

#[derive(Default)]
pub struct Measurement {
    pub(crate) active: bool,
    points: Vec<([f64; 3], bool)>,
}

impl Measurement {
    pub(crate) fn push(&mut self, point: [f64; 3], analytic: bool) {
        if self.points.len() == 2 {
            self.points.clear();
        }
        self.points.push((point, analytic));
    }

    pub(crate) fn markers(&self) -> Vec<Marker> {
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
        let mut lines = String::new();
        for (i, ([x, y, z], analytic)) in self.points.iter().enumerate() {
            let label = ["A", "B"][i];
            let source = if *analytic { "anchor" } else { "mesh" };
            lines.push_str(&format!("{label} ({source}) {x:.3}, {y:.3}, {z:.3}\n"));
        }
        if let [(a, ana), (b, anb)] = self.points.as_slice() {
            let [x, y, z] = [0, 1, 2].map(|i| b[i] - a[i]);
            let distance = x.hypot(y).hypot(z);
            let source = if *ana && *anb {
                "Analytic"
            } else {
                "Mesh estimate"
            };
            lines.push_str(&format!(
                "ΔXYZ {x:.3}, {y:.3}, {z:.3}\n{source} · {distance:.3} mm"
            ));
        }
        lines
    }
}

#[component]
pub fn Measure(mut editor: Editor, ready: bool) -> Element {
    let m = editor.measurement.read();
    let available = ready && !(editor.exploded)();
    let doc = (editor.design.read().model == "assembly").then(|| editor.doc());
    let index = doc
        .as_ref()
        .and_then(|doc| {
            doc.instances
                .iter()
                .position(|o| o.id == editor.session.read().selected)
        })
        .unwrap_or(0);
    rsx! {
        Button {size:ButtonSize::Sm, id:"measure",aria_pressed:"{m.active}", disabled:!available && !m.active,
            onclick:move |_|{
                let active=!editor.measurement.peek().active;
                editor.measurement.set(Measurement {active,..Default::default()});
            }, if m.active {"End measurement"}else{"Measure"}}
        if m.active && available {
            div {class:"grid gap-2 min-w-0 text-xs",
                "Pick two surface points or use anchors on the selected row. World XYZ in mm."
                if let Some(doc)=doc && let Ok(poses)=doc.resolve() && !editor.hidden.read().contains(&doc.instances[index].id) {
                    for (name,anchor) in doc.anchors(index) {
                        {let point=poses[index].compose(anchor).translation();
                        rsx!{ Button {size:ButtonSize::Xs,key:"{name}","data-measure":name.clone(),
                            onclick:move |_| editor.measurement.write().push(point,true),{dioxus_parameters::placement::anchor_label(&name)}} }}
                    }
                }
                output {id:"distance",class:"whitespace-pre-line tabular-nums",aria_live:"polite","{m.summary()}"}
            }
        }
    }
}
