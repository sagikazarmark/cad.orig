//! Internal Studio and cad exchange. No kernel, clocks or storage handles.
use parameters::Design;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

pub const DESIGN_BYTES: usize = 1 << 20;
pub const MAX_DOCUMENTS: usize = 8;
pub const PROJECT_BYTES: usize = (MAX_DOCUMENTS + 1) * DESIGN_BYTES;
type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub project_version: u32,
    pub id: String,
    pub name: String,
    pub active: String,
    pub documents: Vec<Document>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub id: String,
    pub name: String,
    pub revision: u32,
    pub design: Design,
    pub trashed: bool,
    pub origin: Option<Origin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<crate::prepare::Plan>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub kind: Kind,
    pub source: String,
    pub revision: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Variant,
    Fork,
}

fn id_ok(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub fn label(name: &str) -> Result<String> {
    if name.trim().is_empty() || name.len() > 128 || name.contains(char::is_control) {
        return Err("name: use 1–128 UTF-8 bytes without control characters".into());
    }
    Ok(name.into())
}

fn diagnostic(issues: Vec<parameters::Diagnostic>) -> String {
    let d = issues.iter().find(|d| !d.warning).unwrap();
    format!("{}: {}", d.path, d.code)
}

pub fn checked(mut d: Design) -> Result<Design> {
    parameters::normalize_numbers(&mut d.parameters);
    if d.model == "assembly" && d.model_version == 1 {
        d = crate::assembly::v2::migrate(&d).map_err(diagnostic)?;
    }
    let issues = crate::validate(&d);
    if issues.iter().any(|d| !d.warning) {
        return Err(diagnostic(issues));
    }
    // Include escaping and indentation in the standalone import budget.
    if serde_json::to_vec_pretty(&d).unwrap().len() > DESIGN_BYTES {
        return Err(": exceeds 1 MiB standalone budget".into());
    }
    Ok(d)
}

impl Project {
    pub fn new(id: String, name: &str, doc: String, title: &str, design: Design) -> Result<Self> {
        if !id_ok(&id) {
            return Err("/id: expected 32 lowercase hex digits".into());
        }
        let mut p = Self {
            project_version: 1,
            id,
            name: label(name)?,
            active: String::new(),
            documents: vec![],
        };
        p.add(doc, title, design)?;
        Ok(p)
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > PROJECT_BYTES {
            return Err("Project exceeds 9 MiB".into());
        }
        crate::preflight(bytes, PROJECT_BYTES).map_err(|d| format!("{}: {}", d.path, d.code))?;
        let mut p: Self = serde_json::from_slice(bytes).map_err(|e| {
            let path = serde_json::from_slice::<Value>(bytes)
                .ok()
                .and_then(|v| parameters::decode::<Self>(&v).err())
                .map(|d| d.path)
                .unwrap_or_default();
            format!(
                "Invalid project JSON {path} at line {}, column {}",
                e.line(),
                e.column()
            )
        })?;
        let version = if p.documents.iter().any(|d| d.plan.is_some()) {
            2
        } else {
            1
        };
        if p.project_version != version {
            return Err("/project_version: expected 1 without plans or 2 with plans".into());
        }
        if !id_ok(&p.id) {
            return Err("/id: expected 32 lowercase hex digits".into());
        }
        label(&p.name)?;
        if !(1..=MAX_DOCUMENTS).contains(&p.documents.len()) {
            return Err("/documents: expected 1–8 entries".into());
        }
        let mut seen = BTreeSet::new();
        for (i, d) in p.documents.iter_mut().enumerate() {
            let path = format!("/documents/{i}");
            if !id_ok(&d.id) || !seen.insert(d.id.clone()) {
                return Err(format!("{path}/id: invalid or duplicate"));
            }
            label(&d.name).map_err(|e| format!("{path}/{e}"))?;
            if d.revision == 0 {
                return Err(format!("{path}/revision: expected positive integer"));
            }
            d.design = checked(d.design.clone()).map_err(|e| format!("{path}/design{e}"))?;
            if let Some(plan) = &d.plan {
                plan.check().map_err(|e| format!("{path}/plan: {e}"))?;
                if plan.document != d.id || plan.revision > d.revision {
                    return Err(format!("{path}/plan: invalid source"));
                }
            }
        }
        for (i, d) in p.documents.iter().enumerate() {
            if let Some(o) = &d.origin {
                let src = p.documents.iter().find(|s| s.id == o.source);
                if d.id == o.source
                    || o.revision == 0
                    || src.is_none_or(|s| {
                        s.revision < o.revision
                            || match o.kind {
                                Kind::Variant => d.design.model != s.design.model,
                                Kind::Fork => {
                                    !crate::supports_materialize(&s.design.model)
                                        || d.design.model != "assembly"
                                }
                            }
                    })
                {
                    return Err(format!(
                        "/documents/{i}/origin: invalid source, kind or revision"
                    ));
                }
                let mut parent = Some(o);
                for _ in 0..p.documents.len() {
                    parent = parent.and_then(|a| {
                        p.documents
                            .iter()
                            .find(|s| s.id == a.source)?
                            .origin
                            .as_ref()
                    });
                }
                if parent.is_some() {
                    return Err(format!("/documents/{i}/origin: cycle"));
                }
            }
        }
        if p.live(&p.active).is_none() {
            return Err("/active: missing or trashed document".into());
        }
        Ok(p)
    }
    pub fn live(&self, id: &str) -> Option<&Document> {
        self.documents.iter().find(|d| d.id == id && !d.trashed)
    }
    pub fn current(&self) -> &Document {
        self.live(&self.active).expect("validated active ID")
    }
    pub fn save_plan(&mut self, plan: crate::prepare::Plan) -> Result<()> {
        plan.check()?;
        if plan.document != self.active || plan.revision != self.current().revision {
            return Err("Review the current source first".into());
        }
        let mut next = self.clone();
        next.project_version = 2;
        next.documents
            .iter_mut()
            .find(|d| d.id == next.active)
            .unwrap()
            .plan = Some(plan);
        if serde_json::to_vec(&next).unwrap().len() > PROJECT_BYTES {
            return Err("Project exceeds 9 MiB".into());
        }
        *self = next;
        Ok(())
    }
    /// Explicit deletion only. Inactive and trashed plans still require v2.
    pub fn delete_plan(&mut self) {
        self.documents
            .iter_mut()
            .find(|d| d.id == self.active)
            .unwrap()
            .plan = None;
        if self.documents.iter().all(|d| d.plan.is_none()) {
            self.project_version = 1;
        }
    }
    pub fn activate(&mut self, id: &str) -> Result<()> {
        self.live(id).ok_or("Unknown or trashed document")?;
        self.active = id.into();
        Ok(())
    }
    pub fn add(&mut self, id: String, name: &str, design: Design) -> Result<()> {
        if self.documents.len() >= MAX_DOCUMENTS {
            return Err("Eight documents including trash. Start another project.".into());
        }
        if !id_ok(&id) || self.documents.iter().any(|d| d.id == id) {
            return Err("Invalid or duplicate document ID".into());
        }
        self.documents.push(Document {
            id: id.clone(),
            name: label(name)?,
            revision: 1,
            design: checked(design)?,
            trashed: false,
            origin: None,
            plan: None,
        });
        self.active = id;
        Ok(())
    }
    pub fn derive(&mut self, id: String, name: &str, kind: Kind) -> Result<()> {
        let src = self.current();
        let origin = Origin {
            kind,
            source: src.id.clone(),
            revision: src.revision,
        };
        let design = match kind {
            Kind::Variant => src.design.clone(),
            Kind::Fork => Design::new(
                &crate::materialize(&src.design)
                    .map_err(diagnostic)?
                    .document,
            ),
        };
        self.add(id, name, design)?;
        self.documents.last_mut().unwrap().origin = Some(origin);
        Ok(())
    }
    pub fn commit(&mut self, design: Design) -> Result<()> {
        let d = self
            .documents
            .iter_mut()
            .find(|d| d.id == self.active)
            .unwrap();
        if d.design == design {
            return Ok(());
        }
        if d.design.model != design.model {
            return Err("Use a new document for another model".into());
        }
        let next = checked(design)?;
        d.revision = d
            .revision
            .checked_add(1)
            .ok_or("Document revision exhausted")?;
        d.design = next;
        Ok(())
    }
    pub fn rename(&mut self, name: &str) -> Result<()> {
        self.documents
            .iter_mut()
            .find(|d| d.id == self.active)
            .unwrap()
            .name = label(name)?;
        Ok(())
    }
    pub fn first(&mut self) {
        let i = self
            .documents
            .iter()
            .position(|d| d.id == self.active)
            .unwrap();
        self.documents[..=i].rotate_right(1);
    }
    pub fn trash(&mut self, id: &str, removed: bool) -> Result<()> {
        if removed && id == self.active {
            self.active = self
                .documents
                .iter()
                .find(|d| d.id != id && !d.trashed)
                .ok_or("Keep one active document")?
                .id
                .clone();
        }
        self.documents
            .iter_mut()
            .find(|d| d.id == id)
            .ok_or("Unknown document")?
            .trashed = removed;
        Ok(())
    }
}

fn normalized(mut v: Value, ordered: Option<(&str, &str)>) -> Value {
    if let Some((field, key)) = ordered
        && let Some(items) = v[field].as_array()
    {
        let order: Vec<_> = items.iter().map(|b| b["id"].clone()).collect();
        let by_id: serde_json::Map<_, _> = items
            .iter()
            .filter_map(|b| Some((b["id"].as_str()?.into(), b.clone())))
            .collect();
        if by_id.len() == items.len() {
            v[key] = order.into();
            v[field] = by_id.into();
        }
    }
    if let Some(defs) = v.get_mut("definitions").and_then(Value::as_array_mut) {
        for d in defs {
            let p = &mut d["component"]["parameters"];
            if let Some(text) = p["step"].as_str() {
                *p = {
                    let summary = format!(
                        "STEP {} · {} bytes",
                        p["sha256"].as_str().unwrap_or("?"),
                        text.len()
                    );
                    let mut copy = p.take();
                    copy["step"] = summary.into();
                    copy
                };
            }
        }
    }
    v
}

/// Render leaf differences only after replacing embedded sources.
pub fn compare(old: &Design, new: &Design) -> Result<Vec<String>> {
    if old.model != new.model || old.model_version != new.model_version {
        return Err("Choose the same model and version".into());
    }
    let entry = crate::registered(&old.model).ok_or("Unknown model")?;
    let mut lines = vec![];
    diff(
        "",
        Some(&normalized(old.parameters.clone(), entry.ordered)),
        Some(&normalized(new.parameters.clone(), entry.ordered)),
        &entry.spec.schema,
        &mut lines,
    );
    Ok(lines)
}
fn diff(path: &str, a: Option<&Value>, b: Option<&Value>, schema: &Value, out: &mut Vec<String>) {
    if a == b {
        return;
    }
    match (a, b) {
        (Some(Value::Object(x)), Some(Value::Object(y))) => {
            for k in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
                let sub = if schema["type"] == "array" {
                    &schema["items"]
                } else {
                    &schema["properties"][k]
                };
                diff(&format!("{path}/{k}"), x.get(k), y.get(k), sub, out);
            }
        }
        (Some(Value::Array(x)), Some(Value::Array(y))) => {
            for i in 0..x.len().max(y.len()) {
                diff(
                    &format!("{path}/{i}"),
                    x.get(i),
                    y.get(i),
                    &schema["items"],
                    out,
                );
            }
        }
        (Some(Value::Number(x)), Some(Value::Number(y))) if x.as_f64() == y.as_f64() => {}
        _ => {
            let fit = path.ends_with("_dmm");
            let unit = if fit || path.contains("/translation/") {
                "mm"
            } else if path.contains("/rotation/") {
                "°"
            } else {
                schema["x-unit"].as_str().unwrap_or("")
            };
            let show = |v: Option<&Value>| match v {
                None => "absent".into(),
                Some(n) if fit && n.is_number() => format!("{:.1}", n.as_f64().unwrap() / 10.),
                Some(v) => v.to_string(),
            };
            out.push(format!("{path}: {} → {} {unit}", show(a), show(b)));
        }
    }
}

#[cfg(test)]
mod tests;
