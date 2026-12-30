//! Sketch inputs are distinct from the solid and pattern operand menus.
use super::*;

pub(super) const KINDS: [&str; 4] = ["Extrude", "Revolve", "Additive", "Pocket"];
pub(super) const REVOLVE_HINT: &str = "For Revolve, draw a closed L on XZ with six horizontal and \
    vertical lines to the right of X = 0. Put the wide flange at the bottom. Add a construction \
    line from (0, 0) to (0, 20) in the same sketch.";

pub(super) fn needs_target(kind: &str) -> bool {
    matches!(kind, "Additive" | "Pocket")
}

pub(super) fn operation(kind: &str) -> bool {
    KINDS.contains(&kind)
}

pub(super) fn matches_search(kind: &str, query: &str) -> bool {
    matches_command(
        match kind {
            "Additive" => "Additive boss",
            "Revolve" => "Revolve bushing",
            _ => kind,
        },
        query,
    )
}

#[derive(Clone, Default)]
pub(super) struct Settings {
    pub(super) name: String,
    axis: String,
    negative: bool,
    // Keep an uncommitted blind expression across mode switches. Through-all
    // has no active field, parameter binding or formula edit.
    saved_depth: Option<String>,
}

impl Settings {
    pub fn new(kind: &str) -> Self {
        Self {
            negative: kind == "Pocket",
            ..Self::default()
        }
    }

    fn normal(&self) -> Normal {
        if self.negative {
            Normal::Negative
        } else {
            Normal::Positive
        }
    }
}

fn extent(f: &mut Form, through: bool) {
    if through {
        if let Some((_, text)) = f.fields.pop() {
            f.profile.saved_depth = Some(text);
        }
    } else if let Some(text) = f.profile.saved_depth.take() {
        f.fields.push(("depth".into(), text));
    }
}

pub(super) fn load(f: &mut Form, op: &Operation) {
    match op {
        Operation::Revolve {
            profile,
            axis,
            direction,
            ..
        } => {
            f.profile.name.clone_from(profile);
            f.profile.axis.clone_from(axis);
            f.profile.negative = *direction == SweepDirection::Negative;
        }
        Operation::Extrude {
            profile, direction, ..
        }
        | Operation::Additive {
            profile, direction, ..
        }
        | Operation::Pocket {
            profile, direction, ..
        } => {
            f.profile.name.clone_from(profile);
            f.profile.negative = *direction == Normal::Negative;
            if matches!(
                op,
                Operation::Pocket {
                    depth: PocketDepth::ThroughAll,
                    ..
                }
            ) {
                extent(f, true);
            }
        }
        _ => {}
    }
}

pub(super) fn changes(old: &Form, f: &Form, result: &mut Vec<String>) {
    for (i, (a, b)) in old.options.ports.iter().zip(&f.options.ports).enumerate() {
        if a != b {
            result.push(format!("{}: {a} → {b}", port(&f.kind, i).1));
        }
    }
    if old.profile.name != f.profile.name {
        result.push(format!(
            "Profile: {} → {}",
            old.profile.name, f.profile.name
        ));
    }
    if old.profile.axis != f.profile.axis {
        result.push(format!("Axis: {} → {}", old.profile.axis, f.profile.axis));
    }
    if old.profile.negative != f.profile.negative {
        let sign = if f.profile.negative {
            "Negative"
        } else {
            "Positive"
        };
        result.push(format!("Direction: {sign}"));
    }
    if old.fields.len() != f.fields.len() {
        result.push(match f.fields.first() {
            Some((_, text)) => format!("Blind depth: {text}"),
            None => "Through all · depth unlinked".into(),
        });
    }
}

fn sketch<'a>(features: &'a [Feature], id: &str) -> Option<&'a Sketch> {
    match &features.iter().find(|f| f.id == id)?.op {
        Operation::Sketch(s) => Some(s),
        _ => None,
    }
}

// An accepted Extrude with four boundary edges is a plain rectangle. The
// compiler checks new candidates against solved geometry, including clearance.
fn target_plane(features: &[Feature], feature: &Feature) -> Option<Plane> {
    let Operation::Extrude {
        sketch: source,
        profile,
        ..
    } = &feature.op
    else {
        return None;
    };
    let s = sketch(features, &source.id)?;
    s.profiles
        .iter()
        .any(|p| p.id == *profile && p.edges.len() == 4)
        .then_some(s.plane)
}

