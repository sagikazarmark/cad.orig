//! M7.1: manufacturing authority comes from the retained job and its layout.
#![cfg(feature = "kernel")]

use cad_documents::manufacturing::transfer;
use cad_kit::{Job, Quality};
use cad_prepare::{Plan, Stock, kernel::Material};
use parameters::Design;
use serde_json::json;

fn coupon() -> Design {
    serde_json::from_str(include_str!("../../../examples/subrack-coupon.json")).unwrap()
}

fn generate(design: &Design) -> Job {
    cad_documents::generate(design, 1, Quality::Preview, || 0.).unwrap()
}

fn fork() -> Job {
    let layout = cad_documents::materialize(&coupon()).unwrap();
    generate(&Design::new(&layout.document))
}

fn defaults(id: &str) -> Design {
    cad_documents::catalog()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap()
        .defaults
}

#[test]
fn every_registered_default_has_a_manufacturing_policy() {
    let mut designs: Vec<_> = cad_documents::catalog()
        .into_iter()
        .map(|s| s.defaults)
        .collect();
    designs.push(serde_json::from_str(include_str!("../../../examples/mount.json")).unwrap());
    for design in designs {
        let job = generate(&design);
        let measured = Material::measure(&job).unwrap_or_else(|e| panic!("{}: {e}", design.model));
        let stock = measured.stock();
        let printable = job
            .assembly
            .instances
            .iter()
            .filter(|o| !job.assembly.parts[o.part].reference)
            .count();
        assert_eq!(stock.parts.len(), printable, "{}", design.model);
        assert!(!stock.coupon);
        assert!(
            stock
                .parts
                .iter()
                .all(|p| p.restricted == (design.model == "modular-subrack"))
        );
    }
}

#[test]
fn changing_a_resolved_copy_cannot_change_the_next_measurement() {
    let job = fork();
    let mut inputs = job.manufacturing().unwrap();
    let cad_kit::Definition::Component { recipe, restricted } = &mut inputs.definitions[0] else {
        panic!("missing recipe")
    };
    assert!(*restricted);
    *restricted = false;
    *recipe = json!(defaults("washer"));
    inputs.definitions[1] = cad_kit::Definition::Standalone;
    inputs.definitions.remove(2);
    inputs.occurrences.clear();
    assert!(
        Material::measure(&job)
            .unwrap()
            .stock()
            .parts
            .iter()
            .all(|p| p.restricted)
    );
}

// A caller can arrange a copy of the stock with every restriction removed.
// Give the exporter a matching, fully placed plan even for a restricted job.
fn placed(stock: &Stock) -> Plan {
    let mut claimed = stock.clone();
    for part in &mut claimed.parts {
        part.restricted = false;
    }
    let mut plan = Plan::seed(&claimed, "coupon".into(), 1);
    plan.arrange(&claimed, None).unwrap();
    plan.check().unwrap();
    for only in [Some(1), None] {
        assert!(plan.errors(&claimed, only).is_empty());
    }
    assert!(plan.copies.iter().all(|c| c.included && c.plate == Some(1)));
    assert!(plan.matches(stock, "coupon", 1));
    plan
}

#[track_caller]
fn assert_invalid_manifest(job: &Job) {
    let measured = Material::measure(job);
    let stock = transfer(job, "stock", None);
    assert!(measured.is_err());
    assert!(stock.is_err());
    assert_eq!(
        stock.unwrap_err().to_string(),
        measured.err().unwrap().to_string()
    );
}

fn transferred_stock(job: &Job) -> Stock {
    serde_json::from_slice(&transfer(job, "stock", None).unwrap()).unwrap()
}

#[test]
fn worker_keeps_only_known_prototype_marks_and_rechecks_placements() {
    let job = generate(&defaults("washer"));
    let mut plan = placed(&transferred_stock(&job));
    let request = |plan: &Plan, label: &str| {
        let payload = format!("{label}\n{}", json!([plan, null]));
        transfer(&job, "plates", Some(&payload))
    };
    for label in ["-fit-override", "-fit-unchecked"] {
        let archive = request(&plan, label).unwrap();
        let filename = format!("plate-001{label}.3mf");
        assert!(
            archive
                .windows(filename.len())
                .any(|w| w == filename.as_bytes())
        );
    }
    assert!(request(&plan, "-custom").is_err());
    assert!(transfer(&job, "zip", Some("-custom")).is_err());
    plan.copies[0].plate = None;
    assert!(request(&plan, "-fit-override").is_err());
}

