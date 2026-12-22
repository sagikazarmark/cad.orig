use parameters::Design;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{File, HtmlAnchorElement};

pub async fn reference(file: File) -> Result<Design, String> {
    if file.size() > 262_144. {
        return Err("Use a single-solid STEP file up to 256 KiB.".into());
    }
    let text = wasm_bindgen_futures::JsFuture::from(file.text())
        .await
        .ok()
        .and_then(|v| v.as_string())
        .ok_or("Could not read the STEP file.")?;
    Ok(Design::new(
        &generators::assembly::reference::Reference::import(text),
    ))
}

pub async fn load(file: File) -> Result<Design, String> {
    if file.size() > 1_048_576. {
        return Err("Use a design JSON file smaller than 1 MiB.".into());
    }
    let text = wasm_bindgen_futures::JsFuture::from(file.text())
        .await
        .ok()
        .and_then(|v| v.as_string())
        .ok_or("Could not read the file.")?;
    generators::preflight(text.as_bytes(), 1_048_576)
        .map_err(|d| format!("{}: {}", d.path, d.message))?;
    let mut design: Design =
        serde_json::from_str(&text).map_err(|e| format!("Invalid design: {e}"))?;
    dioxus_parameters::normalize_numbers(&mut design.parameters);
    if design.model == "assembly" {
        return generators::assembly::v2::migrate(&design)
            .map_err(|issues| format!("{}: {}", issues[0].path, issues[0].message));
    }
    if let Some(issue) = generators::validate(&design)
        .into_iter()
        .find(|d| !d.warning)
    {
        return Err(format!("{}: {}", issue.path, issue.message));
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
