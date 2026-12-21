import json
from pathlib import Path
import subprocess
import tarfile

data = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"
]))
for package in data["packages"]:
    name = package["name"]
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
            assert all(p not in text for p in ("/home/", "/Users/", "/tmp/", "file://")), file
            files.add(file)
        assert {"LICENSE-MIT","LICENSE-APACHE","README.md","src/lib.rs"} <= files
        if name == "dioxus-viewport-wgpu":
            assert "src/mesh.wgsl" in files
        if name == "dioxus-viewport-three-d":
            assert package["publish"] == [] and "src/mesh.vert" in files
        print(stem, len(files), "files verified")
