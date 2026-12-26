"""M7: check isolated Cargo resolutions and write their feature sets as JSON."""
import hashlib
import json
from pathlib import Path
import subprocess


WASM = "wasm32-unknown-unknown"
CORE = "dioxus-viewport-core"
RENDERERS = {"dioxus-viewport", "dioxus-viewport-wgpu"}
WORKSPACES = {"cad-workspace", "cad-studio", "customizer"}


def expected_edges(package, kernel):
    """Direct edges between checkout packages, plus the external kernel binding."""
    geometry = {"cad-kit", "cadrum"} if kernel else set()
    domains = {"parameters", "cad-assembly", "cad-project", "cad-prepare", "cad-solid"}
    allowed = {
        "parameters": set(),
        "cad-kit": {"parameters", "cadrum"},
        "model": {"cad-kit", "cadrum"},
        "cad-input": {"parameters"},
        "cad-assembly": {"parameters"} | geometry,
        "cad-prepare": geometry,
        "cad-project": {"parameters", "cad-input", "cad-prepare"},
        "cad-solid": {"parameters", "cad-input"} | geometry,
        "generators": {"parameters", "cad-assembly"} | (geometry | {"model"} if kernel else set()),
        "cad-documents": domains | {"generators", "cad-input"} | geometry,
        "cad-runtime": {"parameters"} | ({"cad-kit", "model", "cad-documents"} if kernel else set()),
        "cad-worker": {"cad-documents", "cad-input", "model"} | geometry,
        "cad-cli": domains | {"cad-documents", "cad-input", "model"} | geometry,
        "dioxus-parameters": {"parameters"},
        "dioxus-prepare": {"cad-prepare"},
        "forms": {"parameters", "dioxus-parameters", "cad-documents", "cad-input"},
        "cad-workspace": domains | {"cad-input", "cad-runtime", "cad-documents", "dioxus-parameters", "dioxus-prepare"},
        "customizer": {"cad-workspace", "parameters", "generators", "cad-prepare", "cad-documents",
                       "cad-runtime", "dioxus-parameters"},
        "cad-studio": {"cad-workspace", "parameters", "cad-documents", "cad-solid", "cad-runtime"},
    }
    edges = {}
    pending = [package]
    while pending:
        name = pending.pop()
        if name not in edges:
            edges[name] = allowed[name]
            pending.extend(edges[name] - {"cadrum"})
    return edges


