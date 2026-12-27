"""Scan locked components and one UI in an invocation-specific directory."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("app", nargs="?", choices=["customizer", "cad-studio", "forms", "model-forms-m2", "model-forms-m5"])
parser.add_argument("--out", type=Path)
args = parser.parse_args()
if args.out is None:
    if args.app:
        parser.error("Choose an independent --out directory for the application")
    # The standalone studio-css command builds just the shared styles.
    args.out = Path("target")

metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--format-version", "1",
    "--filter-platform", "wasm32-unknown-unknown",
]))


def source(name):
    root, = (Path(p["manifest_path"]).parent for p in metadata["packages"]
             if p["name"] == name)
    return root / "src"


target = Path("target")
for directory in (target, args.out):
    if directory.resolve() != directory.absolute():
        raise SystemExit(f"Unexpected CSS directory link: {directory}")
    directory.mkdir(parents=True, exist_ok=True)

# Tailwind resolves @source relative to the generated stylesheet. Do not
# share a scan tree or a pending output with a concurrent build.
with TemporaryDirectory(dir=target, prefix="css-") as work, TemporaryDirectory(dir=args.out) as output:
    scan = Path(work) / "components"
    shutil.copytree(source("dioxus-daisyui-components") / "components", scan / "daisy",
                    ignore=shutil.ignore_patterns("docs", "*.md", "*.json"))
    shutil.copytree(source("dioxus-viewport"), scan / "viewport")
    style = Path(work) / "entry.css"
    sources = '@import "../../web/app.css";\n'
    if args.app == "cad-studio":
        sources += '@import "../../crates/cad-studio/src/drawing.css";\n'
    if args.app == "model-forms-m5":
        sources += '@import "../../web/mucad/overlay.css";\n'
    sources += '@source "./components";\n'
    if args.app in ("model-forms-m2", "model-forms-m5"):
        sources += f'@source "../../crates/customizer/examples/{args.app}.rs";\n'
        if args.app == "model-forms-m5":
            sources += '@source "../../crates/customizer/examples/model-forms-m5";\n'
    elif args.app:
        sources += f'@source "../../crates/{args.app}/src";\n'
    style.write_text(sources)
    result = Path(output) / "app.css"
    subprocess.run(["node_modules/.bin/tailwindcss", "-i", style,
                    "-o", result, "--minify"], check=True)
    # Replace the directory entry atomically, never write through a link.
    result.replace(args.out / "app.css")
