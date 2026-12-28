//! Local publication works on a frozen copy of one accepted native build.
use cad_documents::solid_inputs::package::{Field, Publication};
use cad_workspace::{
    focus,
    projects::{Desk, confirm},
    templates::{self, Installed},
};
use dioxus::prelude::*;
use parameters::{
    Design, Diagnostic,
    descriptor::{ModelIdentity, Preset},
};
use serde_json::Value;
use wasm_bindgen::JsCast;

#[derive(Clone, PartialEq)]
struct Row {
    id: String,
    selected: bool,
    value: f64,
    label: String,
    help: String,
    limits: [String; 3],
}

fn choices(source: &Design) -> Vec<Row> {
    Publication::choices(source)
        .unwrap_or_default()
        .into_iter()
        .map(|(id, label, value)| Row {
            id,
            selected: false,
            value,
            label,
            help: format!("Default: {value} mm"),
            limits: [
                value.min(0.1).to_string(),
                (value * 3.).clamp(100., 10000.).max(value).to_string(),
                "0.1".into(),
            ],
        })
        .collect()
}

impl Row {
    fn field(&self) -> Result<Field, String> {
        let parse = |i: usize| {
            self.limits[i]
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("{}: enter numeric limits and step.", self.id))
        };
        Ok(Field {
            key: self.id.clone(),
            parameter: self.id.clone(),
            label: self.label.clone(),
            description: self.help.clone(),
            unit: "mm".into(),
            minimum: parse(0)?,
            maximum: parse(1)?,
            step: parse(2)?,
        })
    }
}

fn explain(d: Diagnostic) -> String {
    format!("{} {}", d.path, d.message)
}

#[component]
pub(super) fn Publish(desk: Desk, ready: bool) -> Element {
    let mut ticket = use_signal(|| None);
    let rows = use_memo(move || choices(&desk.design.read()));
    if rows.read().is_empty() {
        return rsx! {};
    }
    rsx! {
        button{id:"publish-template",class:"btn btn-sm",disabled:!ready,
            onclick:move |_|{
                if ready && !desk.prepare.active() {
                    ticket.set(desk.engine.retained_build(&desk.design.peek(),false));
                }
            },"Export Customizer template"}
        if let Some(accepted)=ticket(){
            Publisher{desk,accepted,initial:rows,onclose:move |_|{
                ticket.set(None);
                focus::focus("publish-template".into());
            }}
        }
    }
}

