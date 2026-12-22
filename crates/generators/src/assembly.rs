//! Assembly v1 compatibility and shared single-part recipes. See [`v2`] for attachments.
use super::{Registered, washer::Washer};
use parameters::{Design, Diagnostic, Parameters, Rigid, Spec};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::LazyLock};

pub mod reference;
#[cfg(test)]
mod tests;
pub mod v2;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Document {
    #[schemars(length(min = 1, max = 16))]
    pub definitions: Vec<Definition>,
    #[schemars(length(min = 1, max = 32))]
    pub instances: Vec<Occurrence>,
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

impl Default for Document {
    fn default() -> Self {
        let mount: Design = serde_json::from_str(include_str!("../../../examples/mount.json"))
            .expect("bundled mounting example");
        parameters::decode(&mount.parameters).expect("mounting example parameters")
    }
}

pub(crate) type Anchors = Vec<(String, Rigid)>;

pub(crate) trait Anchored: Registered {
    fn anchors(&self) -> Anchors;
    fn reference_only(&self) -> bool {
        false
    }
}

struct Component {
    spec: Spec,
    anchors: fn(&Design) -> Anchors,
    reference_only: fn(&Design) -> bool,
    #[cfg(feature = "kernel")]
    build: fn(&Design) -> anyhow::Result<cad_kit::Part>,
}

fn component<T: Anchored>() -> Component {
    Component {
        spec: Spec::of::<T>(),
        reference_only: |d| {
            parameters::decode::<T>(&d.parameters).is_ok_and(|v| v.reference_only())
        },
        anchors: |design| {
            parameters::decode::<T>(&design.parameters)
                .expect("validated component")
                .anchors()
        },
        #[cfg(feature = "kernel")]
        build: |design| {
            let inputs = parameters::decode::<T>(&design.parameters)
                .map_err(|d| anyhow::anyhow!("{}: {}", d.path, d.message))?;
            let mut assembly = inputs.build()?;
            anyhow::ensure!(
                assembly.parts.len() == 1
                    && assembly.instances.len() == 1
                    && assembly.instances[0].part == 0
                    && assembly.instances[0].pose == cad_kit::Pose::default(),
                "{} must supply one part at the origin",
                T::ID
            );
            Ok(assembly.parts.remove(0))
        },
    }
}

// Keep form discovery, validation and construction on one allowlist. Looking
// in the top-level catalog here would admit recursive assembly documents.
static COMPONENTS: LazyLock<Vec<Component>> =
    LazyLock::new(|| vec![component::<Plate>(), component::<Washer>()]);

pub fn components() -> Vec<Spec> {
    COMPONENTS.iter().map(|c| c.spec.clone()).collect()
}

/// Whether a validated component may never be included in manufacture.
pub fn reference_only(design: &Design) -> bool {
    design.model == reference::Reference::ID
        || lookup(design).is_some_and(|c| (c.reference_only)(design))
}

fn lookup(design: &Design) -> Option<&'static Component> {
    // Product-specific shapes can be placed and attached in a fork, but
    // aren't standalone primitives in the generic Add menu.
    static INTERNAL: LazyLock<Vec<Component>> = LazyLock::new(|| {
        vec![
            component::<crate::subrack::Shape>(),
            component::<reference::Reference>(),
            component::<crate::gridfinity::Bin>(),
            component::<crate::gridfinity::Baseplate>(),
            component::<crate::solid_part::Document>(),
        ]
    });
    COMPONENTS
        .iter()
        .chain(INTERNAL.iter())
        .find(|c| c.spec.id == design.model)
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

impl Parameters for Document {
    const ID: &str = "assembly";
    const NAME: &str = "Assembly (experimental)";
    const DESCRIPTION: &str = "Place and reuse components in a small assembly.";

