use super::*;

#[derive(Clone, Default)]
pub(super) struct Settings {
    pub accepted: bool,
    bottom: bool,
    radial: bool,
    blind: bool,
    pub(super) profile: String,
}

impl From<&Hole> for Settings {
    fn from(h: &Hole) -> Self {
        Self {
            accepted: true,
            bottom: h.bottom,
            radial: h.radial,
            blind: matches!(h.end, HoleEnd::Blind { .. }),
            profile: match h.head {
                HoleHead::Plain => "",
                HoleHead::Counterbore { .. } => "bore",
                HoleHead::Countersink { .. } => "sink",
            }
            .into(),
        }
    }
}

impl Settings {
    pub fn fields(&self) -> Vec<(String, String)> {
        let mut fields = vec![
            ("thickness", ""),
            ("diameter", "4mm"),
            ("clearance", "0mm"),
            ("overrun", "1mm"),
        ];
        if self.blind {
            fields.push(("depth", "4mm"));
        }
        match self.profile.as_str() {
            "bore" => fields.extend([("mouth", "8mm"), ("recess", "2mm")]),
            "sink" => fields.extend([("mouth", "8mm"), ("angle", "90deg")]),
            _ => (),
        }
        fields
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect()
    }

    pub fn bind(&self, p: &[String]) -> Hole {
        let i = 4 + usize::from(self.blind);
        Hole {
            thickness: p[0].clone(),
            diameter: p[1].clone(),
            clearance: p[2].clone(),
            overrun: p[3].clone(),
            bottom: self.bottom,
            radial: self.radial,
            end: if self.blind {
                HoleEnd::Blind {
                    depth: p[4].clone(),
                }
            } else {
                HoleEnd::Through
            },
            head: match self.profile.as_str() {
                "bore" => HoleHead::Counterbore {
                    mouth: p[i].clone(),
                    recess: p[i + 1].clone(),
                },
                "sink" => HoleHead::Countersink {
                    mouth: p[i].clone(),
                    angle: p[i + 1].clone(),
                },
                _ => HoleHead::Plain,
            },
        }
    }
}

pub(super) fn stock(doc: &Document, target: &str) -> String {
    let Some(feature) = doc.history.iter().find(|f| f.id == target) else {
        return String::new();
    };
    let id = match &feature.op {
        Operation::Box { height, .. }
        | Operation::RoundedBox { height, .. }
        | Operation::Cylinder { height, .. }
        | Operation::Obround { height, .. } => height,
        Operation::Extrude {
            sketch,
            depth,
            direction: Normal::Positive,
            ..
        } if doc.history.iter().any(|f| {
            f.id == sketch.id && matches!(&f.op,Operation::Sketch(s) if s.plane==Plane::Xy)
        }) =>
        {
            depth
        }
        _ => return String::new(),
    };
    doc.parameters
        .iter()
        .find(|p| &p.id == id)
        .map(|p| p.symbol.clone())
        .unwrap_or_default()
}

fn update(f: &mut Form, edit: impl FnOnce(&mut Settings)) {
    let old = std::mem::take(&mut f.fields);
    edit(&mut f.hole);
    f.cutter_fields();
    for (key, value) in &mut f.fields {
        if let Some((_, prev)) = old.iter().find(|(k, _)| k == key) {
            value.clone_from(prev);
        }
    }
}

pub(super) fn controls(ui: Ui, f: &Form, d: &Document) -> Element {
    let h = &f.hole;
    let ids: Vec<_> = f.fields.iter().map(|(k, _)| k.clone()).collect();
    let values = f
        .fields
        .iter()
        .filter_map(|(k, v)| {
            d.parse_expression(v)
                .and_then(|e| d.evaluate_expression(&e))
                .ok()
                .map(|v| (k.clone(), v))
        })
        .collect();
    let section = h.bind(&ids).section(&values);
    rsx! {
        fieldset{class:"grid gap-1 text-xs",
            legend{"Reference: XY · Z = underside, thickness to top. Check the stock binding."}
            if !f.options.existing {
                label{input{id:"hole-accept",r#type:"checkbox",checked:h.accepted,onchange:move |e|ui.change(|f|f.hole.accepted=e.checked())}
                    " Use M6.45 cutter · earlier readers refuse this file. Keep a backup."}
                select{id:"hole-head",aria_label:"Recess type",class:"select select-sm w-full",value:"{h.profile}",onchange:move |e|ui.change(|f|update(f,|h|h.profile=e.value())),
                    option{value:"","Plain"} option{value:"bore","Counterbore"} option{value:"sink","Countersink · included angle"}
                }
                label{input{id:"hole-blind",r#type:"checkbox",checked:h.blind,onchange:move |e|ui.change(|f|update(f,|h|h.blind=e.checked()))}" Blind (off: through)"}
            }
            label{input{id:"hole-bottom",r#type:"checkbox",checked:h.bottom,onchange:move |e|ui.change(|f|f.hole.bottom=e.checked())}" Bottom entry (off: top)"}
            label{input{id:"hole-radial",r#type:"checkbox",checked:h.radial,onchange:move |e|ui.change(|f|f.hole.radial=e.checked())}" Radial clearance (off: diametral), mm"}
            if f.fields[0].1.is_empty(){p{"Enter the stock thickness, for example 6mm, and check the Z position."}}
            else {match section{
                Err(e)=>rsx!{p{role:"alert","{e}"}},
                Ok(s)=>{
                    let k=88./s.thickness.max(s.mouth);
                    let a=k*s.shaft/2.;
                    let b=k*s.mouth/2.;
                    let r=k*s.recess;
                    let y=k*s.depth;
                    let t=k*s.thickness;
                    let path=format!("M {} 0 H {b} V {r} H {a} V {y} H {} V {r} H {} V 0 Z", -b,-a,-b);
                    let profile=if h.profile=="sink"{format!("M {} 0 H {b} L {a} {r} V {y} H {} V {r} Z",-b,-a)}else{path};
                    rsx!{
                        svg{view_box:"-72 -5 144 98",height:"98",role:"img","aria-label":"Analytic section in stock",
                            g{transform:if h.bottom{format!("translate(0 {t}) scale(1 -1)")}else{"".into()},
                                rect{x:"-70",width:"140",height:"{t}",fill:"currentColor",opacity:"0.3"}
                                path{d:profile,fill:"var(--color-base-100)",stroke:"currentColor"}
                            }
                        }
                        p{"Entry Ø{s.mouth:.3} → Ø{s.shaft:.3} · recess {s.recess:.3} · floor {s.thickness-s.depth:.3} mm"}
                    }
                }
            }}
        }
    }
}