#[component]
fn Publisher(
    desk: Desk,
    accepted: cad_runtime::Ticket,
    initial: Memo<Vec<Row>>,
    onclose: EventHandler<()>,
) -> Element {
    let source = use_hook(|| desk.design.peek().clone());
    let mut rows = use_signal(|| initial.peek().clone());
    let mut metadata = use_signal(|| Publication {
        identity: ModelIdentity {
            source: "local".into(),
            id: "part".into(),
            revision: "1".into(),
        },
        name: "Custom part".into(),
        description: "Adjust the dimensions in millimetres.".into(),
        notice: "Private design. Check permissions before sharing.".into(),
        fields: vec![],
        presets: vec![],
    });
    let mut preview = use_signal(|| None::<Installed>);
    let mut error = use_signal(String::new);
    let current =
        desk.engine.retained_build(&source, false) == Some(accepted) && !desk.prepare.active();
    let closed = use_hook(move || {
        std::rc::Rc::new(wasm_bindgen::closure::Closure::<dyn Fn()>::new(move || {
            onclose.call(())
        }))
    });
    let cleanup = closed.clone();
    use_drop(move || {
        if let Some(el) = focus::element("template-publisher") {
            let _ = el.remove_event_listener_with_callback(
                "close",
                cleanup.as_ref().as_ref().unchecked_ref(),
            );
        }
    });
    let m = metadata.read();
    let names = [
        "Template name",
        "Namespace",
        "Template ID",
        "Revision",
        "Description",
        "Rights and attribution",
    ];
    let values = [
        &m.name,
        &m.identity.source,
        &m.identity.id,
        &m.identity.revision,
        &m.description,
        &m.notice,
    ];
    rsx! {
        dialog {id:"template-publisher",aria_label:"Export Customizer template",
            class:"m-auto max-h-[90dvh] w-[min(42rem,94vw)] overflow-auto rounded-box bg-base-100 p-5 text-base-content shadow-xl backdrop:bg-black/50",
            onmounted:move |_|{
                let shown=focus::element("template-publisher")
                    .and_then(|el|el.dyn_into::<web_sys::HtmlDialogElement>().ok())
                    .is_some_and(|d|d.add_event_listener_with_callback("close",closed.as_ref().as_ref().unchecked_ref()).is_ok() && d.show_modal().is_ok());
                if !shown {onclose.call(());}
            },
            onkeydown:move |event|{
                event.stop_propagation();
                if event.modifiers().intersects(Modifiers::CONTROL|Modifiers::META) && event.key().to_string().eq_ignore_ascii_case("s"){event.prevent_default();}
            },
            div{class:"flex items-center justify-between",
                h2{class:"text-lg font-bold","Export Customizer template"}
                button{class:"btn btn-sm",onclick:move |_|onclose.call(()),"Cancel"}
            }
            p{class:"my-3 text-sm","Download a local copy for Customizer. It includes the full part history and private parameters. Your original stays unchanged."}
            if !current {
                p{role:"alert","The accepted part changed. Close and reopen this dialog."}
            }else if let Some(installed)=preview(){
                Preview{desk,accepted,source:source.clone(),metadata,installed,onclose,
                    back:move |_|{
                        if metadata.peek().presets.is_empty() || confirm("Discard the preview presets and edit the fields?"){
                            metadata.write().presets.clear();
                            preview.set(None);
                        }
                    }}
            }else{
                div{class:"grid gap-3 sm:grid-cols-2",
                    for (i,label) in names.into_iter().enumerate(){
                        label{class:"grid gap-1 text-xs",class:if i>=4{"sm:col-span-2"},"{label}"
                            input{class:"input input-sm w-full","value":values[i].clone(),
                                oninput:move |e|{
                                    let mut m=metadata.write();
                                    let field=match i{0=>&mut m.name,1=>&mut m.identity.source,2=>&mut m.identity.id,
                                        3=>&mut m.identity.revision,4=>&mut m.description,_=>&mut m.notice};
                                    *field=e.value();
                                }}
                        }
                    }
                }
                h3{class:"mt-5 font-semibold","Public dimensions"}
                p{class:"mb-3 text-xs","Choose up to 16 lengths. Applied values become defaults. Formulas stay read-only."}
                for (i,row) in rows.read().iter().enumerate(){
                    div {key:"{row.id}","data-publish":row.id.clone(),class:"border-t border-base-300 py-2",
                        div {class:"flex items-center gap-2",
                            label{class:"flex flex-1 items-center gap-2 wrap-anywhere",
                                input{r#type:"checkbox",class:"checkbox checkbox-sm",checked:row.selected,
                                    onchange:move |e|rows.write()[i].selected=e.checked()}
                                "{row.id} · {row.value} mm"
                            }
                            button{class:"btn btn-xs",disabled:i==0,aria_label:"Move {row.id} up",
                                onclick:move |_|rows.write().swap(i,i-1),"Up"}
                            button{class:"btn btn-xs",disabled:i+1==rows.read().len(),aria_label:"Move {row.id} down",
                                onclick:move |_|rows.write().swap(i,i+1),"Down"}
                        }
                        if row.selected{
                            div {class:"mt-2 grid gap-2 text-xs sm:grid-cols-2",
                                label{"Label" input{class:"input input-sm w-full","value":row.label.clone(),
                                    oninput:move |e|rows.write()[i].label=e.value()}}
                                label{"Help text" input{class:"input input-sm w-full","value":row.help.clone(),
                                    oninput:move |e|rows.write()[i].help=e.value()}}
                                div{class:"grid grid-cols-3 gap-2 sm:col-span-2",
                                    for (j,label) in ["Minimum","Maximum","Step"].into_iter().enumerate(){
                                        label{"{label}" input{class:"input input-sm w-full",inputmode:"decimal",
                                            "value":row.limits[j].clone(),oninput:move |e|rows.write()[i].limits[j]=e.value()}}
                                    }
                                }
                            }
                        }
                    }
                }
                if !error.read().is_empty(){p{role:"alert",class:"my-2 text-error","{error}"}}
                button {class:"btn btn-primary mt-3",disabled:!rows.read().iter().any(|r|r.selected),
                    onclick:move |_|{
                        let mut compile=||{
                            metadata.write().fields=rows.peek().iter().filter(|r|r.selected).map(Row::field).collect::<Result<_,_>>()?;
                            metadata.peek().clone().compile(&source).and_then(Installed::new).map_err(explain)
                        };
                        match compile(){
                            Ok(model)=>{error.set(String::new());preview.set(Some(model));}
                            Err(e)=>error.set(e),
                        }
                    },"Preview form"}
            }
        }
    }
}

