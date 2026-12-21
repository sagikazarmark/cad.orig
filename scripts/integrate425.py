"""Stage tracked sources in a new directory. Never rewrite a developer checkout."""
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile


def run(*args, **kw):
    sp.run(args, check=True, **kw)


root = Path.cwd()
out = Path(sys.argv[1]).resolve()
if out.is_relative_to(root) or out.exists():
    sys.exit("Supply a new directory outside the checkout")
out.mkdir(parents=True)
with tempfile.TemporaryFile() as archive:
    run("git", "archive", "HEAD", stdout=archive)
    archive.seek(0)
    run("tar", "-xf", "-", "-C", out, stdin=archive)
os.chdir(out)

if sys.argv[2] == "candidate":
    project = "projects/dioxus-viewport"
    assert Path(project, "Cargo.lock").exists()
    manifest = Path("Cargo.toml")
    text = manifest.read_text().replace('members = ["crates/*"]',
        'members = ["crates/*"]\nexclude = ["crates/preview", "crates/view-wgpu", '
        '"crates/dioxus-viewport", "projects/dioxus-viewport"]')
    text = text.replace('default-members = ["crates/preview"]', 'default-members = ["crates/studio"]')
    text = text.replace('path="crates/preview"',
        f'package="dioxus-viewport-core",path="{project}/crates/dioxus-viewport-core",features=["wire","stl"]')
    manifest.write_text(text)
    for package in ["lab", "studio", "native", "demo"]:
        manifest = Path("crates", package, "Cargo.toml")
        text = manifest.read_text().replace('"../dioxus-viewport"',
            f'"../../{project}/crates/dioxus-viewport"')
        text = text.replace('path="../view-wgpu"',
            f'package="dioxus-viewport-wgpu",path="../../{project}/crates/dioxus-viewport-wgpu"')
        manifest.write_text(text)
    for path in map(Path, ["scripts/ui.sh", "scripts/profile35.sh"]):
        path.write_text(path.read_text().replace("package.preview.", "package.dioxus-viewport-core."))
    run("cargo", "metadata", "--offline", "--format-version", "1", stdout=sp.DEVNULL)
    data = json.loads(sp.check_output(["cargo", "metadata", "--locked", "--format-version", "1"]))
    expected = {"dioxus-viewport-core", "dioxus-viewport-wgpu", "dioxus-viewport"}
    stack = [p for p in data["packages"] if p["name"] in expected | {"preview", "view-wgpu"}]
    assert len(stack) == 3 and {p["name"] for p in stack} == expected
    for p in stack:
        assert Path(p["manifest_path"]) == out / project / "crates" / p["name"] / "Cargo.toml"
    tree = sp.check_output(["cargo", "tree", "--locked", "-p", "studio", "--target",
                            "wasm32-unknown-unknown", "-e", "normal"], text=True)
    for name in sorted(expected):
        print(next(line for line in tree.splitlines() if f"/{project}/crates/{name})" in line))
elif sys.argv[2] != "base":
    sys.exit("expected base or candidate")
