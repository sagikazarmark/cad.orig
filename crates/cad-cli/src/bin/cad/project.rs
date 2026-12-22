use super::{Checked, error, output_dir};
use clap::Subcommand;
use generators::project::{DESIGN_BYTES, MAX_DOCUMENTS, PROJECT_BYTES, Project};
use serde_json::json;
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Subcommand)]
pub(super) enum Action {
    List {
        file: PathBuf,
    },
    Validate {
        file: PathBuf,
    },
    /// Write design.json in a fresh directory, including any embedded source.
    Extract {
        file: PathBuf,
        id: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Write private project.cadproject.json in a fresh directory.
    Pack {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value = "Project")]
        name: String,
    },
}

pub(super) fn bytes(path: &Path, max: usize) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    File::open(path)
        .and_then(|f| f.take(max as u64 + 1).read_to_end(&mut buf))
        .map_err(|e| format!("Cannot read input: {e}"))?;
    if buf.len() > max {
        return Err(format!("Input exceeds {max} bytes"));
    }
    Ok(buf)
}
pub(super) fn save(out: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let dir = output_dir(out).map_err(|_| "Use a fresh safe output directory")?;
    File::create_new(dir.join(name))
        .and_then(|mut f| f.write_all(bytes))
        .map_err(|e| format!("Cannot write private output: {e}"))
}
pub(super) fn id() -> Result<String, String> {
    let mut buf = [0; 16];
    getrandom::fill(&mut buf).map_err(|_| "Cannot allocate identity")?;
    Ok(format!("{:032x}", u128::from_le_bytes(buf)))
}
fn execute(action: Action) -> Result<Project, String> {
    let load = |path: &Path| Project::parse(&bytes(path, PROJECT_BYTES)?);
    match action {
        Action::List { file } | Action::Validate { file } => load(&file),
        Action::Extract { file, id, out } => {
            let p = load(&file)?;
            let doc = p.live(&id).ok_or("Unknown or trashed document ID")?;
            save(
                &out,
                "design.json",
                &serde_json::to_vec_pretty(&doc.design).unwrap(),
            )?;
            Ok(p)
        }
        Action::Pack { files, out, name } => {
            if files.len() > MAX_DOCUMENTS {
                return Err("Maximum eight inputs".into());
            }
            let design = |i: usize| {
                let buf = bytes(&files[i], DESIGN_BYTES)?;
                generators::preflight(&buf, DESIGN_BYTES)
                    .map_err(|d| format!("/documents/{i}/design{}: {}", d.path, d.code))?;
                serde_json::from_slice(&buf)
                    .map_err(|_| format!("/documents/{i}/design: invalid design JSON"))
            };
            let mut p = Project::new(id()?, &name, id()?, "Document 1", design(0)?)
                .map_err(|e| format!("/documents/0: {e}"))?;
            for i in 1..files.len() {
                p.add(id()?, &format!("Document {}", i + 1), design(i)?)
                    .map_err(|e| format!("/documents/{i}: {e}"))?;
            }
            p.active = p.documents[0].id.clone();
            let data = serde_json::to_vec(&p).unwrap();
            Project::parse(&data)?;
            save(&out, "project.cadproject.json", &data)?;
            Ok(p)
        }
    }
}
pub(super) fn run(action: Action, machine: bool) -> Checked<()> {
    let list = matches!(&action, Action::List { .. } | Action::Pack { .. });
    let p = execute(action).map_err(|e| error("project", e))?;
    let mut summary =
        json!({"valid":true,"project_version":p.project_version,"count":p.documents.len()});
    if list {
        summary["active"] = json!(p.active);
        summary["documents"] = p
            .documents
            .iter()
            .map(|d| {
                json!({
                    "id":d.id,"model":d.design.model,"revision":d.revision,"trashed":d.trashed
                })
            })
            .collect();
    }
    if machine {
        println!("{summary}");
    } else {
        println!(
            "Valid project · {} documents · keep editable files private",
            p.documents.len()
        );
        if list {
            for d in p.documents {
                println!(
                    "{}\t{}\tr{}{}",
                    d.id,
                    d.design.model,
                    d.revision,
                    if d.trashed {
                        " (trash)"
                    } else if d.id == p.active {
                        " (active)"
                    } else {
                        ""
                    }
                );
            }
        }
    }
    Ok(())
}
