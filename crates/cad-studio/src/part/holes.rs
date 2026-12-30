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
    // Keep expressions, including incomplete edits, for inactive options.
    cache: std::collections::BTreeMap<String, String>,
}

impl From<&Hole> for Settings {
    fn from(h: &Hole) -> Self {
        Self {
            advanced: false,
            accepted: true,
            cache: Default::default(),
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
    let cache_key = |key: &str, h: &Settings| {
        if key == "mouth" {
            format!("mouth-{}", h.profile)
        } else {
            key.to_string()
        }
    };
    for (key, value) in &old {
        let name = cache_key(key, &f.hole);
        f.hole.cache.insert(name, value.clone());
    }
    edit(&mut f.hole);
    if f.options.existing {
        f.fields = f.hole.fields();
    } else {
        f.cutter_fields();
    }
    // Scope choices belong to a named dimension, not its old row number.
    let remap = |indices: &std::collections::BTreeSet<usize>| {
        indices
            .iter()
            .filter_map(|&i| f.fields.iter().position(|(key, _)| *key == old[i].0))
            .collect()
    };
    f.shared = remap(&f.shared);
    f.options.detached = remap(&f.options.detached);
    for (key, value) in &mut f.fields {
        if let Some(prev) = f.hole.cache.get(&cache_key(key, &f.hole)) {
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
                select{id:"hole-head",aria_label:"Recess type",class:"select select-sm w-full",value:"{h.profile}",onchange:move |e|ui.change(|f|update(f,|h|h.profile=e.value())),
                    option{value:"","Plain"} option{value:"bore","Counterbore"} option{value:"sink","Countersink · included angle"}
                }
                label{input{id:"hole-blind",r#type:"checkbox",checked:h.blind,onchange:move |e|ui.change(|f|update(f,|h|h.blind=e.checked()))}" Blind hole" if !h.blind {" · Through stock"}}
            if !f.options.existing {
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

// Show a true-scale plan for the first tool on known centred stock. Cuts,
// rounds and patterns still need the kernel's final boundary check.
fn footprint(
    f: &Form,
    d: &Document,
    values: &std::collections::BTreeMap<String, (Unit, f64)>,
    mouth: f64,
) -> Option<Element> {
    let x = values.get("x")?.1;
    let y = values.get("y")?.1;
    let mut target = f.options.ports.first()?;
    let plan = d.compile().ok()?;
    let (w, h, round) = loop {
        match &d.history.iter().find(|feature| feature.id == *target)?.op {
            Operation::Cylinder { diameter, .. } => {
                let size = plan.values[diameter].1;
                break (size, size, true);
            }
            Operation::Box { width, depth, .. } | Operation::RoundedBox { width, depth, .. } => {
                break (plan.values[width].1, plan.values[depth].1, false);
            }
            Operation::Difference { target: t, .. }
            | Operation::Pocket { target: t, .. }
            | Operation::Chamfer { target: t, .. }
            | Operation::Fillet { target: t, .. } => target = &t.id,
            _ => return None,
        }
    };
    let r = mouth / 2.;
    let outside = if round {
        x.hypot(y) + r >= w / 2.
    } else {
        x.abs() + r >= w / 2. || y.abs() + r >= h / 2.
    };
    let k = 46. / (x.abs() + r).max(y.abs() + r).max(w.max(h) / 2.);
    Some(rsx! {
        div{class:"hole-plan flex items-center gap-2",
            svg{view_box:"-50 -50 100 100",width:"96",height:"96",role:"img","aria-label":"Top view of entry on stock envelope",
                rect{x:-w*k/2.,y:-h*k/2.,width:w*k,height:h*k,rx:if round{w*k/2.}else{0.},stroke:"currentColor",fill:"var(--selected)"}
                path{d:"M-5 0H5 M0 -5V5",stroke:"currentColor"}
                circle{cx:x*k,cy:-y*k,r:r*k,stroke:if outside{"var(--color-error)"}else{"var(--color-primary)"},stroke_width:"2",fill:"none"}
            }
            div{"First entry · X {x:.2}, Y {y:.2} mm"
                if outside {p{class:"text-error","Entry reaches or crosses the stock edge."}}
                button{class:"btn btn-sm",onclick:move |_|reveal("dim-x".into()),"Edit X and Y"}
            }
        }
    })
}

pub(super) fn section(f: &Form, d: &Document) -> Element {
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
                        if let Some(top)=footprint(f,d,&values,s.mouth){{top}}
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
