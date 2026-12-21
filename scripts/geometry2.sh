#!/bin/sh
# From the repository root, with trusted exports. See docs/m2/geometry.md.
set -eu
if [ "$#" -ne 2 ] && [ "$#" -ne 4 ] && [ "$#" -ne 6 ]; then
    echo "usage: $0 CLI_DIR WORKER_DIR [CLI_MOUNT.zip WORKER_MOUNT.zip [CLI_EDIT.zip WORKER_EDIT.zip]]" >&2
    exit 2
fi
py=${PYTHON:-python3}
results=${RESULTS:-out/geometry2-results}
mkdir -p "$results"

verify() {
    "$py" scripts/verify1.py --require-lib3mf "$2" "$3" >"$results/$1.json"
    echo "$1: native/worker parity passed"
}

for id in rack enclosure washer nuc-gauge nuc8; do
    verify "$id" "$1/$id/bundle.zip" "$2/$id.zip"
done
if [ "$#" -ge 4 ]; then
    verify assembly "$3" "$4"
fi
if [ "$#" -eq 6 ]; then
    verify edited "$5" "$6"
fi

"$py" - "$results" "$@" <<'PY'
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from scripts.verify1 import comparable_design

results, native, worker, *assemblies = map(Path, sys.argv[1:])
baseline = Path("docs/m1/evidence")
for name in ("rack", "enclosure", "washer", "nuc-gauge", "nuc8"):
    before = json.loads((baseline / f"verification-{name}.json").read_text())
    after = json.loads((results / f"{name}.json").read_text())
    for report in (before, after):
        for bundle in report["bundles"]:
            del bundle["sha256"]
    assert before == after, f"{name}: measurements differ from archived M1 report"
print("All five reports match M1 except for input ZIP hashes.")

def reports(name):
    return json.loads((results / f"{name}.json").read_text())["bundles"]


if assemblies:
    mount = json.loads(Path("examples/mount.json").read_text())
    sample = reports("assembly")
    assert sample[0]["design"] == mount
    if len(assemblies) == 4:
        # Replay the placement-only edit in scripts/assembly2.mjs.
        mount["parameters"]["instances"][0].update(name="Rotated base", rotation=17, translation=[2, 0, 0])
        cli, browser = reports("edited")
        assert comparable_design(cli["design"]) == comparable_design(mount)
        assert cli["cache"]["solid_builds"] == 3 and browser["cache"]["solid_builds"] == 0
        assert browser["cache"]["mesh_hits"] == 3
        for original, moved in zip(sample, (cli, browser), strict=True):
            for key in ("parts", "plate", "export_build", "references"):
                assert original[key] == moved[key], key


def slice_worker(name, path):
    # Keep toolpaths local and ephemeral. OctoPrint labels are comments only.
    bundle = reports(name)[1]
    copies = [part for part, transform in bundle["build"]]
    with ZipFile(path) as z:
        data = z.read("assembly.3mf")
    with TemporaryDirectory(dir=results) as tmp:
        root = Path(tmp)
        (root / "assembly.3mf").write_bytes(data)
        info_only = os.environ.get("SLICER_INFO_ONLY") == "1"
        args = ["--datadir", "data", "--threads", "2", "--dont-arrange", "--no-ensure-on-bed",
                "--skirts", "0", "--gcode-label-objects", "octoprint", "--info"]
        if not info_only:
            args += ["--export-gcode", "--output", "local.gcode"]
        args.append("assembly.3mf")
        run = subprocess.run([os.environ.get("PRUSA_SLICER", "prusa-slicer"), *args],
                             cwd=root, stdout=subprocess.PIPE, text=True, check=True)
        if not info_only:
            lines = (root / "local.gcode").read_text().splitlines()
    assert run.stdout.count("manifold = yes") == len(copies)
    facets = map(int, re.findall(r"number_of_facets = (\d+)", run.stdout))
    assert sorted(facets) == sorted(bundle["parts"][k]["triangles"] for k in copies)
    if info_only:
        print(f"{name}: manifold and facet checks passed; toolpath checks skipped by SLICER_INFO_ONLY.")
        return
    active = None
    moves = Counter()
    for line in lines:
        if line.startswith("; printing object "):
            active = line.removeprefix("; printing object ")
        elif line.startswith("; stop printing object "):
            active = None
        elif active and line.startswith("G1 ") and " E" in line and (" X" in line or " Y" in line):
            moves[active] += 1
    layers = lines.count(";LAYER_CHANGE")
    assert layers > 1 and Counter(label.split()[0] for label in moves) == Counter(copies), (layers, moves)
    report = dict(assembly_3mf_sha256=sha256(data).hexdigest(), generator=lines[0], args=args,
                  stdout=run.stdout.splitlines(), layers=layers, xy_moves_with_extrusion=moves)
    (results / f"{name}-slicer.json").write_text(json.dumps(report, indent=2) + "\n")
    print(f"{name} slice passed: {layers} layers, {dict(moves)} XY moves with extrusion.")


slice_worker("enclosure", worker / "enclosure.zip")
if assemblies:
    slice_worker("assembly", assemblies[1])
PY
