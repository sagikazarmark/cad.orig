use super::*;

/// A projection only: keep the original feature IDs, order and commands.
/// A reused tool must remain independently visible.
pub(super) struct Drill<'a> {
    pub members: Vec<&'a Feature>,
    pub title: String,
    pub position: String,
}

pub(super) fn groups<'a>(doc: &'a Document, plan: &Explanation) -> Vec<Drill<'a>> {
    let exclusive = |id: &str| {
        if doc.root.id == id
            || doc
                .history
                .iter()
                .flat_map(|f| f.op.links())
                .filter(|l| l.id == id)
                .count()
                != 1
        {
            return None;
        }
        doc.history.iter().find(|f| f.id == id && !f.suppressed)
    };
    doc.history
        .iter()
        .filter_map(|cut| {
            let Operation::Difference { cutters, .. } = &cut.op else {
                return None;
            };
            let [link] = cutters.as_slice() else {
                return None;
            };
            let mut member = exclusive(&link.id)?;
            let mut members = vec![cut, member];
            if let Operation::RectangularPattern { input, .. } = &member.op {
                member = exclusive(&input.id)?;
                members.push(member);
            }
            let Operation::Translate { input, x, y, z } = &member.op else {
                return None;
            };
            let tool = exclusive(&input.id)?;
            let Operation::SurfaceHole(h) = &tool.op else {
                return None;
            };
            let section = h.section(&plan.values).ok()?;
            members.push(tool);
            members.reverse();
            let end = if h.end == HoleEnd::Through {
                "Through"
            } else {
                "Blind"
            };
            Some(Drill {
                members,
                title: format!("Drill Ø{} · {end}", section.shaft),
                position: format!(
                    "X {} · Y {} · Z {} mm",
                    plan.values[x].1, plan.values[y].1, plan.values[z].1
                ),
            })
        })
        .collect()
}

#[derive(Clone, Default)]
pub(super) struct Settings {
    pub advanced: bool,
    pub accepted: bool,
    bottom: bool,
    radial: bool,
    blind: bool,
    pub(super) profile: String,
}

impl From<&Hole> for Settings {
    fn from(h: &Hole) -> Self {
        Self {
            advanced: false,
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
        Operation::Difference { target, .. }
        | Operation::Fillet { target, .. }
        | Operation::Chamfer { target, .. }
        | Operation::Pocket { target, .. } => return stock(doc, &target.id),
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

/// Default to a face defined by the target's height parameter and base
/// plane. Re-evaluating the height moves the entry face with the stock.
pub(super) fn anchor(f: &mut Form, d: &Document) {
    let target = &f.options.ports[0];
    let height = stock(d, target);
    f.hole.advanced = height.is_empty();
    f.fields[0].1 = height;
    if let Some((_, z)) = f.fields.iter_mut().find(|(k, _)| k == "z") {
        *z = "0mm".into();
    }
}

pub(super) fn visible(f: &Form, key: &str) -> bool {
    let drill = f.options.cutter == "Surface hole" || f.kind == "Surface hole" && f.grouped;
    !drill || f.hole.advanced || !matches!(key, "z" | "thickness" | "overrun" | "clearance")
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

pub(super) fn controls(ui: Ui, f: &Form) -> Element {
    let h = &f.hole;
    rsx! {
        fieldset{class:"grid gap-1 text-xs",
            legend{"Entry face · parallel to XY"}
            label{input{id:"hole-bottom",r#type:"checkbox",checked:h.bottom,onchange:move |e|ui.change(|f|f.hole.bottom=e.checked())}
                if h.bottom{" Bottom face · drill upward"}else{" Use bottom face · currently drilling from top"}}
            if !f.options.existing {
                select{id:"hole-head",aria_label:"Recess type",class:"select select-sm w-full",value:"{h.profile}",onchange:move |e|ui.change(|f|update(f,|h|h.profile=e.value())),
                    option{value:"","Plain"} option{value:"bore","Counterbore"} option{value:"sink","Countersink · included angle"}
                }
                label{input{id:"hole-blind",r#type:"checkbox",checked:h.blind,onchange:move |e|ui.change(|f|update(f,|h|h.blind=e.checked()))}" Blind hole" if !h.blind {" · Through stock"}}
                button{class:"btn btn-sm",onclick:move |_|ui.change(|f|{
                    for (key,value) in &mut f.fields {if matches!(key.as_str(),"x"|"y"){*value="0mm".into();}}
                }),"Centre on X 0, Y 0"}
            }
            button{class:"btn btn-sm",aria_expanded:h.advanced,onclick:move |_|{
                let mut state=ui.state;
                let mut s=state.write();
                s.form.hole.advanced= !s.form.hole.advanced;
            },
                if h.advanced{"Hide construction settings"}else{"Construction settings"}
            }
            if h.advanced || f.options.existing && !f.grouped {
                small{"Z is the underside. Link thickness to stock height. For free cuts and notches, use Subtract with a cylinder."}
                label{input{id:"hole-radial",r#type:"checkbox",checked:h.radial,onchange:move |e|ui.change(|f|f.hole.radial=e.checked())}" Radial clearance (off: diametral), mm"}
                if !f.options.existing{
                    label{input{id:"repeat",r#type:"checkbox",checked:f.options.pattern,onchange:move |e|ui.change(|f|{
                        f.options.pattern=e.checked();update(f,|_|{});
                    })}" Pattern this tool"}
                }
            }
        }
    }
}

pub(super) fn section(ui: Ui, f: &Form, d: &Document) -> Element {
    let h = &f.hole;
    let ids: Vec<_> = f.fields.iter().map(|(k, _)| k.clone()).collect();
    let values = f
        .fields
        .iter()
        .filter_map(|(k, v)| {
            d.parse_expression(&dimension_text(k, v))
                .and_then(|e| d.evaluate_expression(&e))
                .ok()
                .map(|v| (k.clone(), v))
        })
        .collect();
    let section = h.bind(&ids).section(&values);
    rsx! {
        div{class:"grid gap-1 text-xs",
            if !f.options.existing {
                label{input{id:"hole-accept",r#type:"checkbox",checked:h.accepted,onchange:move |e|ui.change(|f|f.hole.accepted=e.checked())}
                    " Save a parametric hole. Readers before M6.45 cannot open it. Keep the original JSON for older versions."}
            }
            if f.fields[0].1.is_empty(){p{"Enter a stock parameter or a fixed thickness and check Z."}}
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
                        small{"Requested section · {s.thickness:.2} mm stock. Apply checks the cut."}
                        svg{view_box:"-72 -5 144 98",height:"98",role:"img","aria-label":"Tool in assumed stock",
                            g{transform:if h.bottom{format!("translate(0 {t}) scale(1 -1)")}else{"".into()},
                                rect{x:"-70",width:"140",height:"{t}",fill:"currentColor",opacity:"0.3"}
                                path{d:profile,fill:"var(--color-base-100)",stroke:"currentColor"}
                            }
                        }
                        p{"Entry Ø{s.mouth:.3} → Ø{s.shaft:.3} · recess {s.recess:.3} mm"
                            if h.blind{" · required floor {s.thickness-s.depth:.3} mm"}else{" · through"}}
                    }
                }
            }}
        }
    }
}
