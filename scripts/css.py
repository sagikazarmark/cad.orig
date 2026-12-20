"""Stage the locked component sources at one stable Tailwind scan root."""
import json
from pathlib import Path
import shutil
import subprocess

metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--format-version", "1",
    "--filter-platform", "wasm32-unknown-unknown",
]))
kit, = (Path(p["manifest_path"]).parent for p in metadata["packages"]
        if p["name"] == "dioxus-daisyui-components")
scan = Path("target/css-components")
if scan.exists():
    shutil.rmtree(scan)
shutil.copytree(kit / "src/components", scan,
                ignore=shutil.ignore_patterns("docs", "*.md", "*.json"))
subprocess.run(["node_modules/.bin/tailwindcss", "-i", "web/app.css",
                "-o", "target/app.css", "--minify"], check=True)
