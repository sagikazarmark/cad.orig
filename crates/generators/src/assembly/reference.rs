//! A local, embedded STEP asset and one user-defined frame in its part space.
use super::{Anchored, Anchors};
use parameters::{Diagnostic, Parameters, Rigid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAX_BYTES: usize = 256 * 1024;
const MAX_ENTITIES: usize = 4096;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    /// Original Part 21 text, including line endings.
    #[schemars(length(min = 1, max = 262144))]
    pub step: String,
    /// Lowercase hex SHA-256 of the embedded bytes.
    #[schemars(length(min = 64, max = 64))]
    pub sha256: String,
    /// Manual anchor origin in the imported part's coordinates.
    #[schemars(inner(range(min = -1000, max = 1000)), extend("x-unit"="mm"))]
    pub translation: [f64; 3],
    /// Manual anchor axes: extrinsic X, then Y, then Z.
    #[schemars(inner(range(min = -360, max = 360)), extend("x-unit"="deg"))]
    pub rotation: [f64; 3],
}

impl Default for Reference {
    fn default() -> Self {
        Self::import(include_str!("../../../../examples/asymmetric.step").into())
    }
}

fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

impl Reference {
    /// Package the local source without reading any paths. Validate before use.
    pub fn import(text: String) -> Self {
        Self {
            sha256: digest(&text),
            step: text,
            translation: [0.; 3],
            rotation: [0.; 3],
        }
    }
}

// Bound a deliberately small Part 21 subset before calling the native/WASM
// reader. OCCT is still responsible for parsing the actual geometry.
fn check_step(text: &str) -> Result<(), &'static str> {
    if text.is_empty() || text.len() > MAX_BYTES {
        return Err("Embed a STEP file of 1–262144 bytes.");
    }
    if !text
        .bytes()
        .all(|b| matches!(b, b' '..=b'~' | b'\r' | b'\n' | b'\t'))
    {
        return Err("Use printable ASCII STEP text, tabs and line breaks only.");
    }
    // Omit quoted metadata (including doubled apostrophes) from the structural
    // checks. In particular FILE_DESCRIPTION normally contains a semicolon.
    let mut code = String::with_capacity(text.len());
    let mut quoted = false;
    let mut depth = 0;
    for b in text.bytes() {
        match b {
            b'\'' => quoted = !quoted,
            _ if quoted || b.is_ascii_whitespace() => continue,
            b'(' if depth == 32 => return Err("Limit STEP nesting to 32 levels."),
            b'(' => depth += 1,
            b')' if depth == 0 => return Err("Unbalanced STEP parentheses."),
            b')' => depth -= 1,
            b'/' | b'\\' | b'<' | b'>' | b'@' | b'!' => {
                return Err("Use plain STEP without comments, extensions or external links.");
            }
            _ => {}
        }
        code.push(b.to_ascii_uppercase() as char);
    }
    if quoted || depth != 0 {
        return Err("Incomplete STEP string or list.");
    }
    let malformed = "Use a complete ISO-10303-21 file with one HEADER and one DATA section.";
    let (header, data) = code
        .strip_prefix("ISO-10303-21;HEADER;")
        .and_then(|s| s.strip_suffix(";ENDSEC;END-ISO-10303-21;"))
        .and_then(|s| s.split_once(";ENDSEC;DATA;"))
        .ok_or(malformed)?;
    if !header.contains("FILE_SCHEMA(") || header.contains("ENDSEC;") {
        return Err(malformed);
    }
    if data.contains("EXTERN") || data.contains("DOCUMENT") || data.contains("FILE_") {
        return Err("Export a self-contained STEP solid without external documents or links.");
    }
    if !data.contains("LENGTH_UNIT(") {
        return Err("Declare the STEP length unit before importing.");
    }
    for (i, record) in data.split(';').enumerate() {
        if i >= MAX_ENTITIES {
            return Err("Limit STEP to 4096 entities.");
        }
        let (id, _) = record
            .strip_prefix('#')
            .and_then(|s| s.split_once('='))
            .ok_or(malformed)?;
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(malformed);
        }
    }
    // Check both instance labels and forward references, including sparse IDs.
    for label in data.split('#').skip(1) {
        let digits = label.split(|c: char| !c.is_ascii_digit()).next().unwrap();
        if digits.parse::<u16>().is_err() {
            return Err("Use numeric STEP entity IDs no greater than 65535.");
        }
    }
    Ok(())
}

impl Parameters for Reference {
    const ID: &str = "step-reference";
    const VERSION: u32 = 1;
    const NAME: &str = "STEP reference";
    const DESCRIPTION: &str = "One embedded solid for preview and attachment.";

