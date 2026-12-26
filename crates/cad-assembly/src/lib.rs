//! Assembly documents bound to a compiled set of single-part recipes.
use parameters::{Design, Diagnostic, Parameters, Rigid, Spec};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, marker::PhantomData};

#[cfg(feature = "kernel")]
mod kernel;
mod snapshot;
pub use snapshot::Snapshots;
pub mod reference;
pub mod v2;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, bound = "")]
#[schemars(rename = "Document", bound = "")]
pub struct Document<R> {
    #[schemars(length(min = 1, max = 16))]
    pub definitions: Vec<Definition>,
    #[schemars(length(min = 1, max = 32))]
    pub instances: Vec<Occurrence>,
    #[serde(skip)]
    resolver: PhantomData<fn() -> R>,
}

impl<R> Document<R> {
    pub fn new(definitions: Vec<Definition>, instances: Vec<Occurrence>) -> Self {
        Self {
            definitions,
            instances,
            resolver: PhantomData,
        }
    }
}

impl<R: Resolver> Default for Document<R> {
    fn default() -> Self {
        R::default_document()
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub id: String,
    pub component: Design,
    /// Preview only. Excludes every occurrence from geometry exports.
    pub reference: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Occurrence {
    pub id: String,
    pub definition: String,
    #[schemars(length(min = 1, max = 64))]
    pub name: String,
    /// XYZ in mm, applied after rotation.
    #[schemars(inner(range(min = -1000, max = 1000)), extend("x-unit"="mm"))]
    pub translation: [f64; 3],
    /// Degrees about local +Z.
    #[schemars(range(min = -360, max = 360), extend("x-unit"="deg"))]
    pub rotation: f64,
}

pub type Anchors = Vec<(String, Rigid)>;

pub trait Anchored: Parameters {
    fn anchors(&self) -> Anchors;
    fn reference_only(&self) -> bool {
        false
    }
}

/// Look up by ID; the recipe validates the version against the original input.
/// A resolver must return the same compiled descriptor throughout a job.
pub trait Resolver: Clone + 'static {
    fn lookup(model: &str) -> Option<&'static Component>;
    fn default_document() -> Document<Self>;
}

/// Opt in at the resolver's owner. Another Cargo root may enable builders
/// for shared components without enabling this resolver's complete kernel.
pub trait BuildResolver: Resolver {
    #[cfg(feature = "kernel")]
    const MANUFACTURING: Option<cad_kit::ManufacturingPolicy> = None;
}

fn lookup<R: Resolver>(design: &Design) -> Option<&'static Component> {
    if design.model == Document::<R>::ID {
        return None;
    }
    R::lookup(&design.model).filter(|c| c.spec.id == design.model)
}

pub fn reference_only<R: Resolver>(design: &Design) -> bool {
    design.model == reference::Reference::ID
        || lookup::<R>(design).is_some_and(|c| (c.reference_only)(design))
}

pub struct Component {
    spec: Spec,
    snapshot: bool,
    #[cfg(feature = "kernel")]
    signature: Option<fn(&Design) -> anyhow::Result<String>>,
    anchors: fn(&Design) -> Anchors,
    reference_only: fn(&Design) -> bool,
    #[cfg(feature = "kernel")]
    build: Option<fn(&Design) -> anyhow::Result<cad_kit::Part>>,
}

impl Component {
    pub fn spec(&self) -> &Spec {
        &self.spec
    }

    /// Validation and placement only, even when another crate enables `kernel`.
    pub fn of<T: Anchored>() -> Self {
        Self::recipe::<T>(
            |design| {
                parameters::decode::<T>(&design.parameters)
                    .expect("validated component")
                    .anchors()
            },
            |d| parameters::decode::<T>(&d.parameters).is_ok_and(|v| v.reference_only()),
        )
    }

    /// Register a v2 value snapshot for validation and placement only.
    pub fn snapshot<T: Parameters>(anchors: fn(&Design) -> Anchors) -> Self {
        Self {
            snapshot: true,
            ..Self::recipe::<T>(anchors, |_| false)
        }
    }

    fn recipe<T: Parameters>(
        anchors: fn(&Design) -> Anchors,
        reference_only: fn(&Design) -> bool,
    ) -> Self {
        Component {
            spec: Spec::of::<T>(),
            snapshot: false,
            #[cfg(feature = "kernel")]
            signature: None,
            reference_only,
            anchors,
            #[cfg(feature = "kernel")]
            build: None,
        }
    }
}

fn check_id<'a>(
    id: &'a str,
    path: &str,
    seen: &mut HashSet<&'a str>,
    issues: &mut Vec<Diagnostic>,
) {
    if id.len() > 64
        || !id.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
    {
        issues.push(Diagnostic::error(
            path,
            "assembly.id",
            "Use 1–64 lowercase ASCII letters or digits, with single hyphens between groups.",
        ));
    } else if !seen.insert(id) {
        issues.push(Diagnostic::error(
            path,
            "assembly.duplicate",
            "ID already in use.",
        ));
    }
}