#[test]
fn approved_coupon_requires_the_complete_specimen() {
    let job = generate(&coupon());
    let measured = Material::measure(&job).unwrap();
    let stock = measured.stock();
    assert_eq!(stock, &transferred_stock(&job));
    assert!(stock.coupon);
    assert_eq!(stock.parts.len(), 4);
    assert!(stock.parts.iter().all(|p| !p.restricted));
    let mut plan = placed(stock);
    for (ext, only) in [("plate", Some(1)), ("plates", None)] {
        assert!(!measured.export(&job, &plan, only).unwrap().is_empty());
        let payload = json!([plan, only]).to_string();
        assert!(!transfer(&job, ext, Some(&payload)).unwrap().is_empty());
    }

    plan.copies[0].included = false;
    plan.copies[0].plate = None;
    plan.check().unwrap();
    for (ext, only) in [("plate", Some(1)), ("plates", None)] {
        assert!(measured.export(&job, &plan, only).is_err());
        let payload = json!([plan, only]).to_string();
        assert!(transfer(&job, ext, Some(&payload)).is_err());
    }
}

#[test]
fn coupon_requires_the_ordered_prototype_list() {
    let mut job = generate(&coupon());
    assert!(!job.export("prototype", None).unwrap().is_empty());
    let mut ids = job
        .manifest
        .as_object_mut()
        .unwrap()
        .remove("prototype_parts")
        .unwrap();
    assert_invalid_manifest(&job);
    assert!(job.export("prototype", None).is_err());
    job.manifest["prototype_parts"] = json!(ids.to_string());
    assert_invalid_manifest(&job);
    assert!(job.export("prototype", None).is_err());
    ids.as_array_mut().unwrap().swap(0, 1);
    job.manifest["prototype_parts"] = ids;
    assert_invalid_manifest(&job);
    assert!(job.export("prototype", None).is_err());
}

#[test]
fn matching_prototype_list_cannot_authorize_an_assembly_fork() {
    let mut job = fork();
    let ids = job
        .assembly
        .parts
        .iter()
        .map(|p| p.id.clone())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["key", "slide", "rail-gauge", "head"]);
    assert!(job.manifest.get("prototype_parts").is_none());
    job.manifest["prototype_parts"] = json!(ids);
    assert_invalid_manifest(&job);
    assert!(job.export("prototype", None).is_err());
    assert!(transfer(&job, "prototype", None).is_err());
}

#[test]
fn export_is_bound_to_the_measured_job_and_unchanged_stock() {
    let job = generate(&coupon());
    let measured = Material::measure(&job).unwrap();
    let plan = placed(measured.stock());
    let other = generate(&coupon());
    assert_eq!(measured.stock(), Material::measure(&other).unwrap().stock());
    assert!(measured.export(&other, &plan, None).is_err());
    let restricted = fork();
    assert!(measured.export(&restricted, &plan, None).is_err());

    let material = Material::measure(&restricted).unwrap();
    let plan = placed(material.stock());
    let mut claimed = material.stock().clone();
    for part in &mut claimed.parts {
        part.restricted = false;
    }
    assert!(plan.errors(&claimed, None).is_empty());
    assert!(material.stock().parts.iter().all(|p| p.restricted));
    assert!(material.export(&restricted, &plan, None).is_err());
    let payload = json!([plan, null]).to_string();
    assert!(transfer(&restricted, "plates", Some(&payload)).is_err());
}

