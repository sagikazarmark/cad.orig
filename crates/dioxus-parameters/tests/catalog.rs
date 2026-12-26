use parameters::descriptor::ModelDescriptor;
use schemaform::{FormDefinition, SubmissionOutcome};

#[test]
fn all_catalog_and_component_descriptors_preserve_the_form_contract() {
    for spec in cad_documents::catalog()
        .into_iter()
        .chain(cad_documents::assembly::components())
    {
        let descriptor = ModelDescriptor::from(&spec);
        assert_eq!(descriptor.identity.source, "builtin");
        assert_eq!(descriptor.identity.id, spec.id);
        assert_eq!(descriptor.identity.revision, spec.version.to_string());
        assert_eq!(descriptor.name, spec.name);
        assert_eq!(descriptor.description, spec.description);
        assert_eq!(descriptor.schema, spec.schema);
        assert_eq!(descriptor.defaults, spec.defaults.parameters);
        let fields = spec.schema["properties"].as_object().unwrap();
        assert!(descriptor.field_order.iter().eq(fields.keys()));
        assert_eq!(descriptor.presets.len(), spec.presets.len());
        for (preset, (name, value)) in descriptor.presets.iter().zip(&spec.presets) {
            assert_eq!(preset.name, *name);
            assert_eq!(preset.values, value.parameters);
            assert_eq!(value.model, spec.id);
            assert_eq!(value.model_version, spec.version);
        }
        let bytes = serde_json::to_vec(&descriptor).unwrap();
        assert_eq!(
            serde_json::from_slice::<ModelDescriptor>(&bytes).unwrap(),
            descriptor
        );
    }
}

#[test]
fn washer_requires_typed_validation_even_when_structurally_valid() {
    let spec = cad_documents::catalog()
        .into_iter()
        .find(|s| s.id == "washer")
        .unwrap();
    let mut design = spec.defaults.clone();
    design.parameters["bore"] = 11.into();
    let mut form = FormDefinition::compiler(spec.schema.clone())
        .compile()
        .unwrap()
        .create_form(design.parameters.clone())
        .unwrap();
    assert!(matches!(
        form.prepare_submission().into_parts().1,
        SubmissionOutcome::Ready(_)
    ));
    assert_eq!(spec.validate(&design)[0].code, "washer.wall");
    for text in ["", "-", "1e", "5."] {
        design.parameters["bore"] = text.into();
        let issue = &spec.validate(&design)[0];
        assert_eq!(issue.path, "/bore");
        assert!(!issue.warning);
    }
}
