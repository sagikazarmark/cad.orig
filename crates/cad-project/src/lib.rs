//! Project persistence and document operations. The application supplies
//! model-specific operations at compile time. No kernel or storage handles.
use cad_input::DESIGN_BYTES;
use cad_prepare::Plan;
use parameters::{Design, Diagnostic};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, marker::PhantomData};

pub const MAX_DOCUMENTS: usize = 8;
pub const PROJECT_BYTES: usize = (MAX_DOCUMENTS + 1) * DESIGN_BYTES;
type Result<T> = std::result::Result<T, String>;

/// Deterministic model-specific operations needed to read, edit and compare documents.
/// A historic fork can remain valid when its source can no longer expand.
pub trait Resolver: Clone {
    fn migrate(design: Design) -> std::result::Result<Design, Vec<Diagnostic>>;
    fn validate(design: &Design) -> Vec<Diagnostic>;
    fn fork_origin(source_model: &str, derived_model: &str) -> bool;
    fn materialize(source: &Design) -> std::result::Result<Design, Vec<Diagnostic>>;
    fn comparison(model: &str) -> Option<Comparison>;
}

pub struct Comparison {
    pub schema: &'static Value,
    pub ordered: Option<(&'static str, &'static str)>,
}

/// Use [`Project::parse`] to read and [`Project::encode`] or [`Writer::encode`] to write.
/// Serde alone checks only field types and names. Direct changes to public
/// fields must maintain the invariants established by `parse` and `new`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound = "")]
pub struct Project<R> {
    pub project_version: u32,
    pub id: String,
    pub name: String,
    pub active: String,
    pub documents: Vec<Document>,
    #[serde(skip)]
    resolver: PhantomData<fn() -> R>,
}

/// One private, in-memory set of checked designs for the mounted project.
/// Drop on replacement. Never use as a storage revision.
pub struct Writer<R> {
    checked: Vec<Box<[u8]>>,
    resolver: PhantomData<fn() -> R>,
}

impl<R> Default for Writer<R> {
    fn default() -> Self {
        Self {
            checked: Vec::new(),
            resolver: PhantomData,
        }
    }
}

impl<R: Resolver> Writer<R> {
    pub fn encode(&mut self, project: &Project<R>) -> Result<String> {
        let body = serde_json::to_string(project).map_err(|e| e.to_string())?;
        let mut next = Vec::new();
        // Always scan and parse the full wire value, including plans, sources,
        // revisions and trash. Only model checks depend solely on design bytes.
        Project::<R>::parse_with(body.as_bytes(), &mut |i, design| {
            let key = serde_json::to_vec(design).map_err(|e| e.to_string())?;
            if self.checked.get(i).map(AsRef::as_ref) != Some(key.as_slice()) {
                *design = checked::<R>(design.clone())?;
                // Migration or normalization must run on every noncanonical
                // input. Record only bytes validated without any rewrite.
                if serde_json::to_vec(design).map_err(|e| e.to_string())? != key {
                    next.push(Box::default());
                    return Ok(());
                }
            }
            next.push(key.into_boxed_slice());
            Ok(())
        })?;
        self.checked = next;
        Ok(body)
    }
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
    pub plan: Option<Plan>,
    /// Optional project-only envelope in mm. Never a geometry parameter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware_mm: Option<[f64; 3]>,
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

fn diagnostic(issues: Vec<Diagnostic>) -> String {
    issues.iter().find(|d| !d.warning).map_or_else(
        || "Document operation failed".into(),
        |d| format!("{}: {}", d.path, d.code),
    )
}

fn check_parameters(d: &Design) -> Result<()> {
    // Project, documents array, document, design enclose the parameters.
    cad_input::check_value(&d.parameters, 4)
        .map_err(|d| format!("/parameters{}: {}", d.path, d.code))
}

pub fn checked<R: Resolver>(mut d: Design) -> Result<Design> {
    // An in-memory edit may bypass raw preflight. A migration can decode
    // nested values and erase the evidence of a reserved number object.
    check_parameters(&d)?;
    parameters::normalize_numbers(&mut d.parameters);
    let d = R::migrate(d).map_err(diagnostic)?;
    check_parameters(&d)?;
    let issues = R::validate(&d);
    if issues.iter().any(|d| !d.warning) {
        return Err(diagnostic(issues));
    }
    // Include escaping and indentation in the standalone import budget.
    if serde_json::to_vec_pretty(&d).unwrap().len() > DESIGN_BYTES {
        return Err(": exceeds 1 MiB standalone budget".into());
    }
    Ok(d)
}

fn check_hardware(design: &Design, dims: [f64; 3]) -> Result<()> {
    if design.model != "enclosure" || !dims.iter().all(|n| *n > 0. && *n <= 2000.) {
        return Err("Use three positive enclosure measurements up to 2000 mm.".into());
    }
    Ok(())
}

impl<R: Resolver> Project<R> {
    fn version(&self) -> u32 {
        if self.documents.iter().any(|d| d.hardware_mm.is_some()) {
            3
        } else if self.documents.iter().any(|d| d.plan.is_some()) {
            2
        } else {
            1
        }
    }

