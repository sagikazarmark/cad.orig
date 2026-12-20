use anyhow::{Result, ensure};
use clap::Parser;
use std::{fs, path::PathBuf, time::Instant};

#[derive(Parser)]
enum Command {
    Generate {
        #[arg(long)]
        model: String,
        #[arg(long, default_value = "0.30")]
        gap_mm: String,
        #[arg(long)]
        out: PathBuf,
    },
    Inspect {
        path: PathBuf,
        #[arg(long)]
        json: bool,
    },
}
fn main() -> Result<()> {
    match Command::parse() {
        Command::Inspect { path, .. } => println!("{}", model::inspect_step(&fs::read(path)?)?),
        Command::Generate { model, gap_mm, out } => {
            let start = Instant::now();
            let mut g =
                model::generate(&model, &gap_mm, 1, || start.elapsed().as_secs_f64() * 1000.)?;
            fs::create_dir_all(&out)?;
            let out = out.canonicalize()?;
            ensure!(
                !out.components().any(|c| c.as_os_str() == "fixtures"),
                "refusing fixture output directory"
            );
            let save = |file: &str, data: &[u8]| -> Result<()> {
                let p = out.join(file);
                ensure!(!p.is_symlink(), "refusing symlink");
                fs::write(p, data)?;
                Ok(())
            };
            for ext in ["step", "stl", "glb"] {
                let t = Instant::now();
                let data = g.export(ext)?;
                g.manifest["timings_ms"][ext] = (t.elapsed().as_secs_f64() * 1000.).into();
                save(&format!("gauge.{ext}"), &data)?;
            }
            let mut png = vec![];
            g.solid.write_multiview_png(&mut png)?;
            save("views.png", &png)?;
            save("manifest.json", &serde_json::to_vec_pretty(&g.manifest)?)?;
            println!("{}", g.manifest);
        }
    }
    Ok(())
}
