"""Verify Cargo feature boundaries for each separately built application."""
import json
import subprocess


def graph(package, wasm=True):
    args = ["cargo", "tree", "--locked", "--prefix", "none", "-e", "normal,build",
            "--no-dedupe", "--format", "{p}", "-p", package]
    if wasm:
        args += ["--target", "wasm32-unknown-unknown"]
    lines = subprocess.check_output(args, text=True).splitlines()
    return {tuple(line.split()[:2]) for line in lines}


result = {}
for package in ["cad-cli", "cad-worker", "dioxus-parameters", "studio"]:
    packages = graph(package, package != "cad-cli")
    names = {name for name, _ in packages}
    if package in ("cad-cli", "cad-worker"):
        assert not any(n.startswith(("dioform", "schemaform", "dioxus", "wgpu")) for n in names)
    else:
        assert not names & {"model", "cad-kit", "cadrum", "cad-worker"}
        if package == "dioxus-parameters":
            assert not names & {"cad-runtime", "preview", "wgpu", "view-wgpu", "dioxus-viewport"}
        assert {"schemaform-dioxus", "dioform", "dioxus-daisyui-components"} <= names
        for crate in ["dioxus", "dioxus-core", "dioxus-signals", "dioxus-hooks"]:
            assert [v for n, v in packages if n == crate] == ["v0.7.10"]
    result[package] = [" ".join(p) for p in sorted(packages)]
print(json.dumps(result, indent=2))