    pub fn set_hardware(&mut self, size: Option<[f64; 3]>) -> Result<()> {
        if let Some(dims) = size {
            check_hardware(&self.current().design, dims)?;
        }
        let mut next = self.clone();
        next.documents
            .iter_mut()
            .find(|d| d.id == next.active)
            .unwrap()
            .hardware_mm = size;
        next.project_version = next.version();
        next.check_budget()?;
        *self = next;
        Ok(())
    }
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
            resolver: PhantomData,
        };
        p.add(doc, title, design)?;
        Ok(p)
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::parse_with(bytes, &mut |_, design| {
            *design = checked::<R>(design.clone())?;
            Ok(())
        })
    }

    fn parse_with(
        bytes: &[u8],
        check: &mut dyn FnMut(usize, &mut Design) -> Result<()>,
    ) -> Result<Self> {
        if bytes.len() > PROJECT_BYTES {
            return Err("Project exceeds 9 MiB".into());
        }
        cad_input::preflight(bytes, PROJECT_BYTES)
            .map_err(|d| format!("{}: {}", d.path, d.code))?;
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
        let version = p.version();
        if p.project_version != version {
            if version == 3 || p.project_version == 3 {
                return Err("/project_version: version 3 requires hardware measurements".into());
            }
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
            check(i, &mut d.design).map_err(|e| format!("{path}/design{e}"))?;
            if let Some(dims) = d.hardware_mm {
                check_hardware(&d.design, dims).map_err(|e| format!("{path}/hardware_mm: {e}"))?;
            }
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
                                Kind::Fork => !R::fork_origin(&s.design.model, &d.design.model),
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
    /// Validate the complete compact backup before publishing it. Reuse the
    /// import path so hidden documents have the same limits as active ones.
    pub fn encode(&self) -> Result<String> {
        let body = serde_json::to_string(self).map_err(|e| e.to_string())?;
        Self::parse(body.as_bytes())?;
        Ok(body)
    }

    fn check_budget(&self) -> Result<()> {
        if serde_json::to_vec(self).map_err(|e| e.to_string())?.len() > PROJECT_BYTES {
            return Err("Project exceeds 9 MiB".into());
        }
        Ok(())
    }

    pub fn live(&self, id: &str) -> Option<&Document> {
        self.documents.iter().find(|d| d.id == id && !d.trashed)
    }
    pub fn current(&self) -> &Document {
        self.live(&self.active).expect("validated active ID")
    }
    pub fn save_plan(&mut self, plan: Plan) -> Result<()> {
        plan.check()?;
        if plan.document != self.active || plan.revision != self.current().revision {
            return Err("Review the current source first".into());
        }
        let mut next = self.clone();
        next.project_version = next.project_version.max(2);
        next.documents
            .iter_mut()
            .find(|d| d.id == next.active)
            .unwrap()
            .plan = Some(plan);
        next.check_budget()?;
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
        self.project_version = self.version();
    }
    pub fn activate(&mut self, id: &str) -> Result<()> {
        self.live(id).ok_or("Unknown or trashed document")?;
        self.active = id.into();
        Ok(())
    }
    pub fn add(&mut self, id: String, name: &str, design: Design) -> Result<()> {
        self.append(id, name, design, None)
    }
    fn append(
        &mut self,
        id: String,
        name: &str,
        design: Design,
        origin: Option<Origin>,
    ) -> Result<()> {
        if self.documents.len() >= MAX_DOCUMENTS {
            return Err("Eight documents including trash. Start another project.".into());
        }
        if !id_ok(&id) || self.documents.iter().any(|d| d.id == id) {
            return Err("Invalid or duplicate document ID".into());
        }
        let name = label(name)?;
        let design = checked::<R>(design)?;
        if let Some(link) = &origin
            && link.kind == Kind::Fork
            && !R::fork_origin(&self.current().design.model, &design.model)
        {
            return Err("Invalid fork source or destination".into());
        }
        let hardware_mm = origin
            .as_ref()
            .filter(|o| o.kind == Kind::Variant)
            .and_then(|_| self.current().hardware_mm);
        self.documents.push(Document {
            id: id.clone(),
            name,
            revision: 1,
            design,
            trashed: false,
            origin,
            plan: None,
            hardware_mm,
        });
        let previous = std::mem::replace(&mut self.active, id);
        if let Err(e) = self.check_budget() {
            self.active = previous;
            self.documents.pop();
            return Err(e);
        }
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
            Kind::Fork => R::materialize(&src.design).map_err(diagnostic)?,
        };
        self.append(id, name, design, Some(origin))
    }

    /// Carry demand across an independent copy. The new document must be
    /// measured and arranged again, even if the old plan was current.
    fn copy_demand(&mut self, mut plan: Plan) -> Result<()> {
        plan.document = self.active.clone();
        plan.revision = self.current().revision;
        plan.plates.truncate(1);
        for copy in &mut plan.copies {
            copy.plate = None;
            copy.locked = false;
            copy.turn = 0;
            copy.allowed = 15;
            copy.xy = [0, 0];
        }
        self.save_plan(plan)
    }

    pub fn duplicate(&mut self, id: String, name: &str, quantities: bool) -> Result<()> {
        let mut next = self.clone();
        next.derive(id, name, Kind::Variant)?;
        if quantities && let Some(plan) = &self.current().plan {
            next.copy_demand(plan.clone())?;
        }
        *self = next;
        Ok(())
    }

    pub fn independent(&self, project: String, document: String) -> Result<Self> {
        let d = self.current();
        let mut copy = Self::new(
            project,
            "Document copy",
            document,
            &d.name,
            d.design.clone(),
        )?;
        copy.set_hardware(d.hardware_mm)?;
        if let Some(plan) = &d.plan {
            copy.copy_demand(plan.clone())?;
        }
        Ok(copy)
    }
    pub fn commit(&mut self, design: Design) -> Result<()> {
        let index = self
            .documents
            .iter()
            .position(|d| d.id == self.active)
            .unwrap();
        let d = &mut self.documents[index];
        if d.design == design {
            return Ok(());
        }
        if d.design.model != design.model {
            return Err("Use a new document for another model".into());
        }
        let next = checked::<R>(design)?;
        d.revision = d
            .revision
            .checked_add(1)
            .ok_or("Document revision exhausted")?;
        // Keep only the replaced design until the complete project fits.
        let previous = std::mem::replace(&mut d.design, next);
        if let Err(e) = self.check_budget() {
            let d = &mut self.documents[index];
            d.design = previous;
            d.revision -= 1;
            return Err(e);
        }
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
            if let Some(p) = d.pointer_mut("/component/parameters")
                && let Some(text) = p["step"].as_str()
            {
                let summary = format!(
                    "STEP {} · {} bytes",
                    p["sha256"].as_str().unwrap_or("?"),
                    text.len()
                );
                p["step"] = summary.into();
            }
        }
    }
    v
}

/// Render leaf differences only after replacing embedded sources.
pub fn compare<R: Resolver>(old: &Design, new: &Design) -> Result<Vec<String>> {
    if old.model != new.model || old.model_version != new.model_version {
        return Err("Choose the same model and version".into());
    }
    let entry = R::comparison(&old.model).ok_or("Unknown model")?;
    let mut lines = vec![];
    diff(
        "",
        Some(&normalized(old.parameters.clone(), entry.ordered)),
        Some(&normalized(new.parameters.clone(), entry.ordered)),
        entry.schema,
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