    fn validate(&self) -> Vec<Diagnostic> {
        let mut issues = vec![];
        if let Err(message) = check_step(&self.step) {
            issues.push(Diagnostic::error("/step", "reference.step", message));
        } else if self.sha256 != digest(&self.step) {
            issues.push(Diagnostic::error(
                "/sha256",
                "reference.digest",
                "STEP content differs from its SHA-256. Restore the original or re-import it.",
            ));
        }
        for (field, values, limit, unit) in [
            ("translation", self.translation, 1000., "mm"),
            ("rotation", self.rotation, 360., "degrees"),
        ] {
            for (axis, value) in values.into_iter().enumerate() {
                if !(-limit..=limit).contains(&value) {
                    issues.push(Diagnostic::error(
                        &format!("/{field}/{axis}"),
                        "value.range",
                        format!("Keep the manual frame within ±{limit} {unit}."),
                    ));
                }
            }
        }
        issues
    }
}

impl Anchored for Reference {
    fn anchors(&self) -> Anchors {
        let frame =
            Rigid::from_xyz(self.translation, self.rotation).expect("validated manual frame");
        vec![("manual".into(), frame)]
    }
}

#[cfg(feature = "kernel")]
impl cad_kit::Build for Reference {
    fn build(&self) -> anyhow::Result<cad_kit::Assembly> {
        use anyhow::{Context, ensure};
        use cad_kit::{Assembly, Part};
        use cadrum::{Solid, Step, Unit};

        if let Some(issue) = self.validate().first() {
            anyhow::bail!("{}: {}", issue.path, issue.message);
        }
        let options = Step {
            unit: Unit::Millimeter,
            ..Default::default()
        };
        let mut solids = Solid::read_step(&mut self.step.as_bytes(), options)
            .context("Could not read the embedded STEP solid")?;
        ensure!(
            solids.len() == 1,
            "Import exactly one STEP solid (found {}).",
            solids.len()
        );
        let solid = solids.remove(0);
        ensure!(
            solid.iter_face().take(257).count() <= 256,
            "Limit the STEP solid to 256 faces."
        );
        let volume = solid.volume();
        ensure!(
            volume.is_finite() && volume > 0.,
            "Expected a positive STEP volume."
        );
        ensure!(
            solid
                .bounding_box()
                .iter()
                .all(|p| p.is_finite() && p.abs().max_element() <= 1000.000001),
            "Keep the STEP solid within ±1000 mm on each axis in part coordinates."
        );
        Ok(Assembly::single(
            Part::new(Self::ID, Self::NAME, solid, [0.95, 0.61, 0.20]).reference(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parameters::Design;
    use serde_json::json;

    fn sample() -> Design {
        serde_json::from_str(include_str!("../../../../examples/reference.json")).unwrap()
    }

    #[test]
    fn embedded_source_and_manual_frame_round_trip() {
        let d = sample();
        let document = super::super::v2::migrate(&d).unwrap();
        assert_eq!(document, d);
        let doc = parameters::decode::<super::super::v2::Document>(&d.parameters).unwrap();
        let r = parameters::decode::<Reference>(&doc.definitions[0].component.parameters).unwrap();
        assert_eq!(r.step, Reference::default().step);
        assert_eq!(r.sha256, digest(&r.step));
        let worlds = doc.resolve().unwrap();
        // On z = 9 + x/4, the upward normal is (-1,0,4)/sqrt(17).
        // The entire wedge is then rotated 90 degrees about Z and translated.
        let s = 17_f64.sqrt();
        for (got, expected) in [
            (worlds[1].translation(), [12., 24., 15.]),
            (worlds[1].vector([0., 0., 1.]), [0., -1. / s, 4. / s]),
        ] {
            for (a, b) in got.into_iter().zip(expected) {
                assert!((a - b).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn invalid_reference_fails_at_its_field() {
        let base = "/definitions/0/component/parameters";
        for (path, value) in [
            (format!("{base}/sha256"), json!("0".repeat(64))),
            (format!("{base}/translation/1"), json!(-1000.01)),
            (format!("{base}/rotation/2"), json!(360.01)),
            ("/definitions/0/reference".into(), json!(false)),
        ] {
            let mut d = sample();
            *d.parameters.pointer_mut(&path).unwrap() = value;
            assert!(
                crate::validate(&d)
                    .iter()
                    .any(|e| !e.warning && e.path == path),
                "{path}"
            );
        }
        let mut d = sample();
        let p = d
            .parameters
            .pointer_mut(base)
            .unwrap()
            .as_object_mut()
            .unwrap();
        p.remove("step");
        assert_eq!(crate::validate(&d)[0].path, format!("{base}/step"));
        let mut r = Reference::default();
        r.step.push('\n');
        assert_eq!(r.validate()[0].path, "/sha256");
        r = Reference::import(r.step);
        r.rotation[2] = f64::NAN;
        r.translation[0] = f64::INFINITY;
        assert_eq!(r.validate().len(), 2);
    }

    #[test]
    fn preflight_bounds_and_external_links() {
        let mut text = Reference::default().step;
        for bad in [
            String::new(),
            text.replace("Clipped", "Ø"),
            text.replace("Clipped", "\0"),
            text.replace("DATA;", "REFERENCE;\n#98=<file:other.stp>;\nENDSEC;\nDATA;"),
            text.replace("DATA;", "DATA;\n#98=DoCuMent_File('other.stp');"),
            text.replace("DATA;", "DATA;\n#98=EXTERNAL_SOURCE('other.stp');"),
            text.replace("DATA;", "DATA;/*comment*/"),
            text.replace("#1=", "#65536="),
            text.replace("LENGTH_UNIT()", ""),
            text.replace("END-ISO-10303-21;", ""),
            text.replace(
                "DATA;",
                &format!("DATA;#98={}{};", "(".repeat(33), ")".repeat(33)),
            ),
            text.replace(
                "DATA;",
                &format!("DATA;{}", "#98=POINT();".repeat(MAX_ENTITIES)),
            ),
        ] {
            assert_eq!(Reference::import(bad).validate()[0].path, "/step");
        }
        text.push_str(&" ".repeat(MAX_BYTES - text.len()));
        assert!(check_step(&text).is_ok());
        text.push(' ');
        assert!(check_step(&text).is_err());
    }

    #[cfg(feature = "kernel")]
    mod kernel {
        use super::*;
        use cad_kit::{Build, Quality};
        use cadrum::{DVec3 as V, Solid, Step, Unit, WriteAssembly};

        #[test]
        fn reader_converts_units_and_requires_one_bounded_solid() -> anyhow::Result<()> {
            let cube = Solid::cube(V::ZERO, V::ONE);
            let second = Solid::cube(V::splat(2.), V::splat(3.));
            let import = |solids: &[&Solid]| -> anyhow::Result<Reference> {
                let mut bytes = vec![];
                Solid::write_step(
                    solids.iter().copied(),
                    &mut bytes,
                    Step {
                        unit: Unit::Inch,
                        assembly: WriteAssembly::Off,
                    },
                )?;
                Ok(Reference::import(String::from_utf8(bytes)?))
            };
            let a = import(&[&cube])?.build()?;
            assert!(a.parts[0].reference);
            assert!((a.parts[0].solid.volume() - 25.4_f64.powi(3)).abs() < 1e-5);
            let two = import(&[&cube, &second])?;
            assert!(two.validate().is_empty());
            assert!(two.build().err().unwrap().to_string().contains("found 2"));
            let large = Solid::cube(V::ZERO, V::splat(40.));
            assert!(import(&[&large])?.build().is_err());
            Ok(())
        }

        #[test]
        fn cold_replay_keeps_reference_out_of_manufacturing() -> anyhow::Result<()> {
            let preview = crate::generate(&sample(), 1, Quality::Preview, || 0.).unwrap();
            assert_eq!(preview.scene.bodies().len(), 2);
            let saved = serde_json::from_slice(&preview.export("json", None)?)?;
            let job = crate::generate(&saved, 2, Quality::Manufacturing, || 0.).unwrap();
            let wedge = &job.assembly.parts[0];
            assert!(wedge.reference);
            assert!((wedge.solid.volume() - 24800. / 3.).abs() < 1e-6);
            assert!(!wedge.solid.contains(V::new(19., 11., 2.)));
            assert!(wedge.solid.contains(V::new(19., -11., 2.)));
            for ext in ["step", "3mf", "glb", "stl", "zip"] {
                assert!(job.export(ext, Some("fixture")).is_err());
            }
            for ext in ["stl", "3mf"] {
                assert!(job.export(ext, None)? == job.export(ext, Some("washer"))?);
            }
            let step = job.export("step", None)?;
            let solids = Solid::read_step(&mut step.as_slice(), Default::default())?;
            assert_eq!(solids.len(), 1);
            let center = V::new(12., 24., 15.) + V::new(0., -1., 4.).normalize();
            assert!(solids[0].center().distance(center) < 1e-6);
            let manifest: serde_json::Value =
                serde_json::from_slice(&job.export("manifest", None)?)?;
            let build = manifest["export"]["build"].as_array().unwrap();
            assert_eq!(build.len(), 1);
            assert_eq!(build[0]["part"], "washer");
            let glb = job.export("glb", None)?;
            let len = u32::from_le_bytes(glb[12..16].try_into()?) as usize;
            let gltf: serde_json::Value = serde_json::from_slice(&glb[20..20 + len])?;
            // The ring spans [6,18] mm in X. The fixture extends past both ends.
            let pos = &gltf["accessors"][0];
            for (bound, x) in [("min", 6.), ("max", 18.)] {
                assert!((pos[bound][0].as_f64().unwrap() * 1000. - x).abs() < 0.025);
            }
            Ok(())
        }
    }
}
