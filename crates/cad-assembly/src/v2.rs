//! Directed attachments between named local frames. No kernel or scene state.
use super::{Anchors, Definition, Resolver, lookup};
use parameters::{Design, Diagnostic, Parameters, Rigid, Spec};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, bound = "")]
#[schemars(rename = "Document", bound = "")]
pub struct Document<R> {
    #[schemars(length(min = 1, max = 16))]
    pub definitions: Vec<Definition>,
    #[schemars(length(min = 1, max = 32))]
    pub instances: Vec<Occurrence>,
    #[serde(skip)]
    resolver: std::marker::PhantomData<fn() -> R>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Occurrence {
    pub id: String,
    pub definition: String,
    #[schemars(length(min = 1, max = 64))]
    pub name: String,
    /// World translation if free; offset in the parent anchor frame if attached.
    #[schemars(inner(range(min = -1000, max = 1000)), extend("x-unit"="mm"))]
    pub translation: [f64; 3],
    /// Extrinsic XYZ degrees in the same frame as translation.
    #[schemars(inner(range(min = -360, max = 360)), extend("x-unit"="deg"))]
    pub rotation: [f64; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment: Option<Attachment>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    /// Stable occurrence ID, independent of array order and definition ID.
    pub parent: String,
    pub parent_anchor: String,
    pub child_anchor: String,
}

impl<R> From<super::Document<R>> for Document<R> {
    fn from(old: super::Document<R>) -> Self {
        Self {
            resolver: std::marker::PhantomData,
            definitions: old.definitions,
            instances: old
                .instances
                .into_iter()
                .map(|o| Occurrence {
                    id: o.id,
                    definition: o.definition,
                    name: o.name,
                    translation: o.translation,
                    rotation: [0., 0., o.rotation],
                    attachment: None,
                })
                .collect(),
        }
    }
}

impl<R: Resolver> Default for Document<R> {
    fn default() -> Self {
        R::default_document().into()
    }
}

impl<R: Resolver> Document<R> {
    /// Validate before conversion. An existing v2 document retains its exact JSON values.
    pub fn migrate(design: &Design) -> Result<Design, Vec<Diagnostic>> {
        let legacy = design.model_version == super::Document::<R>::VERSION;
        let spec = if legacy {
            Spec::of::<super::Document<R>>()
        } else {
            Spec::of::<Self>()
        };
        let issues = spec.validate(design);
        if issues.iter().any(|d| !d.warning) {
            return Err(issues);
        }
        if legacy {
            let old = parameters::decode::<super::Document<R>>(&design.parameters)
                .map_err(|d| vec![d])?;
            Ok(Design::new(&Self::from(old)))
        } else {
            Ok(design.clone())
        }
    }
}

impl<R: Resolver> Parameters for Document<R> {
    const ID: &str = super::Document::<R>::ID;
    const NAME: &str = super::Document::<R>::NAME;
    const DESCRIPTION: &str = "Place components freely or attach their named anchors.";
    const VERSION: u32 = 2;

    fn validate(&self) -> Vec<Diagnostic> {
        self.resolve().err().unwrap_or_default()
    }

    fn validate_source(&self, source: &serde_json::Value) -> Vec<Diagnostic> {
        for (i, d) in self.definitions.iter().enumerate() {
            if lookup::<R>(&d.component).is_some_and(|c| c.snapshot)
                && !source["definitions"][i]["component"].is_object()
            {
                return vec![Diagnostic::error(
                    &format!("/definitions/{i}/component"),
                    "doc.object",
                    "Use named fields for the assembly, definition and part snapshot.",
                )];
            }
        }
        self.validate()
    }
}

impl<R> Document<R> {
    pub fn new(definitions: Vec<Definition>, instances: Vec<Occurrence>) -> Self {
        Self {
            definitions,
            instances,
            resolver: std::marker::PhantomData,
        }
    }
}

impl<R: Resolver> Document<R> {
    /// Local anchor frames of an occurrence. Invalid indices or components
    /// offer no choices; `resolve` supplies diagnostics for the whole graph.
    pub fn anchors(&self, index: usize) -> Vec<(String, Rigid)> {
        let Some(o) = self.instances.get(index) else {
            return vec![];
        };
        let Some(def) = self.definitions.iter().find(|def| def.id == o.definition) else {
            return vec![];
        };
        let Some(recipe) = lookup::<R>(&def.component) else {
            return vec![];
        };
        if recipe
            .spec
            .validate(&def.component)
            .iter()
            .any(|d| !d.warning)
        {
            return vec![];
        }
        (recipe.anchors)(&def.component)
    }

    /// Validate and return a complete set of local-to-world transforms, in
    /// occurrence order. The memo table is scoped to this one resolution.
    pub fn resolve(&self) -> Result<Vec<Rigid>, Vec<Diagnostic>> {
        let issues = self.validate_fields();
        if issues.iter().any(|d| !d.warning) {
            return Err(issues);
        }
        let anchors: Vec<_> = self
            .definitions
            .iter()
            .map(|def| {
                let recipe = lookup::<R>(&def.component).expect("validated definition");
                (recipe.anchors)(&def.component)
            })
            .collect();
        let mut worlds = vec![None; self.instances.len()];
        let mut stack = Vec::new();
        (0..self.instances.len())
            .map(|i| {
                self.visit(i, &anchors, &mut worlds, &mut stack)
                    .map_err(|d| vec![d])
            })
            .collect()
    }

    // At most 32 nodes after validate_fields. Visit a parent before its
    // child regardless of array order. An error aborts the entire walk.
    fn visit(
        &self,
        index: usize,
        anchors: &[Anchors],
        worlds: &mut [Option<Rigid>],
        stack: &mut Vec<usize>,
    ) -> Result<Rigid, Diagnostic> {
        if let Some(world) = worlds[index] {
            return Ok(world);
        }
        let o = &self.instances[index];
        let local = Rigid::from_xyz(o.translation, o.rotation).expect("validated placement");
        let Some(link) = &o.attachment else {
            worlds[index] = Some(local);
            return Ok(local);
        };
        stack.push(index);
        let fault = |field: &str, code: &str, message: String| {
            let trace = stack
                .iter()
                .map(|&i| self.instances[i].id.as_str())
                .chain([link.parent.as_str()])
                .collect::<Vec<_>>()
                .join(" → ");
            Diagnostic::error(
                &format!("/instances/{index}/{field}"),
                code,
                format!("{message} Dependency: {trace}."),
            )
        };
        let Some(parent) = self.instances.iter().position(|p| p.id == link.parent) else {
            return Err(fault(
                "attachment/parent",
                "assembly.parent",
                "Choose an existing parent occurrence.".into(),
            ));
        };
        if parent == index {
            return Err(fault(
                "attachment/parent",
                "assembly.self",
                "Choose a different occurrence as parent.".into(),
            ));
        }
        if stack.contains(&parent) {
            return Err(fault(
                "attachment/parent",
                "assembly.cycle",
                "Break the attachment cycle by detaching a child.".into(),
            ));
        }
        let anchor = |i: usize, name: &str, field: &str| {
            let item = &self.instances[i];
            let def = self
                .definitions
                .iter()
                .position(|d| d.id == item.definition)
                .expect("validated definition");
            anchors[def]
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, frame)| *frame)
                .ok_or_else(|| {
                    fault(
                        field,
                        "assembly.anchor",
                        format!("Unknown anchor {name:?} on {}. Restore its producer or detach {} before replacing the part.", item.id,o.id),
                    )
                })
        };
        let target = anchor(parent, &link.parent_anchor, "attachment/parent_anchor")?;
        let source = anchor(index, &link.child_anchor, "attachment/child_anchor")?;
        let parent_world = self.visit(parent, anchors, worlds, stack)?;
        let world = parent_world
            .compose(target)
            .compose(local)
            .compose(source.inverse());
        // A resolved pose must also be representable as a free occurrence
        // so that detach can always preserve the world pose.
        for (axis, coordinate) in world.translation().into_iter().enumerate() {
            if !(-1000.0..=1000.0).contains(&coordinate) {
                return Err(Diagnostic::error(
                    &format!("/instances/{index}/translation/{axis}"),
                    "assembly.extent",
                    format!(
                        "Keep the world origin within ±1000 mm on each axis. Dependency: {} → {}.",
                        o.id, link.parent
                    ),
                ));
            }
        }
        stack.pop();
        worlds[index] = Some(world);
        Ok(world)
    }
}
