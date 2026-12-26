use parameters::Design;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{File, HtmlAnchorElement};

// File.text() strips a BOM and replaces invalid UTF-8 before validation.
async fn read_bytes(file: File) -> Result<Vec<u8>, JsValue> {
    let data = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await?;
    Ok(js_sys::Uint8Array::new(&data).to_vec())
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

pub async fn load(file: File) -> Result<Design, String> {
    if file.size() > cad_input::DESIGN_BYTES as f64 {
        return Err("Use a design JSON file smaller than 1 MiB.".into());
    }
    let bytes = read_bytes(file)
        .await
        .map_err(|_| "Could not read the file.")?;
    cad_input::preflight(&bytes, cad_input::DESIGN_BYTES)
        .map_err(|d| format!("{}: {}", d.path, d.message))?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "Use UTF-8 for design JSON.")?;
    let mut design: Design =
        serde_json::from_str(text).map_err(|e| format!("Invalid design: {e}"))?;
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
    Ok(design)
}

pub fn save(design: &Design) -> Result<(), JsValue> {
    save_text(
        &format!("{}.json", design.model),
        &serde_json::to_string_pretty(design).unwrap(),
    )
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
#[component]
pub fn Actions(
    desk: crate::projects::Desk,
    valid: bool,
    embedded: bool,
    onimport: dioxus::prelude::EventHandler<Design>,
) -> dioxus::prelude::Element {
    use crate::files;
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
    let mut feedback = desk.feedback;
    rsx! {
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
                                let id = import_id();
                                spawn(async move {
                                    let result = files::load(file).await;
                                    if import_id() != id { return; }
                                    match result {
                                        Ok(d) => { onimport.call(d); }
                                        Err(m) => message.set(m),
                                    }
                                });
                            },
                        }
                    }
                    Button {
                        id: "save", title:"Download design JSON", size: ButtonSize::Sm, disabled: !valid,
                        aria_describedby: embedded.then_some("source-save"),
                        onclick: move |_| {
                            library.save();
                            if files::save(&design()).is_err() {
                                message.set("Could not save this configuration".into());
                            } else {
                                feedback.set("Design JSON download started".into());
                            }
                        },
                        svg {class:"file-icon", width:"18", height:"18", view_box:"0 0 24 24", fill:"none",
                            "aria-hidden":"true", stroke:"currentColor",stroke_width:2,stroke_linecap:"round",stroke_linejoin:"round",
                            path{d:"M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5"}
                        }
                        span{class:"file-label","Download design JSON"}
                    }

    }
}
