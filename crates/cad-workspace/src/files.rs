use parameters::Design;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{File, HtmlAnchorElement};

// File.text() strips a BOM and replaces invalid UTF-8 before validation.
async fn read_bytes(file: File) -> Result<Vec<u8>, JsValue> {
    let data = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await?;
    Ok(js_sys::Uint8Array::new(&data).to_vec())
}

/// Read a bounded JSON object without silently replacing duplicate members
/// or malformed UTF-8. Callers still validate their own document format.
pub async fn read_json(
    file: dioxus::html::FileData,
    limit: usize,
) -> Result<serde_json::Value, String> {
    if file.size() > limit as u64 {
        return Err(format!("Choose a JSON file of at most {limit} bytes."));
    }
    let bytes = file
        .read_bytes()
        .await
        .map_err(|_| "Could not read the file.")?;
    cad_input::preflight(&bytes, limit).map_err(|d| d.message)?;
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid JSON file.")?;
    if !value.is_object() {
        return Err("Expected a JSON object.".into());
    }
    Ok(value)
}

pub async fn reference(file: File) -> Result<Design, String> {
    if file.size() > 262_144. {
        return Err("Use a single-solid STEP file up to 256 KiB.".into());
    }
    let bytes = read_bytes(file)
        .await
        .map_err(|_| "Could not read the STEP file.")?;
    let text = String::from_utf8(bytes)
        .ok()
        .filter(|text| {
            text.bytes()
                .all(|b| matches!(b, b' '..=b'~' | b'\r' | b'\n' | b'\t'))
        })
        .ok_or("Use printable ASCII STEP text, tabs and line breaks only.")?;
    Ok(Design::new(&cad_assembly::reference::Reference::import(
        text,
    )))
}

use crate::templates::{Installed, Opening};

enum Document {
    Project,
    Design(Design),
    Template(Installed),
}

async fn load_document(file: File, templates: bool) -> Result<Document, String> {
    if file
        .name()
        .to_ascii_lowercase()
        .ends_with(".cadproject.json")
    {
        return Ok(Document::Project);
    }
    if file.size() > cad_input::DESIGN_BYTES as f64 {
        return Err(
            "Designs are limited to 1 MiB. For a project backup, use Projects → Open in session."
                .into(),
        );
    }
    let bytes = read_bytes(file)
        .await
        .map_err(|_| "Could not read the file.")?;
    cad_input::preflight(&bytes, cad_input::DESIGN_BYTES)
        .map_err(|d| format!("{}: {}", d.path, d.message))?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "Use UTF-8 for design JSON.")?;
    let mut design: Design = match serde_json::from_str(text) {
        Ok(d) => d,
        Err(e) => {
            let value = serde_json::from_str::<serde_json::Value>(text).unwrap_or_default();
            if value.get("project_version").is_some() {
                return Ok(Document::Project);
            }
            if value.get("kind").is_some() {
                if !templates {
                    return Err("Open this template in Customizer.".into());
                }
                return cad_documents::solid_inputs::package::Template::read(&bytes)
                    .and_then(Installed::new)
                    .map(Document::Template)
                    .map_err(|d| format!("{} {}: {}", d.code, d.path, d.message));
            }
            return Err(format!("Invalid design: {e}"));
        }
    };
    parameters::normalize_numbers(&mut design.parameters);
    if design.model == "assembly" {
        design = cad_documents::assembly::v2::Document::migrate(&design)
            .map_err(|issues| format!("{}: {}", issues[0].path, issues[0].message))?;
    } else if let Some(issue) = cad_documents::validate(&design)
        .into_iter()
        .find(|d| !d.warning)
    {
        if issue.code == "model.unknown" {
            return Err(format!(
                "{}: {} (v{}). Keep the original JSON and reopen it with this generator installed.",
                issue.path, issue.message, design.model_version
            ));
        }
        return Err(format!("{}: {}", issue.path, issue.message));
    }
    // The downloadable representation must be reopenable even when the
    // original compact file fit comfortably within the limit.
    if serde_json::to_vec_pretty(&design).unwrap().len() > cad_input::DESIGN_BYTES {
        return Err("Saved design JSON would exceed the 1 MiB import limit.".into());
    }
    Ok(Document::Design(design))
}

pub async fn load(file: File) -> Result<Design, String> {
    match load_document(file, false).await? {
        Document::Project => Err("Use Projects → Open in session for this backup.".into()),
        Document::Design(d) => Ok(d),
        Document::Template(_) => Err("Open templates in Customizer.".into()),
    }
}

pub fn save_text(name: &str, json: &str) -> Result<(), JsValue> {
    let a: HtmlAnchorElement = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .create_element("a")?
        .dyn_into()?;
    a.set_href(&format!(
        "data:application/json;charset=utf-8,{}",
        js_sys::encode_uri_component(json)
    ));
    a.set_download(name);
    a.click();
    Ok(())
}

use dioxus::prelude::*;

pub const DOWNLOAD_DESIGN: &str = "Download design JSON";