#[test]
fn forced_placements_cannot_authorize_a_fork_or_any_one_of_its_parts() {
    let job = fork();
    let measured = Material::measure(&job).unwrap();
    let stock = measured.stock();
    assert_eq!(stock, &transferred_stock(&job));
    assert!(!stock.coupon);
    assert_eq!(stock.parts.len(), 4);
    assert!(stock.parts.iter().all(|p| p.restricted));

    let plan = placed(stock);
    for (ext, only) in [("plate", Some(1)), ("plates", None)] {
        assert_eq!(plan.errors(stock, only).len(), 4);
        assert!(measured.export(&job, &plan, only).is_err());
        let payload = json!([plan, only]).to_string();
        assert!(transfer(&job, ext, Some(&payload)).is_err());
    }
    // Test each recipe alone so a restriction on a sibling cannot mask a leak.
    for selected in 0..plan.copies.len() {
        let mut single = plan.clone();
        for (i, copy) in single.copies.iter_mut().enumerate() {
            if i != selected {
                copy.included = false;
                copy.plate = None;
            }
        }
        single.check().unwrap();
        assert!(single.matches(stock, "coupon", 1));
        let mut claimed = stock.clone();
        claimed.parts[selected].restricted = false;
        assert!(single.errors(&claimed, Some(1)).is_empty());
        assert_eq!(single.errors(stock, Some(1)).len(), 1);
        assert!(measured.export(&job, &single, Some(1)).is_err());
        let payload = json!([single, 1]).to_string();
        assert!(transfer(&job, "plate", Some(&payload)).is_err());
    }
}

#[test]
fn plan_json_cannot_authorize_restricted_recipes() {
    let job = fork();
    let stock = transferred_stock(&job);
    assert!(!stock.coupon);
    assert!(stock.parts.iter().all(|p| p.restricted));
    let plan = placed(&stock);
    for (ext, only) in [("plate", Some(1)), ("plates", None)] {
        let mut request = json!([plan, only]);
        assert!(transfer(&job, ext, Some(&request.to_string())).is_err());
        request[0]["coupon"] = json!(true);
        assert!(transfer(&job, ext, Some(&request.to_string())).is_err());
        let mut request = json!([plan, only]);
        for copy in request[0]["copies"].as_array_mut().unwrap() {
            copy["restricted"] = json!(false);
        }
        assert!(transfer(&job, ext, Some(&request.to_string())).is_err());
    }
}

