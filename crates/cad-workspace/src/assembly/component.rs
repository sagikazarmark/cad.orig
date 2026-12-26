use super::*;
use crate::projects::Desk;
use cad_documents::editing::Authority;
use cad_solid::{self as solid, editing::explain};

#[derive(Clone, PartialEq)]
struct Start {
    epoch: usize,
    authority: Authority,
    source: Design,
}

impl Start {
    fn current(&self, desk: Desk) -> bool {
        let e = desk.assembly();
        desk.application().solid_editing()
            && self.epoch == e.session.peek().epoch
            && self.authority == desk.authority()
            && self.source == *e.design.peek()
            && e.session.peek().action == Action::Component
    }
}

#[component]
pub(super) fn EditComponent(
    probe: CadEngine,
    desk: Desk,
    occurrence: String,
    part: Design,
) -> Element {
    let editor = desk.assembly();
    let start = use_hook(move || Start {
        epoch: editor.session.peek().epoch,
        authority: desk.authority(),
        source: editor.design.peek().clone(),
    });
    let doc = editor.doc();
    let source = solid::Document::open(&part).expect("validated snapshot");
    let definition = &doc
        .instances
        .iter()
        .find(|o| o.id == occurrence)
        .unwrap()
        .definition;
    let copies = doc
        .instances
        .iter()
        .filter(|o| &o.definition == definition)
        .map(|o| format!("{} ({})", o.name, o.id))
        .collect::<Vec<_>>();
    let mut fork = use_signal(|| None::<bool>);
    let mut text = use_signal(|| {
        source
            .parameters
            .iter()
            .map(|p| source.display_expression(&p.expr).unwrap())
            .collect::<Vec<_>>()
    });
    let mut bypass = use_signal(|| {
        source
            .history
            .iter()
            .map(|f| f.suppressed)
            .collect::<Vec<_>>()
    });
    let mut preview = use_signal(|| None::<Design>);
    // Both entry and Preview replace the focused button. Keep Escape
    // inside the editor, including while a worker reply is outstanding.
    use_effect(move || {
        preview.read();
        crate::focus::focus("cancel-component".into());
    });
    let mut error = use_signal(String::new);
    let candidate =
        move |source: &solid::Document, scope: bool, occurrence: &str| -> Result<Design, String> {
            let mut edits = vec![];
            for (p, value) in source.parameters.iter().zip(text.peek().iter()) {
                if *value != source.display_expression(&p.expr).map_err(explain)? {
                    edits.push(solid::Edit::Formula {
                        id: p.id.clone(),
                        text: value.clone(),
                    });
                }
            }
            for (f, &suppressed) in source.history.iter().zip(bypass.peek().iter()) {
                if f.suppressed != suppressed {
                    edits.push(solid::Edit::Suppress {
                        id: f.id.clone(),
                        suppressed,
                    });
                }
            }
            let mut session = solid::Session::new(source.clone()).map_err(explain)?;
            session
                .apply(solid::Command {
                    expected_revision: 0,
                    action: solid::Action::Batch { edits },
                })
                .map_err(explain)?;
            let next = editor
                .doc()
                .edit_snapshot(occurrence, scope, Design::new(session.document()))
                .map_err(|issues| {
                    issues
                        .into_iter()
                        .map(explain)
                        .collect::<Vec<_>>()
                        .join("; ")
                })?;
            let design = cad_documents::project::checked(Design::new(&next))?;
            editor.library.check_change(&design)?;
            Ok(design)
        };
    rsx! {
        div{class:"grid gap-2",
            h2{class:"font-semibold","Edit component · {occurrence}"}
            p{"Shared by "{copies.join(", ")}}
            button{id:"cancel-component",class:"btn btn-sm",onclick:move |_|editor.cancel(),"Cancel component edit"}
            if let Some(design)=preview(){
                Review{probe,desk,start:start.clone(),design,occurrence:occurrence.clone(),onback:move |_|preview.set(None)}
            }else{
                button{id:"shared-edit",class:"btn btn-sm",aria_pressed:fork()==Some(false),onclick:move |_|fork.set(Some(false)),"Shared definition · all {copies.len()}"}
                button{id:"fork-edit",class:"btn btn-sm",disabled:copies.len()<2,aria_pressed:fork()==Some(true),onclick:move |_|fork.set(Some(true)),"Independent fork · {occurrence} only"}
                if let Some(scope)=fork(){
                    p{"Part-local expressions · preview in world coordinates"}
                    for (i,p) in source.parameters.iter().enumerate(){
                        label{key:"{p.id}","{p.symbol} · {p.label}"
                            input{id:"component-{p.id}",class:"input input-sm w-full",value:"{text.read()[i]}",oninput:move |e|{text.write()[i]=e.value();error.set(String::new());}}
                        }
                    }
                    for (i,f) in source.history.iter().enumerate().filter(|(_,f)|matches!(f.op,solid::Operation::Difference{..})){
                        label{input{r#type:"checkbox",checked:bypass.read()[i],onchange:move |e|bypass.write()[i]=e.checked()}" Suppress {f.label} ({f.id})"}
                    }
                    if !error().is_empty(){p{role:"alert","{error} · Check bindings. Cancel to detach in place."}}
                    button{id:"preview-component",class:"btn btn-sm",onclick:move |_|{
                        if !start.current(desk){error.set("Stale assembly revision".into());return;}
                        match candidate(&source,scope,&occurrence){
                            Ok(design)=>preview.set(Some(design)),
                            Err(e)=>error.set(e)
                        }
                    },"Preview component"}
                }
            }
        }
    }
}

// Immutable proposal per mount; only the document's display worker can render it.
#[component]
fn Review(
    probe: CadEngine,
    desk: Desk,
    start: Start,
    design: Design,
    occurrence: String,
    onback: EventHandler<()>,
) -> Element {
    let editor = desk.assembly();
    let crate::views::Settings { mut inspection, .. } = use_context();
    use_drop(move || {
        probe.clear_display();
        inspection.set(None);
    });
    let request = design.clone();
    use_effect(move || probe.display(request.clone(), false));
    let doc = parameters::decode::<Document>(&design.parameters).unwrap();
    let active = doc
        .instances
        .iter()
        .find(|o| o.id == occurrence)
        .unwrap()
        .definition
        .clone();
    let placements = doc.resolve().unwrap();
    let instances = doc.instances.clone();
    let expected = design.clone();
    use_effect(move || {
        if probe.showing(&expected, false)
            && let Some(scene) = probe.preview()
        {
            let mut bodies = scene.bodies().to_vec();
            for b in &mut bodies {
                if instances[b.instance.0 as usize].definition != active {
                    b.color = [0.21, 0.27, 0.32];
                }
            }
            if let Ok(context) = preview::Scene::new(bodies) {
                inspection.set(Some((Geometry::from(context), "Component preview".into())));
            }
        }
    });
    let mut error = use_signal(String::new);
    rsx! {
        p{role:"status","World preview · {probe.status()}"}
        for (o,pose) in doc.instances.iter().zip(placements){
            small{"{o.id} → {o.definition} · "{format!("{:.3?} mm",pose.translation())}}
        }
        if !error().is_empty(){p{role:"alert","{error}"}}
        button{class:"btn btn-sm",onclick:move |_|onback.call(()),"Back to dimensions"}
        button{id:"confirm-component",class:"btn btn-sm btn-primary",disabled:!probe.showing(&design,false)||inspection.read().is_none(),onclick:move |_|{
            if !start.current(desk)||!probe.showing(&design,false){error.set("Stale assembly revision".into());return;}
            if let Err(e)=editor.library.check_change(&design){error.set(e);return;}
            editor.cancel();
            editor.change(Change::Replace(doc.clone()));
        },"Confirm component"}
    }
}