def check(package, feature, tree, root=None):
    root = root or Path.cwd()
    kernel = package in ("cad-cli", "cad-worker") or feature in ("native", "kernel")
    form_ui = package in WORKSPACES | {"forms", "dioxus-parameters"}
    renderer = package in WORKSPACES | {"dioxus-prepare"}
    ui = form_ui or renderer
    web_runtime = package == "cad-runtime" and feature == "web"
    expected = expected_edges(package, kernel)
    exact = {
        "generators": {"kernel"} if kernel else set(),
        "cad-documents": {"kernel"} if kernel else set(),
        "cad-prepare": {"kernel"} if kernel else set(),
        "cad-solid": {"kernel"} if kernel else set(),
        "cad-assembly": {"kernel"} if kernel else set(),
        "cad-runtime": {"native"} if kernel else {"web"},
        "cadrum": {"default", "png"} if package == "cad-cli" else set(),
        CORE: {"stl", "wire"},
    }
    edges = {}
    stack = []
    rows = set()
    names = set()
    for line in tree.splitlines():
        depth, identity, enabled = line.removesuffix(" (*)").split("\t")
        name = identity.split()[0]
        flags = set(enabled.split(",")) if enabled else set()
        names.add(name)
        # Depth retains direct callers even for Cargo's deduplicated (*) rows.
        del stack[int(depth):]
        if not stack and name != package:
            raise ValueError(f"unexpected root {name}")
        local = " (/" in identity
        if name == "cadrum":
            if identity != f"cadrum v0.9.3 ({root}/vendor/cadrum)":
                raise ValueError(f"unexpected kernel binding: {identity}")
            identity = "cadrum v0.9.3 (vendor)"
        elif local:
            if not identity.endswith(f" ({root}/crates/{name})"):
                raise ValueError(f"unexpected path dependency: {name}")
            identity = identity.split(" (/", 1)[0] + " (local)"
            edges.setdefault(name, set())
        if stack and (local or name == "cadrum"):
            edges.setdefault(stack[-1], set()).add(name)
        stack.append(name)
        rows.add((identity, enabled))

        if not kernel and (name in {"model", "cad-kit", "cad-worker", "cad-cli"}
                           or name.startswith(("cadrum", "occt", "opencascade"))):
            raise ValueError(f"unexpected kernel dependency: {name}")
        if not ui and not web_runtime and name != CORE and name.startswith(
                ("dioxus", "dioform", "schemaform", "wgpu")):
            raise ValueError(f"unexpected UI dependency: {name}")
        if not renderer and name.startswith("wgpu"):
            raise ValueError(f"unexpected renderer dependency: {name}")
        if package == "dioxus-prepare" and name.startswith(("dioform", "schemaform", "dioxus-daisyui")):
            raise ValueError(f"unexpected form dependency: {name}")

        if name in exact and flags != exact[name]:
            raise ValueError(f"{name} features: expected {sorted(exact[name])}, got {sorted(flags)}")
        if name == "serde_json" and ("float_roundtrip" not in flags or
                                     ("arbitrary_precision" in flags) != form_ui):
            raise ValueError(f"{package}: unexpected JSON number features: {enabled}")
        if name in RENDERERS and not {"webgl", "webgpu"} <= flags:
            raise ValueError(f"{name} missing a backend: {enabled}")
        if ui and name == "dioxus" and "web" not in flags:
            raise ValueError("missing dioxus/web")

    for name in sorted(edges.keys() | expected.keys()):
        if edges.get(name) != expected.get(name):
            raise ValueError(f"{name} dependencies: expected {expected.get(name)}, got {edges.get(name)}")
    required = {CORE} if kernel or web_runtime else set()
    if web_runtime:
        required.add("dioxus")
    if form_ui:
        required.update({"dioxus", "dioform", "schemaform-dioxus", "dioxus-daisyui-components"})
    if renderer:
        required.update({"dioxus", CORE, *RENDERERS})
    unexpected = (names & {CORE, *RENDERERS}) - required
    if unexpected or required - names:
        raise ValueError(f"unexpected {sorted(unexpected)}, missing {sorted(required - names)}")
    return {
        "edges": {name: sorted(deps) for name, deps in edges.items()},
        # Do not union distinct host/build and target feature sets.
        "features": [[identity, flags.split(",") if flags else []]
                     for identity, flags in sorted(rows)],
    }


def main():
    rustc = subprocess.check_output(["rustc", "-vV"], text=True)
    host, = (line[6:] for line in rustc.splitlines() if line.startswith("host: "))
    targets = {}
    for label, package, target, feature in [
        ("cad-workspace", "cad-workspace", WASM, None),
        ("customizer", "customizer", WASM, None),
        ("cad-studio", "cad-studio", WASM, None),
        ("forms", "forms", WASM, None),
        ("dioxus-parameters", "dioxus-parameters", WASM, None),
        ("dioxus-prepare", "dioxus-prepare", WASM, None),
        ("worker", "cad-worker", WASM, None),
        ("cli", "cad-cli", host, None),
        ("runtime-native", "cad-runtime", host, "native"),
        ("runtime-web", "cad-runtime", WASM, "web"),
        ("generators", "generators", WASM, None),
        ("generators-kernel", "generators", host, "kernel"),
        ("cad-documents", "cad-documents", WASM, None),
        ("documents-kernel", "cad-documents", host, "kernel"),
        ("cad-input", "cad-input", WASM, None),
        ("cad-prepare", "cad-prepare", WASM, None),
        ("cad-project", "cad-project", WASM, None),
        ("cad-solid", "cad-solid", WASM, None),
        ("solid-kernel", "cad-solid", host, "kernel"),
        ("cad-assembly", "cad-assembly", WASM, None),
        ("assembly-kernel", "cad-assembly", host, "kernel"),
        ("prepare-kernel", "cad-prepare", host, "kernel"),
    ]:
        dev_checks = WORKSPACES | {"cad-solid", "cad-assembly", "generators", "dioxus-prepare"}
        edges = "normal,build,dev" if package in dev_checks else "normal,build"
        args = ["cargo", "tree", "--locked", "-e", edges, "--prefix", "depth",
                "--format", "\t{p}\t{f}", "-p", package, "--target", target]
        if feature:
            args += ["--features", feature]
        tree = subprocess.check_output(args, text=True)
        try:
            targets[label] = {"command": args, **check(package, feature, tree)}
        except ValueError as error:
            raise SystemExit(f"{label}: {error}") from error
    print(json.dumps({
        "cargo": subprocess.check_output(["cargo", "--version"], text=True).strip(),
        "lock_sha256": hashlib.sha256(Path("Cargo.lock").read_bytes()).hexdigest(),
        "targets": targets,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