// Build the operation menus from solved geometry, keeping the original
// seeds and profile IDs untouched in the document.
pub(super) fn solved(
    features: &[Feature],
    values: &std::collections::BTreeMap<String, (Unit, f64)>,
) -> Vec<Feature> {
    features
        .iter()
        .cloned()
        .map(|mut f| {
            if let Operation::Sketch(sketch) = &mut f.op {
                match sketch.solve(values) {
                    Ok(solution) => {
                        *sketch = solution.sketch.clone();
                        sketch.profiles.retain(|p| {
                            if p.edges.len() == 6 {
                                solution.revolve_profile(&p.id).is_ok()
                            } else {
                                solution.extrusion_size(&p.id).is_ok()
                            }
                        });
                    }
                    Err(_) => sketch.profiles.clear(),
                }
            }
            f
        })
        .collect()
}

pub(super) fn unique(kind: &str, features: &[Feature], id: &str) -> String {
    let mut matches = features
        .iter()
        .filter(|f| f.id == id)
        .filter_map(|f| match &f.op {
            Operation::Sketch(s) => Some(s),
            _ => None,
        })
        .flat_map(|s| s.profiles.iter().filter(move |p| compatible(kind, s, p)));
    match (matches.next(), matches.next()) {
        (Some(p), None) => p.id.clone(),
        _ => String::new(),
    }
}

fn compatible(kind: &str, s: &Sketch, p: &Profile) -> bool {
    if kind != "Revolve"
        && let [id] = p.edges.as_slice()
    {
        return s.circles.iter().any(|c| c.id == *id && !c.construction);
    }
    let lines = match kind {
        "Extrude" => 4,
        "Revolve" if s.plane == Plane::Xz => 6,
        _ => return false,
    };
    p.edges.len() == lines
        && p.edges
            .iter()
            .all(|id| s.lines.iter().any(|l| l.id == *id && !l.construction))
}

fn available(kind: &str, s: &Sketch) -> bool {
    (kind != "Revolve" || s.lines.iter().any(|l| l.construction))
        && s.profiles.iter().any(|p| compatible(kind, s, p))
}

pub(super) fn enabled(kind: &str, features: &[Feature], selected: Option<&Feature>) -> bool {
    let fits = |feature: &Feature| {
        let Operation::Sketch(s) = &feature.op else {
            return false;
        };
        available(kind, s)
            && (!needs_target(kind)
                || features
                    .iter()
                    .any(|target| target_plane(features, target) == Some(s.plane)))
    };
    match selected {
        Some(feature) => features
            .iter()
            .find(|f| f.id == feature.id)
            .is_some_and(fits),
        None => features.iter().any(fits),
    }
}

pub(super) fn start(
    kind: &str,
    doc: Option<&Document>,
    selected: &str,
    staged: Option<&Feature>,
) -> Vec<String> {
    let Some(doc) = doc else {
        return vec![staged.map(|f| f.id.clone()).unwrap_or_default()];
    };
    let source = sketch(&doc.history, selected).filter(|s| available(kind, s));
    let mut ports = vec![];
    if needs_target(kind) {
        let target = [selected, &doc.root.id].into_iter().find(|id| {
            doc.history.iter().any(|f| {
                f.id == *id
                    && target_plane(&doc.history, f)
                        .is_some_and(|plane| source.is_none_or(|s| plane == s.plane))
            })
        });
        ports.push(target.unwrap_or_default().into());
    }
    ports.push(if source.is_some() {
        selected.into()
    } else {
        String::new()
    });
    ports
}

pub(super) fn links(f: &Form, features: &[Feature]) -> Result<Vec<Link>, String> {
    let (id, targets) = f.options.ports.split_last().ok_or("Choose a sketch")?;
    let s = sketch(features, id).ok_or("Choose a sketch")?;
    if !s
        .profiles
        .iter()
        .any(|p| p.id == f.profile.name && compatible(&f.kind, s, p))
    {
        return Err("Choose a named profile in this sketch.".into());
    }
    if f.kind == "Revolve"
        && !s
            .lines
            .iter()
            .any(|line| line.construction && line.id == f.profile.axis)
    {
        return Err("Choose a construction line on X = 0 pointing toward +Z.".into());
    }
    let mut links = vec![];
    if let [target] = targets {
        if !features
            .iter()
            .any(|item| item.id == *target && target_plane(features, item) == Some(s.plane))
        {
            return Err("Choose a rectangular extrusion on the same plane.".into());
        }
        links.push(Link {
            id: target.clone(),
            role: Role::Solid,
        });
    }
    links.push(Link {
        id: id.clone(),
        role: Role::Sketch,
    });
    Ok(links)
}

