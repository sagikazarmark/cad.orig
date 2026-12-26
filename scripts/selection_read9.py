"""Verify the selection corpus against the independent plate readers."""
import json
import os
from pathlib import Path
import sys

from profiles9 import measure


def load(path):
    return json.loads(path.read_bytes())


def readback(root):
    cases, editor = root/"cases", root/"editor"
    accepted = load(cases/"cases.json")["accepted"]
    report = load(editor/"selection9.json")
    assert report["pass"] and not report["errors"]
    assert len(accepted) == 17 and len(report["outputs"]) == 5
    groups = {}
    for key, case in accepted.items():
        sources = groups.setdefault((case["kind"], case["width"]), [])
        sources.extend([cases/key/"assembly", cases/key/"parts/root"])
        for app in ("customizer", "cad-studio"):
            sources.append(cases/f"{app}-{key}")
            if key in ("assembly-inactive-100", "recovered-80"):
                sources.append(cases/f"{app}-{key}-repeat")
    for name, row in report["outputs"].items():
        groups["through", row["width"]].append(editor/name)
        assert (editor/row["print"]).read_bytes() == (
            cases/f"cad-studio-through-{row['width']}.3mf").read_bytes()
    results = {}
    for (kind, width), sources in groups.items():
        item = {"sources": [str(p.relative_to(root)) for p in sources]}
        for reader, ext in [("step", ".step"), ("print", ".3mf")]:
            item[reader] = measure(reader, width, kind, *(p.with_suffix(ext) for p in sources))
        assert max(item["print"]["max_vertex_deltas_mm"]) <= .0001
        results[f"{kind}-{width}"] = item
        print(kind, width, len(sources), "STEP and 3MF pairs", item["step"]["volume_mm3"], "mm³")
    with (root/"measurements.json").open("x") as f:
        json.dump(results, f, indent=2, allow_nan=False)


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 2 or not os.environ.get("PYTHON"):
        raise SystemExit("Supply PYTHON and the selection-contract directory")
    readback(Path(sys.argv[1]))