#[test]
fn fork_requires_a_recipe_for_each_retained_definition() {
    let mut job = fork();
    job.manifest["configuration"]["parameters"]["definitions"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    assert_invalid_manifest(&job);
    job.manifest["configuration"] = json!(job.design);
    job.manifest["parts"][0]["id"] = json!("unmatched");
    assert_invalid_manifest(&job);
}

#[test]
fn synchronized_manifest_edits_cannot_replace_the_retained_fork() {
    let mut job = fork();
    let mut doc = cad_documents::materialize(&coupon()).unwrap().document;
    // Replace a restricted recipe with a valid printable one, keeping its IDs.
    doc.definitions[1].component = defaults("washer");
    doc.instances[1].attachment = None;
    let replacement = Design::new(&doc);
    assert!(
        cad_documents::validate(&replacement)
            .iter()
            .all(|d| d.warning)
    );
    job.manifest["configuration"] = json!(replacement);
    assert_invalid_manifest(&job);

    // Restore the recipes and change the matching identities on both sides.
    job.manifest["configuration"] = json!(job.design);
    job.manifest["configuration"]["parameters"]["definitions"][1]["id"] = json!("spare");
    job.manifest["configuration"]["parameters"]["instances"][1]["definition"] = json!("spare");
    job.manifest["parts"][1]["id"] = json!("spare");
    assert_invalid_manifest(&job);

    job.manifest["configuration"] = json!(job.design);
    job.manifest["parts"][1]["id"] = json!(job.assembly.parts[1].id);
    job.manifest["configuration"]["parameters"]["instances"][1]["id"] = json!("replacement");
    job.manifest["instances"][1]["id"] = json!("replacement");
    assert_invalid_manifest(&job);
}

#[test]
fn coupon_identity_must_agree_with_the_materialized_layout() {
    let mut job = generate(&coupon());
    let original = job.manifest["instances"][0].clone();
    job.manifest["instances"][0]
        .as_object_mut()
        .unwrap()
        .remove("id")
        .unwrap();
    assert_invalid_manifest(&job);
    job.manifest["instances"][0]["id"] = json!("different");
    assert_invalid_manifest(&job);
    job.manifest["instances"][0] = original.clone();
    job.manifest["instances"][0]["part"] = json!(1);
    assert_invalid_manifest(&job);
    job.manifest["instances"][0] = original;
    job.manifest["instances"].as_array_mut().unwrap().swap(0, 1);
    assert_invalid_manifest(&job);
    job.manifest["instances"].as_array_mut().unwrap().swap(0, 1);

    // Keep the manifest part and the claimed prototype list in agreement.
    job.manifest["parts"][0]["id"] = json!("replacement");
    job.manifest["prototype_parts"][0] = json!("replacement");
    assert_invalid_manifest(&job);
}

#[test]
fn renamed_restricted_recipes_and_printable_siblings_keep_distinct_permissions() {
    let mut doc = cad_documents::materialize(&coupon()).unwrap().document;
    doc.definitions[0].id = "spare".into();
    doc.instances[0].definition = "spare".into();
    doc.instances[0].name = "Approved".into();
    doc.definitions[1].component = defaults("washer");
    doc.instances[1].attachment = None;
    let job = generate(&Design::new(&doc));
    let material = Material::measure(&job).unwrap();
    let stock = material.stock();
    assert!(!stock.coupon);
    assert_eq!(
        stock.parts.iter().map(|p| p.restricted).collect::<Vec<_>>(),
        [true, false, true, true]
    );
    let mut plan = Plan::seed(stock, "mixed".into(), 1);
    plan.arrange(stock, None).unwrap();
    assert!(material.export(&job, &plan, None).is_err());
    assert!(!material.export(&job, &plan, Some(1)).unwrap().is_empty());
}

#[test]
fn standalone_occurrences_skip_references_and_keep_print_axes() {
    let catalog = cad_documents::catalog();
    let rack = catalog.iter().find(|s| s.id == "nuc-rackmount").unwrap();
    let preset = |label| {
        rack.presets
            .iter()
            .find(|(name, _)| name == label)
            .unwrap()
            .1
            .clone()
    };
    let mut design = preset("Dual NUC8 with spacers");
    design.parameters["show_devices"] = json!(true);
    let job = generate(&design);
    let material = Material::measure(&job).unwrap();
    let stock = material.stock();
    assert_eq!(
        stock.parts.iter().map(|p| p.instance).collect::<Vec<_>>(),
        [0, 1, 2, 4, 5, 6]
    );
    assert_eq!(
        stock
            .parts
            .iter()
            .filter(|p| p.definition == "spacer")
            .map(|p| p.occurrence.as_str())
            .collect::<Vec<_>>(),
        ["spacer:1", "spacer:2", "spacer:3", "spacer:4"]
    );
    let legacy = generate(&preset("M3 recess coupon"));
    let material = Material::measure(&legacy).unwrap();
    let stock = material.stock();
    assert!(!stock.coupon && !stock.parts[0].restricted);
    assert_eq!(stock.parts[0].occurrence, "coupon:1");
    assert!(legacy.export("prototype", None).is_err());

    let job = generate(&defaults("enclosure"));
    let material = Material::measure(&job).unwrap();
    let stock = material.stock();
    let lid = &stock.parts[1];
    assert_eq!(lid.occurrence, "lid:1");
    for (axis, sign) in [1., -1., -1.].into_iter().enumerate() {
        assert!((lid.basis[axis][axis] - sign).abs() < 1e-10);
    }
    let mut plan = Plan::seed(stock, "lid".into(), 1);
    plan.arrange(stock, None).unwrap();
    assert!(!material.export(&job, &plan, None).unwrap().is_empty());
}

#[test]
fn enclosure_requires_exact_manifest_part_and_occurrence_counts() {
    let mut job = generate(&defaults("enclosure"));
    let stock = Material::measure(&job).unwrap().stock().clone();
    assert_eq!(stock.parts.len(), 2);
    assert!(stock.parts.iter().all(|p| !p.restricted));
    for key in ["instances", "parts"] {
        let rows = job.manifest[key].as_array_mut().unwrap();
        assert_eq!(rows.len(), 2);
        let last = rows.pop().unwrap();
        assert_invalid_manifest(&job);

        let rows = job.manifest[key].as_array_mut().unwrap();
        rows.push(last.clone());
        rows.push(last);
        assert_invalid_manifest(&job);

        job.manifest[key].as_array_mut().unwrap().pop().unwrap();
    }
    assert_eq!(Material::measure(&job).unwrap().stock(), &stock);
}
