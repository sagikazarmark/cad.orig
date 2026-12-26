"""M1-15: compare normal + build dependency graphs for independent components."""
from collections import defaultdict
from subprocess import check_output


targets = {
    "F": "dioxus-parameters",
    "P": "dioxus-prepare",
    "A": "forms",
    "D": "cad-documents",
    "V": "dioxus-viewport",
    "G": "generators",
    "U": "customizer",
    "E": "cad-studio",
    "B": "cad-workspace",
    "W": "cad-worker",
    "C": "cad-cli",
}
packages = defaultdict(set)
for key, package in targets.items():
    triple = "x86_64-unknown-linux-gnu" if key == "C" else "wasm32-unknown-unknown"
    tree = check_output(
        ["cargo", "tree", "--frozen", "--target", triple, "-p", package,
         "-e", "normal,build", "--format", "{p}\t{l}", "--prefix", "none"],
        text=True,
    )
    names = set()
    for line in tree.splitlines():
        name, license_id = line.removesuffix(" (*)").split("\t")
        names.add(name.split()[0])
        # Retain local packages and distinguish their missing declarations.
        if " (/" in name:
            name = name.split(" (/")[0] + " (local)"
        packages[name, license_id or "undeclared"].add(key)
    # The forms app uses the catalog's schemas without its kernel feature.
    if key in "FPV" and {"generators", "cad-documents"} & names:
        raise SystemExit(f"{package} pulls in the model catalog")
    if key in "FA" and any(n.startswith("dioxus-viewport") for n in names):
        raise SystemExit(f"{package} pulls in the viewport")
    kernel = names & {"cadrum", "cad-kit", "model"}
    if (key in "FPADVGUEB" and kernel) or (key in "WC" and "cadrum" not in kernel):
        raise SystemExit(f"unexpected kernel dependencies: {package} {kernel}")

print("package\tdeclared license\tgraphs (incl build)")
for (name, license_id), keys in sorted(packages.items()):
    print(name, license_id, "".join(k for k in targets if k in keys), sep="\t")
