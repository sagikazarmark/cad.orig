"""Stage the locked component sources at one stable Tailwind scan root."""
import json
from pathlib import Path
import shutil
import subprocess

metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--format-version", "1",
    "--filter-platform", "wasm32-unknown-unknown",
]))


def source(name):
    root, = (Path(p["manifest_path"]).parent for p in metadata["packages"]
             if p["name"] == name)
    return root / "src"


scan = Path("target/css-components")
if scan.exists():
    shutil.rmtree(scan)
shutil.copytree(source("dioxus-daisyui-components") / "components", scan / "daisy",
                ignore=shutil.ignore_patterns("docs", "*.md", "*.json"))
shutil.copytree(source("dioxus-viewport"), scan / "viewport")
subprocess.run(["node_modules/.bin/tailwindcss", "-i", "web/app.css",
                "-o", "target/app.css", "--minify"], check=True)