pub(super) fn bind(f: &Form, ids: &[String], links: &[Link]) -> Result<Operation, String> {
    let profile = f.profile.name.clone();
    let direction = f.profile.normal();
    let depth = || ids.first().cloned().ok_or("Enter a depth");
    Ok(match (f.kind.as_str(), links) {
        ("Extrude", [sketch]) => Operation::Extrude {
            sketch: sketch.clone(),
            profile,
            direction,
            depth: depth()?,
        },
        ("Revolve", [sketch]) => Operation::Revolve {
            sketch: sketch.clone(),
            profile,
            axis: f.profile.axis.clone(),
            angle: ids.first().cloned().ok_or("Enter an angle")?,
            direction: if f.profile.negative {
                SweepDirection::Negative
            } else {
                SweepDirection::Positive
            },
        },
        ("Additive", [target, sketch]) => Operation::Additive {
            target: target.clone(),
            sketch: sketch.clone(),
            profile,
            direction,
            depth: depth()?,
        },
        ("Pocket", [target, sketch]) => Operation::Pocket {
            target: target.clone(),
            sketch: sketch.clone(),
            profile,
            direction,
            depth: if f.profile.saved_depth.is_some() {
                PocketDepth::ThroughAll
            } else {
                PocketDepth::Blind(depth()?)
            },
        },
        _ => return Err("Check the target and sketch.".into()),
    })
}

fn axes(plane: Plane) -> (&'static str, &'static str) {
    match plane {
        Plane::Xy => ("+Z", "−Z"),
        Plane::Xz => ("−Y", "+Y"),
        Plane::Yz => ("+X", "−X"),
    }
}

