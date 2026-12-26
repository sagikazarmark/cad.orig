"""Verify Cargo feature boundaries for each separately built application."""
import json
from pathlib import Path
import subprocess
import tomllib


core = "dioxus-viewport-core"
renderer = "dioxus-viewport-wgpu"
viewport = {core, renderer, "dioxus-viewport"}
workspaces = {"customizer", "cad-studio", "cad-workspace"}


def graph(package, wasm=True, features=None):
    args = ["cargo", "tree", "--locked", "--prefix", "none", "-e", "normal,build",
            "--no-dedupe", "--format", "{p}\t{f}", "-p", package]
    if wasm:
        args += ["--target", "wasm32-unknown-unknown"]
    if features:
        args += ["--no-default-features", "--features", features]
    lines = set()
    for row in subprocess.check_output(args, text=True).splitlines():
        identity, _, enabled = row.partition("\t")
        lines.add(identity)
        name = identity.split()[0]
        flags = set(enabled.split(","))
        if name == core:
            assert {"wire", "stl"} <= flags, (package, row)
        if package in workspaces | {"lab", "dioxus-prepare"} and name in (renderer, "dioxus-viewport"):
            backends = {"webgpu", "webgl"}
            expected = set(features.split(",")) if features else backends
            assert flags & backends == expected, (package, features, row)
    # Cargo appends the source to Git packages. Compare full identities so
    # the same version from Git and crates.io cannot pass as a single type.
    for crate in ("dioform", "dioform-core", "dioxus-field", "schemaform",
                  "schemaform-dioxus", "dioxus-daisyui-components", "dioxus", *viewport):
        sources = {line for line in lines if line.startswith(crate + " ")}
        assert len(sources) <= 1, (package, sources)
    return {tuple(line.split()[:2]) for line in lines}


# Require a single published release across all the independently built targets.
locked = tomllib.loads(Path("Cargo.lock").read_text())["package"]
versions = set()
for name in viewport:
    resolved, = (p for p in locked if p["name"] == name)
    assert resolved.get("source") == "registry+https://github.com/rust-lang/crates.io-index", name
    versions.add(resolved["version"])
assert len(versions) == 1, versions

# An accidental default on the component can enable both backends in a
# single-backend Lab build, even when each variant still compiles.
for backend in ("webgpu", "webgl"):
    graph("lab", features=backend)

expected = {
    "cad-cli": {core}, "cad-worker": {core}, "dioxus-parameters": set(), "forms": set(),
    **dict.fromkeys(sorted(workspaces), viewport),
    "dioxus-prepare": viewport, "lab": viewport, "native": {core, renderer},
    "demo": {core, renderer},
}
result = {}
for package, required in expected.items():
    packages = graph(package, package not in ("cad-cli", "native"), "b" if package == "demo" else None)
    names = {name for name, _ in packages}
    assert not names & {"preview", "view-wgpu", "dioxus-viewport-three-d"}
    assert names & viewport == required, (package, names & viewport)
    if package in ("cad-cli", "cad-worker"):
        assert not any(n.startswith(("dioform", "schemaform", "dioxus", "wgpu")) for n in names - {core})
    elif package == "dioxus-prepare":
        assert "cad-prepare" in names
        assert not names & workspaces
        assert not names & {"cad-runtime", "cad-documents", "cad-assembly", "cad-project",
                            "cad-solid", "generators", "cad-kit", "cadrum", "dioxus-parameters"}
    elif package in workspaces | {"forms", "dioxus-parameters"}:
        assert not names & {"model", "cad-kit", "cadrum", "cad-worker"}
        if package in workspaces:
            expected_apps = {"cad-workspace", package}
            assert names & workspaces == expected_apps, (package, names & workspaces)
        else:
            assert not names & {"cad-runtime", "wgpu"}
        if package == "dioxus-parameters":
            assert not names & {"generators", "cad-documents"}
        else:
            assert {"generators", "cad-documents"} <= names
        assert {"schemaform-dioxus", "dioform", "dioxus-daisyui-components"} <= names
        for crate in ["dioxus", "dioxus-core", "dioxus-signals", "dioxus-hooks"]:
            assert [v for n, v in packages if n == crate] == ["v0.7.10"]
    result[package] = [" ".join(p) for p in sorted(packages)]
print(json.dumps(result, indent=2))
