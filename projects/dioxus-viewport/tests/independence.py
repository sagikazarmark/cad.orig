"""Verify package roots and normal dependency boundaries on both platforms."""
import json
from pathlib import Path
import subprocess

root = Path.cwd().resolve()
for manifest in ["Cargo.toml", "demo/Cargo.toml"]:
    data = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1", "--manifest-path", manifest
    ]))
    for package in data["packages"]:
        if package["source"] is None:
            path = Path(package["manifest_path"]).resolve()
            assert path.is_relative_to(root), path
            print(path.relative_to(root))
            for dep in package["dependencies"]:
                if "path" in dep:
                    assert Path(dep["path"]).resolve().is_relative_to(root), dep["name"]
for target in ["host-tuple","wasm32-unknown-unknown"]:
    for package in ["dioxus-viewport-core","dioxus-viewport-wgpu","dioxus-viewport"]:
        tree = subprocess.check_output(["cargo","tree","--locked","-p",package,"-e","normal",
            "--target",target,"--prefix","none","--format","{p}"],text=True)
        names = {line.split()[0] for line in tree.splitlines()}
        print(target,package,len(names),"packages")
        if package == "dioxus-viewport-core":
            assert names.isdisjoint({"bincode","wgpu","web-sys","wasm-bindgen"})
        if package != "dioxus-viewport":
            assert not any(n.startswith("dioxus") and n not in {
                package, "dioxus-viewport-core"
            } for n in names)
        if package == "dioxus-viewport" and target.startswith("wasm"):
            assert {"dioxus","wgpu","dioxus-viewport-wgpu","dioxus-viewport-core"} <= names