impl<R: Resolver> Parameters for Document<R> {
    const ID: &str = "assembly";
    const NAME: &str = "Assembly (experimental)";
    const DESCRIPTION: &str = "Place and reuse components in a small assembly.";

    fn validate(&self) -> Vec<Diagnostic> {
        let mut issues = v2::Document::from(self.clone()).validate_fields();
        if self.definitions.iter().any(|d| {
            d.component.model == reference::Reference::ID
                || lookup::<R>(&d.component).is_some_and(|c| c.snapshot)
        }) {
            issues.push(Diagnostic::error(
                "/definitions",
                "assembly.component",
                "STEP references and part snapshots require assembly version 2.",
            ));
        }
        for issue in &mut issues {
            if issue.path.starts_with("/instances/") && issue.path.ends_with("/rotation/2") {
                issue.path.truncate(issue.path.len() - 2);
            }
        }
        issues
    }
}

impl<R: Resolver> v2::Document<R> {
    fn validate_fields(&self) -> Vec<Diagnostic> {
        let mut issues = Vec::new();
        let mut definitions = HashSet::new();
        let mut instances = HashSet::new();
        if !(1..=16).contains(&self.definitions.len()) {
            issues.push(Diagnostic::error(
                "/definitions",
                "value.range",
                "Use 1–16 definitions.",
            ));
        }
        if !(1..=32).contains(&self.instances.len()) {
            issues.push(Diagnostic::error(
                "/instances",
                "value.range",
                "Use 1–32 instances.",
            ));
        }
        if !issues.is_empty() {
            return issues;
        }
        let mut asset_bytes = 0;
        for (i, def) in self.definitions.iter().enumerate() {
            let path = format!("/definitions/{i}");
            if !def.reference && reference_only::<R>(&def.component) {
                issues.push(Diagnostic::error(
                    &format!("{path}/reference"),
                    "assembly.reference",
                    if def.component.model == reference::Reference::ID {
                        "An imported STEP component must be reference only."
                    } else {
                        "Study envelopes must remain reference only."
                    },
                ));
            }
            if def.component.model == reference::Reference::ID {
                asset_bytes += def.component.parameters["step"]
                    .as_str()
                    .map_or(0, str::len);
                if asset_bytes > 384 * 1024 {
                    issues.push(Diagnostic::error(
                        &path,
                        "assembly.assets",
                        "Limit embedded STEP sources to 384 KiB per design.",
                    ));
                }
            }
            check_id(
                &def.id,
                &format!("{path}/id"),
                &mut definitions,
                &mut issues,
            );
            if !self.instances.iter().any(|o| o.definition == def.id) {
                issues.push(Diagnostic::error(
                    &format!("{path}/id"),
                    "assembly.unplaced",
                    "Place this definition or remove it.",
                ));
            }
            let Some(recipe) = lookup::<R>(&def.component) else {
                issues.push(Diagnostic::error(
                    &format!("{path}/component/model"),
                    "assembly.component",
                    "Unsupported component type.",
                ));
                continue;
            };
            for mut issue in recipe.spec.validate(&def.component) {
                // Spec paths for envelope errors start at Design; other paths
                // start at the component's parameters.
                let base = match issue.code.as_str() {
                    "format.version" | "model.version" | "model.unknown" => "",
                    _ => "/parameters",
                };
                issue.path = format!("{path}/component{base}{}", issue.path);
                issues.push(issue);
            }
        }
        if self.definitions.iter().all(|d| d.reference) {
            issues.push(Diagnostic::error(
                "/definitions",
                "assembly.printable",
                "Include at least one printable definition.",
            ));
        }
        for (i, o) in self.instances.iter().enumerate() {
            let path = format!("/instances/{i}");
            check_id(&o.id, &format!("{path}/id"), &mut instances, &mut issues);
            if !definitions.contains(o.definition.as_str()) {
                issues.push(Diagnostic::error(
                    &format!("{path}/definition"),
                    "assembly.definition",
                    "Choose an existing definition.",
                ));
            }
            if o.name.is_empty()
                || o.name.trim() != o.name
                || o.name.chars().count() > 64
                || o.name.chars().any(char::is_control)
            {
                issues.push(Diagnostic::error(
                    &format!("{path}/name"),
                    "placement.name",
                    "Use a trimmed name of 1–64 characters without control characters.",
                ));
            }
            for (axis, coordinate) in o.translation.iter().enumerate() {
                if !(-1000.0..=1000.0).contains(coordinate) {
                    issues.push(Diagnostic::error(
                        &format!("{path}/translation/{axis}"),
                        "value.range",
                        "Enter a position from −1000 to 1000 mm.",
                    ));
                }
            }
            for (axis, angle) in o.rotation.iter().enumerate() {
                if !(-360.0..=360.0).contains(angle) {
                    issues.push(Diagnostic::error(
                        &format!("{path}/rotation/{axis}"),
                        "value.range",
                        "Enter a rotation from −360 to 360 degrees.",
                    ));
                }
            }
        }
        issues
    }
}
