use super::{Checked, Design, PathBuf, Subcommand, error, json, load, project, validate};
use generators::assembly::v2::{Attachment, Document};
use parameters::Parameters;

#[derive(Subcommand)]
pub(super) enum Action {
    New {
        part: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    Frames {
        assembly: PathBuf,
    },
    Extract {
        assembly: PathBuf,
        definition: String,
        #[arg(long)]
        out: PathBuf,
    },
    Insert {
        assembly: PathBuf,
        part: PathBuf,
        definition: String,
        occurrence: String,
        #[arg(long)]
        out: PathBuf,
    },
    Replace {
        assembly: PathBuf,
        definition: String,
        part: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    Fork {
        assembly: PathBuf,
        occurrence: String,
        definition: String,
        #[arg(long)]
        out: PathBuf,
    },
    Attach {
        assembly: PathBuf,
        occurrence: String,
        parent: String,
        parent_anchor: String,
        child_anchor: String,
        #[arg(long)]
        out: PathBuf,
    },
    Detach {
        assembly: PathBuf,
        occurrence: String,
        #[arg(long)]
        out: PathBuf,
    },
}
fn open(path: PathBuf) -> Checked<Document> {
    let d = load(&path)?;
    validate(&d)?;
    if d.model != Document::ID || d.model_version != Document::VERSION {
        return Err(error("assembly.version", "Expected assembly v2"));
    }
    parameters::decode(&d.parameters).map_err(|e| vec![e])
}
fn index(doc: &Document, id: &str) -> Checked<usize> {
    doc.instances
        .iter()
        .position(|o| o.id == id)
        .ok_or_else(|| error("assembly.instance", "Unknown occurrence"))
}
pub(super) fn run(action: Action) -> Checked<()> {
    use Action::*;
    let (design, out) = match action {
        New { part, out } => (Design::new(&Document::snapshot(load(&part)?)?), out),
        Frames { assembly } => {
            let doc = open(assembly)?;
            let poses = doc.resolve()?;
            let rows=doc.instances.iter().enumerate().map(|(i,o)|{
                let frames=doc.anchors(i).into_iter().map(|(key,local)|{
                    let world=poses[i].compose(local);
                    json!({"key":key,"local":generators::solid_part::Frame::from(local),"world":generators::solid_part::Frame::from(world)})
                }).collect::<Vec<_>>();
                json!({"id":o.id,"pose":generators::solid_part::Frame::from(poses[i]),"frames":frames})
            }).collect::<Vec<_>>();
            println!("{}", json!(rows));
            return Ok(());
        }
        Extract {
            assembly,
            definition,
            out,
        } => {
            let d = open(assembly)?
                .definitions
                .into_iter()
                .find(|d| d.id == definition && d.component.model == "solid-part")
                .ok_or_else(|| error("assembly.snapshot", "Unknown part definition"))?;
            (d.component, out)
        }
        Insert {
            assembly,
            part,
            definition,
            occurrence,
            out,
        } => {
            let mut d = open(assembly)?;
            let mut source = Document::snapshot(load(&part)?)?;
            source.definitions[0].id = definition.clone();
            source.instances[0].id = occurrence;
            source.instances[0].definition = definition;
            d.definitions.extend(source.definitions);
            d.instances.extend(source.instances);
            (Design::new(&d), out)
        }
        Replace {
            assembly,
            definition,
            part,
            out,
        } => (
            Design::new(&open(assembly)?.replaced(&definition, load(&part)?)?),
            out,
        ),
        Fork {
            assembly,
            occurrence,
            definition,
            out,
        } => {
            let mut d = open(assembly)?;
            let i = index(&d, &occurrence)?;
            let mut copy = d
                .definitions
                .iter()
                .find(|def| {
                    def.id == d.instances[i].definition && def.component.model == "solid-part"
                })
                .ok_or_else(|| error("assembly.snapshot", "Select a part occurrence"))?
                .clone();
            copy.id = definition.clone();
            d.instances[i].definition = definition;
            d.definitions.push(copy);
            (Design::new(&d), out)
        }
        Attach {
            assembly,
            occurrence,
            parent,
            parent_anchor,
            child_anchor,
            out,
        } => {
            let mut d = open(assembly)?;
            let i = index(&d, &occurrence)?;
            let o = &mut d.instances[i];
            o.attachment = Some(Attachment {
                parent,
                parent_anchor,
                child_anchor,
            });
            o.translation = [0.; 3];
            o.rotation = [0.; 3];
            (Design::new(&d), out)
        }
        Detach {
            assembly,
            occurrence,
            out,
        } => {
            let mut d = open(assembly)?;
            let i = index(&d, &occurrence)?;
            let pose = d.resolve()?[i];
            let o = &mut d.instances[i];
            o.attachment = None;
            o.translation = pose.translation();
            o.rotation = pose.degrees();
            (Design::new(&d), out)
        }
    };
    validate(&design)?;
    let data = serde_json::to_vec_pretty(&design).unwrap();
    generators::preflight(&data, generators::project::DESIGN_BYTES).map_err(|d| vec![d])?;
    project::save(&out, "design.json", &data).map_err(|e| error("snapshot.write", e))
}