// Blank parts have no viewport or accepted document. Report the dimension
// from the actual first-solid candidate, without publishing a temporary root.
type Diagram = (&'static str, [f64; 3], bool);
pub(super) fn first_preview(s: &State) -> Result<(String, Option<Diagram>), String> {
    let (_, _, first) = s.prepare(true, None)?;
    let doc = first.ok_or("Choose a first solid.")?;
    let plan = doc.compile().map_err(explain)?;
    match doc
        .history
        .iter()
        .find(|f| f.id == doc.root.id)
        .map(|f| &f.op)
    {
        Some(Operation::Extrude {
            sketch,
            profile,
            direction,
            depth,
        }) => {
            let (pos, neg) = axes(plan.solutions[&sketch.id].sketch.plane);
            let axis = if *direction == Normal::Positive {
                pos
            } else {
                neg
            };
            let solved = &plan.solutions[&sketch.id];
            let [w, h] = solved.extrusion_size(profile).map_err(explain)?;
            let kind = if solved
                .sketch
                .profiles
                .iter()
                .any(|p| p.id == *profile && p.edges.len() == 1)
            {
                "Cylinder"
            } else {
                "Box"
            };
            Ok((
                format!("{profile} · {} mm along {axis}", plan.values[depth].1),
                Some((
                    kind,
                    [w, h, plan.values[depth].1],
                    *direction == Normal::Negative,
                )),
            ))
        }
        Some(Operation::Revolve {
            profile,
            axis,
            angle,
            direction,
            ..
        }) => {
            let sign = if *direction == SweepDirection::Positive {
                "+"
            } else {
                "−"
            };
            Ok((
                format!(
                    "{profile} · {sign}{}° around +Z · axis {axis}",
                    plan.values[angle].1
                ),
                None,
            ))
        }
        _ => Err("Choose a profile for the first solid.".into()),
    }
}

fn axis_control(ui: Ui, f: &Form, current: Option<&Sketch>, plan: Option<&Explanation>) -> Element {
    let staged = current
        .filter(|_| plan.is_none())
        .and_then(|s| s.solve(ui.state.peek().first_dimensions.values()).ok());
    let solved = plan
        .and_then(|p| p.solutions.get(&f.options.ports[0]))
        .or(staged.as_ref());
    let choices: Vec<_> = solved
        .into_iter()
        .flat_map(Solution::revolve_axes)
        .collect();
    rsx! {
        label{"Axis · +Z"
            select{id:"revolve-axis",class:"select select-sm w-full min-w-0",disabled:choices.is_empty(),value:"{f.profile.axis}",
                onchange:move |e|ui.change(|f|f.profile.axis=e.value()),
                option{value:"",selected:f.profile.axis.is_empty(),"Choose construction line…"}
                for line in &choices {
                    option{value:"{line.id}",selected:line.id==f.profile.axis,"{line.id} · {line.start} → {line.end}"}
                }
            }
        }
        if current.is_some() && choices.is_empty() {
            small{role:"alert","Cancel and edit the sketch. Draw a construction line upward along X = 0, for example from (0, 0) to (0, 20)."}
        }
    }
}

pub(super) fn controls(
    ui: Ui,
    f: &Form,
    features: &[Feature],
    plan: Option<&Explanation>,
) -> Element {
    let target = needs_target(&f.kind);
    let revolve = f.kind == "Revolve";
    let i = usize::from(target);
    let ports = &f.options.ports;
    let source = &ports[i];
    let current = sketch(features, source);
    let plane = features
        .iter()
        .find(|item| item.id == ports[0])
        .and_then(|item| target_plane(features, item));
    let mismatch = current.zip(plane).is_some_and(|(s, p)| s.plane != p);
    let (pos, neg) = current
        .map(|s| s.plane)
        .or(plane)
        .map(axes)
        .unwrap_or(("", ""));
    let (outward, entry) = if f.profile.negative {
        (neg, pos)
    } else {
        (pos, neg)
    };
    let through = f.profile.saved_depth.is_some();
    let choices = features.to_vec();
    let solved = current.and_then(|s| {
        plan.and_then(|p| p.solutions.get(source).cloned())
            .or_else(|| s.solve(ui.state.peek().first_dimensions.values()).ok())
    });
    rsx! {
        if target {
            small{"Use a circle on the target plane. Leave at least 0.1 mm to every side of the rectangle."}
            label{"Target"
                select{id:"port-0",class:"select select-sm w-full min-w-0",value:"{ports[0]}",
                    onchange:move |e|ui.change(|f|f.options.ports[0]=e.value()),
                    option{value:"",selected:ports[0].is_empty(),"Choose rectangular extrusion…"}
                    for (j,item) in features.iter().enumerate(){
                        if let Some(p)=target_plane(features,item) {
                            option{value:"{item.id}",selected:item.id==ports[0],"{j+1}. {item.label} · "{format!("{p:?}").to_uppercase()}}
                        }
                    }
                }
            }
        } else if revolve {
            small{"Use six horizontal and vertical lines on XZ. Keep the profile at least 0.1 mm to the right of X = 0, with the wider flange at the bottom."}
        } else {
            small{"Extrude an axis-aligned rectangle or circle from the sketch plane."}
        }
        label{"Sketch"
            select{id:"port-{i}",class:"select select-sm w-full min-w-0",value:"{source}",disabled:(ui.blank)(),
                onchange:move |e|ui.change(|f|{
                    f.options.ports[i]=e.value();
                    f.profile.name=unique(&f.kind,&choices,&e.value());
                    f.profile.axis.clear();
                }),
                option{value:"",selected:source.is_empty(),"Choose sketch…"}
                for (j,item) in features.iter().enumerate(){
                    if let Operation::Sketch(s)=&item.op {
                        option{value:"{item.id}",selected:source==&item.id,disabled:!available(&f.kind,s)||plane.is_some_and(|p|p!=s.plane),
                            "{j+1}. {item.label} · "{format!("{:?}",s.plane).to_uppercase()}
                        }
                    }
                }
            }
        }
        if mismatch {
            small{role:"alert","Choose a sketch on the target plane."}
        }
        label{"Profile"
            select{id:"profile",class:"select select-sm w-full min-w-0",disabled:current.is_none()||mismatch,value:"{f.profile.name}",
                onchange:move |e|ui.change(|f|f.profile.name=e.value()),
                option{value:"",selected:f.profile.name.is_empty(),"Choose named profile…"}
                if let Some(s)=current{
                    for p in &s.profiles{
                        option{value:"{p.id}",selected:p.id==f.profile.name,disabled:!compatible(&f.kind,s,p),
                            "{p.id} · " if !compatible(&f.kind,s,p) {"Unavailable"} else if p.edges.len()==1 {"Circle"} else if p.edges.len()==4 {"Rectangle"} else {"{p.edges.len()} edges"}
                        }
                    }
                }
            }
        }
        if let Some([w,h])=solved.as_ref().and_then(|v|v.extrusion_size(&f.profile.name).ok()){
            small{"Profile size · {w:.2} × {h:.2} mm"}
        }
        if revolve {
            {axis_control(ui,f,current,plan)}
        }
        label{"Direction"
            select{id:"direction",class:"select select-sm w-full min-w-0",onchange:move |e|ui.change(|f|f.profile.negative=e.value()=="negative"),
                option{value:"positive",selected:!f.profile.negative,if revolve {"Positive · +X toward +Y"} else {"Positive normal {pos}"}}
                option{value:"negative",selected:f.profile.negative,if revolve {"Negative · +X toward −Y"} else {"Negative normal {neg}"}}
            }
        }
        if f.kind=="Pocket" {
            label{"Extent"
                select{id:"pocket-depth",class:"select select-sm w-full min-w-0",onchange:move |e|ui.change(|f|extent(f,e.value()=="through_all")),
                    option{value:"blind",selected:!through,"Blind"}
                    option{value:"through_all",selected:through,"Through all"}
                }
            }
            if !entry.is_empty() {
                small{"Cut from the {entry} face toward {outward}." if !through {" Leave at least 0.1 mm below the pocket."}}
            }
        } else if target && !outward.is_empty() {
            small{"The boss grows outward from the {outward} face by the depth you enter."}
        }
        if revolve {
            small{"Saved revolves need a reader with revolve support (M9.5+). Keep the original JSON for older readers."}
        } else {
            small{"Saved profile operations need a reader with sketch extrusion support (M9.4+). Keep the original JSON for older readers."}
        }
    }
}
