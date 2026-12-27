//! Private configuration for a matching, installed browser catalog entry.
use super::{Entry, Preview, render};
use cad_workspace::files;
use dioxus::prelude::*;
use serde_json::{Value, json};

const LIMIT: usize = 8192;
const KIND: &str = "mucad-config";
const VERSION: u64 = 1;

// Remount after each selection so choosing the same file again still fires.
#[component]
pub(super) fn Picker(
    id: &'static str,
    label: &'static str,
    description: &'static str,
    ticket: u64,
    disabled: bool,
    onchange: EventHandler<FormEvent>,
) -> Element {
    rsx! {
        label { class:"btn btn-sm relative overflow-hidden focus-within:outline-2 focus-within:outline-primary",
            class:if disabled {"btn-disabled bg-base-200! text-base-content/60!"}, title:description, "{label}"
            for key in [ticket] {
                input { key:"{key}",id,r#type:"file",accept:".json",aria_label:description,
                    class:"absolute inset-0 h-full w-full cursor-pointer opacity-0",disabled,onchange }
            }
        }
    }
}

fn resolve(models: &[Entry], doc: &mut Value) -> Result<usize, String> {
    if doc.as_object().is_none_or(|o| o.len() != 5)
        || doc["kind"] != KIND
        || doc["version"].as_u64() != Some(VERSION)
        || !doc["definition"].is_string()
    {
        return Err("Choose a version 1 µcad configuration.".into());
    }
    let index = models
        .iter()
        .position(|entry| {
            doc["identity"] == json!(entry.model.descriptor().identity)
                && entry.definition.as_deref() == doc["definition"].as_str()
        })
        .ok_or("This configuration needs a different model or revision of the catalog.")?;
    let model = models[index].model.descriptor();
    let values = &mut doc["values"];
    if values
        .as_object()
        .is_none_or(|fields| fields.len() != model.field_order.len())
    {
        return Err("Expected exactly the published parameters.".into());
    }
    // Check before crossing the worker boundary. Invalid files must not
    // terminate the current worker, especially while disconnected.
    for key in &model.field_order {
        let schema = &model.schema["properties"][key];
        let label = schema["title"].as_str().unwrap_or(key);
        match schema["type"].as_str() {
            Some("string") => {
                if values[key].is_string()
                    && schema["enum"]
                        .as_array()
                        .is_some_and(|options| options.contains(&values[key]))
                {
                    continue;
                }
                return Err(format!("{label} must be one of the listed options."));
            }
            Some("boolean") if values[key].is_boolean() => continue,
            Some("boolean") => return Err(format!("{label} must be true or false.")),
            Some("integer") if !values[key].is_u64() => {
                return Err(format!("{label} must be a whole number."));
            }
            Some("integer" | "number") => (),
            _ => return Err(format!("Unsupported parameter: {label}.")),
        }
        let number = values[key]
            .as_f64()
            .filter(|n| n.is_finite())
            .ok_or_else(|| format!("{label} must be a number."))?;
        if !schema["minimum"].as_f64().is_some_and(|min| number >= min)
            || !schema["maximum"].as_f64().is_some_and(|max| number <= max)
        {
            return Err(format!("{label} is outside the allowed range."));
        }
        // µcad consumes binary64 numbers. Discard arbitrary-precision spellings.
        values[key] = if number.fract() == 0. {
            json!(number as i64)
        } else {
            json!(number)
        };
    }
    Ok(index)
}

pub(super) async fn open(
    file: dioxus::html::FileData,
    models: &[Entry],
    ticket: Signal<u64>,
    request: u64,
    revision: u32,
) -> Result<(usize, Preview), String> {
    let mut doc = files::read_json(file, LIMIT).await?;
    let index = resolve(models, &mut doc)?;
    if *ticket.peek() != request {
        return Err("Opening cancelled.".into());
    }
    let model = models[index].model.descriptor();
    let preview = render(&model.identity.id, doc["values"].take(), revision)
        .await
        .map_err(|d| d.message)?;
    Ok((index, preview))
}

pub(super) fn download(entry: &Entry, values: &Value) -> Result<(), String> {
    let model = entry.model.descriptor();
    let mut doc = json!({"kind":KIND,"version":VERSION,"identity":model.identity,
        "definition":entry.definition,"values":values});
    resolve(std::slice::from_ref(entry), &mut doc)?;
    let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    if text.len() > LIMIT {
        return Err("Configuration exceeds the file size limit.".into());
    }
    files::save_text(&format!("{}.mucad-config.json", model.identity.id), &text)
        .map_err(|_| "Could not download the configuration.".into())
}
