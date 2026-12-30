use cad_workspace::{query, services, shell};
use dioxus::prelude::*;

fn main() {
    cad_workspace::launch(app);
}

fn app() -> Element {
    let app = customizer::use_customizer();
    let debug = use_hook(|| query().has("debug"));
    let desk = services::use_desk(
        services::Application::Customizer,
        "nuc-rackmount",
        false,
        use_callback(move |()| app.reset()),
    );
    let shell::Document {
        ready,
        valid,
        project,
        external,
        standalone_edited,
    } = shell::use_document(desk, false);
    let mesh = use_memo(move || app.preview(desk));
    rsx! {
        shell::Frame{
            desk,title:"Customizer",status:desk.engine.status(),debug,ready,valid,project,standalone_edited,
            modeling:false,pending:false,blank:false,mesh,picking_current:false,choosing:app.choosing(),
            primary:rsx!{},
            create:rsx!{customizer::Create{app,project}},
            isolation:rsx!{customizer::Isolation{desk,ready}},
            options:rsx!{customizer::ExportOptions{desk,ready}},
            onkey:move |e|app.key(desk,e),
            onpick:move |event:cad_workspace::views::PickEvent|app.pick(desk,event.hit),
            ondimension:move |_|{},
            onprepare:move |_|desk.prepare.open_with_policy(app.label(desk),desk.in_template()),
            customizer::Inputs{app,desk,ready,valid,project,external}
        }
    }
}