#[component]
fn Preview(
    desk: Desk,
    accepted: cad_runtime::Ticket,
    source: Design,
    mut metadata: Signal<Publication>,
    installed: Installed,
    back: EventHandler<()>,
    onclose: EventHandler<()>,
) -> Element {
    let engine = cad_runtime::use_cad_engine();
    let draft = use_signal(|| None::<(Value, Design)>);
    let mut name = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut consent = use_signal(|| false);
    let checked = move || {
        draft
            .read()
            .as_ref()
            .is_some_and(|(_, d)| engine.showing(d, false))
    };
    let ready = checked();
    let original = source.clone();
    rsx! {
        button{class:"btn btn-sm mb-3",onclick:move |_|back.call(()),"Edit fields"}
        div{class:"grid gap-5 sm:grid-cols-2",
            div{
                h3{class:"font-semibold wrap-anywhere","{metadata.read().name}"}
                FormPreview {installed,engine,draft}
                p{role:"status",class:"mt-2 text-xs",
                    if ready { "Geometry checked" } else {"{engine.status()}"}
                }
            }
            div{class:"grid content-start gap-2",
                h3{class:"font-semibold","Presets"}
                p{class:"text-xs","Try values in the form, then add a named preset. The applied part supplies the defaults."}
                input{class:"input input-sm w-full",aria_label:"Preset name",placeholder:"Preset name",
                    "value":name(),oninput:move |e|name.set(e.value())}
                button{class:"btn btn-sm",disabled:!ready||name.read().trim().is_empty(),
                    onclick:move |_|{
                        if !checked(){return;}
                        let Some((values,_))=draft() else {return};
                        let mut next=metadata.peek().clone();
                        next.presets.push(Preset{name:name.peek().trim().to_owned(),values});
                        match next.clone().compile(&original){
                            Ok(_)=>{metadata.set(next);name.set(String::new());error.set(String::new());}
                            Err(d)=>error.set(explain(d)),
                        }
                    },"Add preset"}
                for (i,preset) in metadata.read().presets.iter().enumerate(){
                    div{class:"flex items-center justify-between gap-2 wrap-anywhere","{preset.name}"
                        button{class:"btn btn-xs",aria_label:"Remove {preset.name}",
                            onclick:move |_|{metadata.write().presets.remove(i);},"Remove"}
                    }
                }
            }
        }
        if !error.read().is_empty(){p{role:"alert",class:"my-2 text-error","{error}"}}
        label{class:"my-4 flex items-center gap-2 text-sm",
            input{r#type:"checkbox",class:"checkbox checkbox-sm",checked:consent(),onchange:move |e|consent.set(e.checked())}
            "I can share the full construction and included notices."
        }
        button{class:"btn btn-primary",disabled:!ready||!consent(),onclick:move |_|{
            if !checked() || !consent() || desk.prepare.active() || desk.engine.retained_build(&source,false)!=Some(accepted){return;}
            let result=metadata.peek().clone().compile(&source).map_err(explain)
                .and_then(|p|templates::download(&p,p.initial(),"part.cad-template.json"));
            match result{
                Ok(())=>{let mut feedback=desk.feedback;feedback.set("Download started: part.cad-template.json".into());onclose.call(());}
                Err(e)=>error.set(e),
            }
        },"Download template"}
    }
}

#[component]
fn FormPreview(
    installed: Installed,
    engine: cad_runtime::CadEngine,
    mut draft: Signal<Option<(Value, Design)>>,
) -> Element {
    rsx! {
        templates::Form{installed,engine,onedit:move |(values,design):(Value,Option<Design>)|{
            if let Some(d)=design {
                engine.display(d.clone(),false);
                draft.set(Some((values,d)));
            }else{
                engine.generate(None);
                draft.set(None);
            }
        }}
    }
}
