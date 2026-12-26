use cad_workspace::{assembly, query, services, shell};
use dioxus::prelude::*;

fn main() {
    cad_workspace::launch(app);
}

fn app() -> Element {
    let debug = use_hook(|| query().has("debug"));
    let application = use_hook(|| services::Application::Studio {
        parts: query().has("parts"),
    });
    let author = cad_studio::use_author(application.solid_editing(), query().has("new"));
    let desk = services::use_desk(
        application,
        "solid-part",
        author.blank(),
        use_callback(|()| {}),
    );
    let modeling = author.active(desk);
    let pending = author.pending();
    let shell::Document {
        ready,
        valid,
        project,
        standalone_edited,
        ..
    } = shell::use_document(desk, pending);
    let mesh = use_memo(move || desk.preview_plain());
    let mount = (desk.revision_key)();
    rsx! {
        shell::Frame{
            desk,title:"CAD Studio",status:author.status(desk),debug,ready,valid,project,standalone_edited,
            modeling,pending,blank:author.blank(),mesh,picking_current:author.picking_current(),
            primary:rsx!{cad_studio::NewPart{desk,author,valid}},
            create:rsx!{},isolation:rsx!{},options:export_options(desk,ready),
            onkey:move |e|author.key(e),
            onpick:move |event|author.pick(event),
            ondimension:move |id|author.dimension(id),
            onprepare:move |_|desk.prepare.open(None),
            if modeling {
                cad_studio::Editor {desk,author,debug,ready}
            } else {
                shell::Inputs{desk,before:rsx!{},
                    if application.editor(&desk.design.read().model)==services::Editor::Assembly {
                        assembly::Inspector{key:"assembly-{mount}",desk}
                    }
                }
            }
        }
    }
}

// Read-only designs have no configuration form to present validation warnings.
// Keep them visible during downloads, scoped to the current accepted job.
fn export_options(desk: cad_workspace::projects::Desk, ready: bool) -> Element {
    let design = desk.design.read();
    if desk.application().editor(&design.model) != services::Editor::Inspect
        || desk.engine.accepted_job(&design).is_none()
    {
        return rsx! {};
    }
    let manifest = desk.engine.manifest();
    let warnings: Vec<_> = manifest["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["warning"] == true)
        .filter_map(|d| d["message"].as_str())
        .collect();
    rsx! {
        if !warnings.is_empty() {
            div { id:"design-warnings",role:"status",class:"rounded-field bg-warning text-warning-content p-2 text-xs",
                strong {"Design warnings"}
                ul {class:"list-disc pl-4",
                    for message in warnings { li { "{message}" } }
                }
            }
        }
        if manifest["formats"].as_array().is_some_and(|formats|formats.iter().any(|f|f=="prototype")){
            button{id:"prototype",class:"btn btn-sm",disabled:!ready,
                onclick:move |_|desk.engine.export(cad_runtime::ExportFormat::Prototype,None),
                "Prototype ZIP · 3MF + STLs only"
            }
        }
    }
}