    fn validate(&self) -> Vec<Diagnostic> {
        let mut issues = v2::Document::from(self.clone()).validate_fields();
        if self.definitions.iter().any(|d| {
            matches!(
                d.component.model.as_str(),
                reference::Reference::ID | crate::solid_part::Document::ID
            )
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

impl v2::Document {
    /// Stage a snapshot edit without allocating anything in the owner's session.
    /// The caller publishes this whole candidate or discards it.
    pub fn edit_snapshot(
        &self,
        occurrence: &str,
        fork: bool,
        part: Design,
    ) -> Result<Self, Vec<Diagnostic>> {
        let invalid = || {
            vec![Diagnostic::error(
                "/instances",
                "assembly.snapshot",
                "Select a current shared part occurrence to fork.",
            )]
        };
        let mut next = self.clone();
        let index = self
            .instances
            .iter()
            .position(|o| o.id == occurrence)
            .ok_or_else(invalid)?;
        let mut id = self.instances[index].definition.clone();
        if fork {
            if self.instances.iter().filter(|o| o.definition == id).count() < 2 {
                return Err(invalid());
            }
            let mut def = self
                .definitions
                .iter()
                .find(|d| d.id == id)
                .ok_or_else(invalid)?
                .clone();
            id = (1..)
                .map(|i| format!("fork-{i}"))
                .find(|k| {
                    !self.definitions.iter().any(|d| d.id == *k)
                        && !self.instances.iter().any(|o| o.id == *k)
                })
                .unwrap();
            def.id = id.clone();
            next.instances[index].definition.clone_from(&id);
            next.definitions.push(def);
        }
        next.replaced(&id, part)
    }

    /// Strict value snapshot. No project identity, plan, or source file is retained.
    pub fn snapshot(part: Design) -> Result<Self, Vec<Diagnostic>> {
        crate::solid_part::Document::open(&part).map_err(|e| vec![e])?;
        let result = Self {
            definitions: vec![Definition {
                id: "body".into(),
                component: part,
                reference: false,
            }],
            instances: vec![v2::Occurrence {
                id: "first".into(),
                name: "Part".into(),
                definition: "body".into(),
                translation: [0.; 3],
                rotation: [0.; 3],
                attachment: None,
            }],
        };
        result.resolve()?;
        Ok(result)
    }

    /// Check every consuming relationship before publication.
    pub fn replaced(&self, id: &str, part: Design) -> Result<Self, Vec<Diagnostic>> {
        crate::solid_part::Document::open(&part).map_err(|e| vec![e])?;
        let mut next = self.clone();
        let def = next
            .definitions
            .iter_mut()
            .find(|d| d.id == id && d.component.model == crate::solid_part::Document::ID)
            .ok_or_else(|| {
                vec![Diagnostic::error(
                    "/definitions",
                    "assembly.snapshot",
                    "Select a solid-part definition.",
                )]
            })?;
        def.component = part;
        next.resolve()?;
        Ok(next)
    }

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
            if !def.reference && reference_only(&def.component) {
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
            let Some(recipe) = lookup(&def.component) else {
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

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Plate {
    /// Overall length along X.
    #[schemars(range(min = 36, max = 200), extend("x-unit"="mm", "x-step"=1))]
    width: f64,
    /// Overall depth along Y.
    #[schemars(range(min = 24, max = 120), extend("x-unit"="mm", "x-step"=1))]
    depth: f64,
    #[schemars(range(min = 1, max = 12), extend("x-unit"="mm", "x-step"=0.1))]
    thickness: f64,
    /// Centre distance of the two holes.
    #[schemars(range(min = 12, max = 190), extend("x-unit"="mm", "x-step"=1))]
    spacing: f64,
    /// Through-hole diameter.
    #[schemars(range(min = 2, max = 10), extend("x-unit"="mm", "x-step"=0.1))]
    bore: f64,
}

impl Default for Plate {
    fn default() -> Self {
        Self {
            width: 72.,
            depth: 30.,
            thickness: 4.,
            spacing: 48.,
            bore: 5.4,
        }
    }
}

impl Parameters for Plate {
    const ID: &str = "plate";
    const NAME: &str = "Mounting plate";
    const DESCRIPTION: &str = "Two through holes and an orientation notch at the +X, +Y corner.";

    fn validate(&self) -> Vec<Diagnostic> {
        // Minimum depth 24 and maximum bore 10 also leave 2 mm to the notch.
        if self.spacing + self.bore + 4. > self.width {
            return vec![Diagnostic::error(
                "/spacing",
                "plate.margin",
                "Leave at least 2 mm from each hole to the end of the plate.",
            )];
        }
        vec![]
    }
}

fn frame(name: &str, x: f64, z: f64) -> (String, Rigid) {
    (
        name.into(),
        Rigid::from_xyz([x, 0., z], [0.; 3]).expect("validated dimensions"),
    )
}

impl Anchored for Plate {
    fn anchors(&self) -> Anchors {
        vec![
            frame("left_hole", -self.spacing / 2., self.thickness),
            frame("right_hole", self.spacing / 2., self.thickness),
        ]
    }
}

impl Anchored for Washer {
    fn anchors(&self) -> Anchors {
        vec![
            frame("bottom_center", 0., 0.),
            frame("top_center", 0., self.thickness),
        ]
    }
}

#[cfg(feature = "kernel")]
mod kernel {
    use super::*;
    use anyhow::{Context, Result};
    use cad_kit::{Assembly, Build, BuildCache, Part, Pose};
    use cadrum::{DVec3 as V, Solid};

    impl Build for Plate {
        fn build(&self) -> Result<Assembly> {
            let (x, y, z) = (self.width / 2., self.depth / 2., self.thickness);
            let blank = Solid::cube(V::new(-x, -y, 0.), V::new(x, y, z));
            let notch = Solid::cube(V::new(x - 9., y - 5., -1.), V::new(x + 1., y + 1., z + 1.));
            let holes = [-0.5, 0.5].map(|side| {
                Solid::cylinder(self.bore / 2., V::Z * (z + 2.)).translate(V::new(
                    side * self.spacing,
                    0.,
                    -1.,
                ))
            });
            let solid = (&blank - &notch - &holes[0] - &holes[1]).build()?;
            Ok(Assembly::single(Part::new(
                Self::ID,
                Self::NAME,
                solid,
                [0.27, 0.43, 0.62],
            )))
        }
    }

    impl Build for Document {
        fn build(&self) -> Result<Assembly> {
            self.build_cached(&mut BuildCache::default())
        }

        fn build_cached(&self, cache: &mut BuildCache) -> Result<Assembly> {
            v2::Document::from(self.clone()).build_cached(cache)
        }
    }

    impl Build for v2::Document {
        fn build(&self) -> Result<Assembly> {
            self.build_cached(&mut BuildCache::default())
        }

        fn build_cached(&self, cache: &mut BuildCache) -> Result<Assembly> {
            let worlds = self.resolve().map_err(|issues| {
                let issue = &issues[0];
                anyhow::anyhow!("{}: {}", issue.path, issue.message)
            })?;
            let mut assembly = Assembly::default();
            for def in &self.definitions {
                let recipe = lookup(&def.component).context("unsupported component")?;
                // Manual frame edits affect placement only. The validated digest
                // identifies the exact imported bytes independently of that frame.
                let key = if def.component.model == reference::Reference::ID {
                    serde_json::to_string(&(
                        "assembly/step/v1",
                        &def.component.parameters["sha256"],
                    ))?
                } else if def.component.model == crate::solid_part::Document::ID {
                    // Serialized documents routinely exceed the 4096-byte
                    // key budget. Use the same evaluated signature as standalone
                    // evaluation, scoped to this recipe and component version.
                    let part = parameters::decode::<crate::solid_part::Document>(
                        &def.component.parameters,
                    )
                    .map_err(cad_kit::BuildFailure)?;
                    format!(
                        "assembly/part/{}/{}",
                        def.component.model_version,
                        part.compile().map_err(cad_kit::BuildFailure)?.signature
                    )
                } else {
                    serde_json::to_string(&("assembly/solid/v1", &def.component))?
                };
                let mut part = cache
                    .part(key, || (recipe.build)(&def.component))
                    .with_context(|| format!("building {}", def.id))?;
                part.id.clone_from(&def.id);
                part.name = format!("{} ({})", recipe.spec.name, def.id);
                part.reference = def.reference;
                if def.reference {
                    part.color = [0.95, 0.61, 0.20];
                }
                assembly.add(part);
            }
            for (o, world) in self.instances.iter().zip(worlds) {
                let part = self
                    .definitions
                    .iter()
                    .position(|d| d.id == o.definition)
                    .context("missing definition")?;
                assembly.place(
                    part,
                    Pose {
                        translation: world.translation(),
                        // Keep the author's exact Euler representation for free poses.
                        rotation: if o.attachment.is_some() {
                            world.degrees()
                        } else {
                            o.rotation
                        },
                    },
                );
            }
            Ok(assembly)
        }
    }
}
