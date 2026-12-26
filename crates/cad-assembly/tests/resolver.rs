//! Exercise the public assembly contract with a self-contained component lookup.
use cad_assembly::{Anchored, Anchors, Component, Definition, Document, Occurrence, Resolver, v2};
use parameters::{Design, Diagnostic, Parameters, Rigid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{cell::Cell, sync::LazyLock};

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Block<const RECURSIVE: bool> {
    #[schemars(range(min = 2, max = 50))]
    length: f64,
    study: bool,
}

impl<const R: bool> Default for Block<R> {
    fn default() -> Self {
        Self {
            length: 8.,
            study: false,
        }
    }
}

impl<const R: bool> Parameters for Block<R> {
    const ID: &str = if R { "assembly" } else { "test-block" };
    const VERSION: u32 = 7;
    const NAME: &str = "Block";
    const DESCRIPTION: &str = "Two perpendicular mounting faces.";

    fn validate_source(&self, source: &serde_json::Value) -> Vec<Diagnostic> {
        if !source["length"].is_f64() {
            return vec![Diagnostic::error(
                "/length",
                "block.decimal",
                "Use a decimal.",
            )];
        }
        vec![]
    }
}

thread_local! {
    static ANCHOR_CALLS: Cell<usize> = const { Cell::new(0) };
}

impl<const R: bool> Anchored for Block<R> {
    fn anchors(&self) -> Anchors {
        ANCHOR_CALLS.set(ANCHOR_CALLS.get() + 1);
        vec![
            (
                "side".into(),
                Rigid::from_xyz([1., 1., 2.], [-90., 0., 0.]).unwrap(),
            ),
            (
                "end".into(),
                Rigid::from_xyz([self.length, 0., 0.], [0., 90., 0.]).unwrap(),
            ),
        ]
    }

    fn reference_only(&self) -> bool {
        self.study
    }
}

#[cfg(feature = "kernel")]
impl<const R: bool> cad_kit::Build for Block<R> {
    fn build(&self) -> anyhow::Result<cad_kit::Assembly> {
        use cadrum::{DVec3 as V, Solid};
        let solid = Solid::cube(V::ZERO, V::new(self.length, 1., 4.));
        Ok(cad_kit::Assembly::single(cad_kit::Part::new(
            Self::ID,
            Self::NAME,
            solid,
            [0.5; 3],
        )))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Fixture;

#[cfg(feature = "kernel")]
impl cad_assembly::BuildResolver for Fixture {}

impl Resolver for Fixture {
    fn lookup(model: &str) -> Option<&'static Component> {
        #[cfg(not(feature = "kernel"))]
        static BLOCK: LazyLock<Component> = LazyLock::new(Component::of::<Block<false>>);
        #[cfg(feature = "kernel")]
        static BLOCK: LazyLock<Component> = LazyLock::new(Component::buildable::<Block<false>>);
        static RECURSIVE: LazyLock<Component> = LazyLock::new(Component::of::<Block<true>>);
        // Deliberately offer both a mismatched descriptor and a matching
        // descriptor with the reserved assembly ID. The domain must refuse both.
        match model {
            "test-block" | "alias" => Some(&BLOCK),
            "assembly" => Some(&RECURSIVE),
            _ => None,
        }
    }

    fn default_document() -> Document<Self> {
        Document::new(
            vec![Definition {
                id: "base".into(),
                component: Design::new(&Block::<false>::default()),
                reference: false,
            }],
            vec![Occurrence {
                id: "parent".into(),
                definition: "base".into(),
                name: "Parent".into(),
                translation: [10., 20., 30.],
                rotation: 90.,
            }],
        )
    }
}

fn attached() -> v2::Document<Fixture> {
    let mut doc = v2::Document::<Fixture>::default();
    doc.definitions.push(Definition {
        id: "gauge".into(),
        component: Design::new(&Block::<false> {
            length: 5.,
            study: true,
        }),
        reference: true,
    });
    let child = v2::Occurrence {
        id: "child".into(),
        definition: "gauge".into(),
        name: "Child".into(),
        translation: [2., 3., 4.],
        rotation: [90., 0., 90.],
        attachment: Some(v2::Attachment {
            parent: "parent".into(),
            parent_anchor: "end".into(),
            child_anchor: "side".into(),
        }),
    };
    doc.instances.insert(0, child);
    v2::Document::new(doc.definitions, doc.instances)
}

fn near(got: [f64; 3], expected: [f64; 3]) {
    for (a, b) in got.into_iter().zip(expected) {
        assert!((a - b).abs() < 1e-10, "{got:?} vs {expected:?}");
    }
}

fn check_child(world: Rigid, origin: [f64; 3]) {
    near(world.translation(), origin);
    near(world.vector([1., 0., 0.]), [-1., 0., 0.]);
    near(world.vector([0., 1., 0.]), [0., 0., -1.]);
    near(world.vector([0., 0., 1.]), [0., -1., 0.]);
}

#[test]
fn child_before_parent_resolves_named_frames_and_tracks_dimensions_until_detach() {
    let mut doc = attached();
    assert!(doc.validate().is_empty());
    assert_eq!(doc.anchors(0)[1].1.translation(), [5., 0., 0.]);
    assert_eq!(doc.anchors(1)[1].1.translation(), [8., 0., 0.]);
    assert!(doc.anchors(2).is_empty());

    let worlds = doc.resolve().unwrap();
    near(worlds[1].translation(), [10., 20., 30.]);
    // The parent's end is at (10,28,30) with axes (−Z,−X,+Y).
    // Its map (x,y,z) → (−y,z,−x) sends the offset to (−3,4,−2).
    // The offset rotation maps (x,y,z) → (z,x,y); undoing the side
    // rotation first gives a net map (x,y,z) → (−x,−z,−y).
    near(worlds[0].point([1., 1., 2.]), [7., 32., 28.]);
    check_child(worlds[0], [8., 34., 29.]);

    doc.instances.reverse();
    assert_eq!(doc.resolve().unwrap(), [worlds[1], worlds[0]]);
    doc.definitions.reverse();
    assert_eq!(doc.resolve().unwrap(), [worlds[1], worlds[0]]);
    doc.definitions[1].component.parameters["length"] = json!(11.);
    let moved = doc.resolve().unwrap()[1];
    check_child(moved, [8., 37., 29.]);

    doc.instances[1].attachment = None;
    doc.instances[1].translation = moved.translation();
    doc.instances[1].rotation = moved.degrees();
    doc.instances[0].translation = [0.; 3];
    check_child(doc.resolve().unwrap()[1], [8., 37., 29.]);
}

fn error(doc: &v2::Document<Fixture>, code: &str, path: &str) {
    let issues = doc.resolve().unwrap_err();
    assert!(
        issues
            .iter()
            .any(|d| !d.warning && d.code == code && d.path == path),
        "expected {code} at {path}, got {issues:?}"
    );
}

#[test]
fn invalid_component_stops_resolution_before_any_anchor_callback() {
    for (field, value, code, path) in [
        ("model", json!("unknown"), "assembly.component", "model"),
        ("model", json!("alias"), "assembly.component", "model"),
        ("model", json!("assembly"), "assembly.component", "model"),
        ("model_version", json!(1), "model.version", "model_version"),
        (
            "format_version",
            json!(2),
            "format.version",
            "format_version",
        ),
        (
            "parameters",
            json!({"length": 1., "study": true}),
            "value.range",
            "parameters/length",
        ),
        (
            "parameters",
            json!({"length": "5", "study": true}),
            "value.type",
            "parameters/length",
        ),
        (
            "parameters",
            json!([5., true]),
            "value.required",
            "parameters/length",
        ),
        (
            "parameters",
            json!({"length": 5, "study": true}),
            "block.decimal",
            "parameters/length",
        ),
    ] {
        let mut doc = attached();
        let mut design = serde_json::to_value(&doc.definitions[1].component).unwrap();
        design[field] = value;
        doc.definitions[1].component = serde_json::from_value(design).unwrap();
        ANCHOR_CALLS.set(0);
        error(&doc, code, &format!("/definitions/1/component/{path}"));
        assert!(doc.anchors(0).is_empty());
        assert_eq!(ANCHOR_CALLS.get(), 0);
    }
}

#[test]
fn missing_frames_never_fall_back_to_another_frame() {
    let mut doc = attached();
    doc.instances[0].attachment.as_mut().unwrap().parent_anchor = "gone".into();
    error(
        &doc,
        "assembly.anchor",
        "/instances/0/attachment/parent_anchor",
    );
    let mut doc = attached();
    doc.instances[0].attachment.as_mut().unwrap().child_anchor = "gone".into();
    error(
        &doc,
        "assembly.anchor",
        "/instances/0/attachment/child_anchor",
    );
}

#[test]
fn parent_identity_cycles_and_accumulated_extent_have_field_diagnostics() {
    let mut doc = attached();
    // A definition ID is not a parent occurrence ID.
    doc.instances[0].attachment.as_mut().unwrap().parent = "base".into();
    error(&doc, "assembly.parent", "/instances/0/attachment/parent");
    doc.instances[0].attachment.as_mut().unwrap().parent = "child".into();
    error(&doc, "assembly.self", "/instances/0/attachment/parent");
    let mut doc = attached();
    let mut back = doc.instances[0].attachment.clone().unwrap();
    back.parent = "child".into();
    doc.instances[1].attachment = Some(back);
    error(&doc, "assembly.cycle", "/instances/1/attachment/parent");
    doc.instances[1].attachment = None;
    doc.instances[1].translation[1] = 990.;
    error(&doc, "assembly.extent", "/instances/0/translation/1");
}

#[test]
fn both_versions_enforce_reference_policy_and_require_a_printable_definition() {
    let mut old = Document::<Fixture>::default();
    assert!(old.validate().is_empty());
    old.definitions[0].component.parameters["study"] = json!(true);
    assert_eq!(old.validate()[0].code, "assembly.reference");
    old.definitions[0].reference = true;
    assert_eq!(old.validate()[0].code, "assembly.printable");

    let mut doc = attached();
    doc.definitions[1].reference = false;
    error(&doc, "assembly.reference", "/definitions/1/reference");
    doc.definitions[1].reference = true;
    assert!(doc.resolve().is_ok());
    doc.definitions[0].reference = true;
    error(&doc, "assembly.printable", "/definitions");
}

#[cfg(feature = "kernel")]
#[test]
fn build_uses_the_same_lookup_and_keeps_occurrence_order() {
    use cad_kit::Build;
    let assembly = attached().build().unwrap();
    assert!(!assembly.parts[0].reference);
    assert!(assembly.parts[1].reference);
    assert_eq!(assembly.instances[0].part, 1);
    assert_eq!(assembly.instances[1].part, 0);
    let pose = assembly.instances[0].pose;
    check_child(
        Rigid::from_xyz(pose.translation, pose.rotation).unwrap(),
        [8., 34., 29.],
    );
}

#[cfg(feature = "kernel")]
#[test]
fn validation_only_binding_cannot_build_even_from_a_warm_cache() {
    use cad_kit::{Build, BuildCache};

    #[derive(Clone)]
    struct Headless;
    // Even an opted-in resolver must check each component before cache access.
    impl cad_assembly::BuildResolver for Headless {}
    impl Resolver for Headless {
        fn lookup(model: &str) -> Option<&'static Component> {
            static BLOCK: LazyLock<Component> = LazyLock::new(Component::of::<Block<false>>);
            (model == Block::<false>::ID).then(|| &*BLOCK)
        }
        fn default_document() -> Document<Self> {
            let d = Fixture::default_document();
            Document::new(d.definitions, d.instances)
        }
    }
    let mut cache = BuildCache::default();
    let doc = attached();
    doc.build_cached(&mut cache).unwrap();
    let headless = v2::Document::<Headless>::new(doc.definitions, doc.instances);
    assert!(headless.resolve().is_ok());
    assert_eq!(
        headless.build_cached(&mut cache).err().unwrap().to_string(),
        "component has no kernel builder"
    );
}