pub fn download_design(desk: crate::projects::Desk, design: &Design) {
    let title = (&*desk.design.peek() == design
        && (desk.library.active() || desk.filename.peek().is_some()))
    .then(|| desk.file_title());
    download_named(desk, design, title.as_deref());
}

pub(crate) fn download_named(
    mut desk: crate::projects::Desk,
    design: &Design,
    title: Option<&str>,
) {
    let name = if let Some(title) = title {
        title
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || matches!(c, '-' | '_') {
                    c
                } else {
                    '-'
                }
            })
            .collect::<String>()
    } else {
        design.model.clone()
    };
    let filename = format!("{name}.json");
    if save_text(&filename, &serde_json::to_string_pretty(design).unwrap()).is_err() {
        desk.feedback.set(String::new());
        desk.message
            .set("Could not download the design JSON.".into());
    } else {
        desk.feedback.set(format!("Download started: {filename}"));
    }
}

#[component]
pub fn Actions(
    desk: crate::projects::Desk,
    valid: bool,
    embedded: bool,
    onimport: dioxus::prelude::EventHandler<Design>,
) -> dioxus::prelude::Element {
    use daisy::components::{
        button::{Button, ButtonSize},
        file_input::FileInput,
        label::{Label, LabelAppearance},
    };
    use dioxus::web::WebEventExt;
    let crate::projects::Desk {
        library,
        design,
        mut import_id,
        mut message,
        ..
    } = desk;
    let mut checking = use_signal(|| None::<(u64, Installed)>);
    let customizer = desk.application() == crate::services::Application::Customizer;
    let template = desk.in_template();
    let label = if template {
        "Download variant"
    } else {
        DOWNLOAD_DESIGN
    };
    rsx! {
                    if template || checking.read().as_ref().is_some_and(|(id,_)|*id==import_id()) {
                        Opening{desk,checking}
                    }
                    Label {
                        html_for: "import", title:"Open JSON", appearance: LabelAppearance::None,
                        class: "file btn btn-sm relative overflow-hidden focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-primary",
                        svg { "aria-hidden": "true", class: "file-icon size-4", view_box: "0 0 24 24", fill: "none",
                            stroke: "currentColor", stroke_width: 2, stroke_linejoin: "round",
                            path { d: "M3 19V5h7l2 3h8v3M3 19l3-8h16l-3 8Z" }
                        }
                        span{class:"file-label","Open JSON"}
                        FileInput {
                            id: "import", accept: ".json", aria_label: "Open JSON",
                            class: "absolute inset-0 h-full w-full cursor-pointer opacity-0",
                            onchange: move |e: FormEvent| {
                                let input = e.data().as_web_event().target().unwrap()
                                    .unchecked_into::<web_sys::HtmlInputElement>();
                                let Some(file) = input.files().and_then(|list| list.get(0)) else { return };
                                input.set_value("");
                                import_id += 1;
                                checking.set(None);
                                let id = import_id();
                                spawn(async move {
                                    let result = load_document(file.clone(),customizer).await;
                                    if import_id() != id { return; }
                                    match result {
                                        Ok(Document::Design(_)) if desk.in_template()=>message.set("Go back to your design before opening a native file.".into()),
                                        Ok(Document::Project) if desk.in_template()=>message.set("Return to your design before opening a project.".into()),
                                        Ok(Document::Project)=>{
                                            if crate::projects::confirm("Open this project backup in this tab? Choose Save as copy in Projects to keep it locally."){
                                                desk.import(file,false);
                                            }
                                        }
                                        Ok(Document::Design(d)) => {
                                            let before=*desk.revision_key.peek();
                                            onimport.call(d);
                                            if before!=*desk.revision_key.peek() && !library.active(){
                                                let mut filename=desk.filename;
                                                let name=file.name();
                                                let stem=name.rsplit_once('.').filter(|(_,ext)|ext.eq_ignore_ascii_case("json")).map_or(name.as_str(),|(stem,_)|stem).trim();
                                                filename.set((!stem.is_empty()).then(||stem.chars().take(80).collect()));
                                            }
                                        }
                                        Ok(Document::Template(_)) if library.active()=>message.set("Templates open outside projects. Open Customizer in a new tab with ?model=washer to keep this project open.".into()),
                                        Ok(Document::Template(model))=>{
                                            message.set(String::new());
                                            checking.set(Some((id,model)));
                                        }
                                        Err(m) => message.set(m),
                                    }
                                });
                            },
                        }
                    }
                    Button {
                        id: "save", title:label, size: ButtonSize::Sm, disabled: !valid || template && !desk.engine.can_export(),
                        aria_describedby: embedded.then_some("source-save"),
                        onclick: move |_| {
                            if template {desk.save_variant();return;}
                            download_design(desk,&design.peek());
                        },
                        svg {class:"file-icon", width:"18", height:"18", view_box:"0 0 24 24", fill:"none",
                            "aria-hidden":"true", stroke:"currentColor",stroke_width:2,stroke_linecap:"round",stroke_linejoin:"round",
                            path{d:"M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5"}
                        }
                        span{class:"file-label","{label}"}
                        span{class:"compact-file-label","aria-hidden":"true",if template {"Variant"} else {"JSON"}}
                    }

    }
}
