import json
from pathlib import Path
import subprocess
import tarfile
import tomllib
import hashlib

data = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"
]))
shipping = {p["name"] for p in data["packages"] if p["publish"] != []}
assert shipping == {"dioxus-viewport", "dioxus-viewport-wgpu", "dioxus-viewport-core"}
for package in data["packages"]:
    name = package["name"]
    if name not in shipping:
        continue
    stem = f'{name}-{package["version"]}'
    path = Path(data["target_directory"], "package", stem + ".crate")
    with tarfile.open(path) as archive:
        files = set()
        for item in archive:
            assert item.isfile() and item.name.startswith(stem + "/")
            file = item.name[len(stem)+1:]
            assert ".." not in Path(file).parts
            assert file in {"Cargo.lock", "Cargo.toml", "Cargo.toml.orig", "LICENSE-APACHE",
                            "LICENSE-MIT", "README.md", ".cargo_vcs_info.json"} or (
                file.startswith(("src/", "tests/", "examples/")) and file.endswith((".rs", ".wgsl", ".vert"))
            ), file
            text = archive.extractfile(item).read().decode()
            assert file not in files
            if file not in {"Cargo.lock","Cargo.toml",".cargo_vcs_info.json"}:
                src=Path(package["manifest_path"]).parent/file.removesuffix(".orig")
                assert text.encode()==src.read_bytes(),file
            assert "dioxus-viewport-three-d" not in text, file
            if file == "Cargo.toml":
                manifest = tomllib.loads(text)
                assert manifest["package"]["name"] == name
                assert manifest["package"]["license"] == "MIT OR Apache-2.0"
                assert "path =" not in text.split("[dependencies.", 1)[-1]
            assert all(p not in text for p in ("/home/", "/Users/", "/tmp/", "file://")), file
            files.add(file)
        assert {"LICENSE-MIT","LICENSE-APACHE","README.md","src/lib.rs"} <= files
        if name == "dioxus-viewport-wgpu":
            assert "src/mesh.wgsl" in files
        print(stem, len(files), "files verified", path.stat().st_size,
              hashlib.sha256(path.read_bytes()).hexdigest())
