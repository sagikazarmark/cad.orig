"""Export timings/counters, omitting design documents, browser traces and paths."""
from pathlib import Path
import gzip
import hashlib
import json
import sys

stage, demo, output = map(Path, sys.argv[1:4])
run = sys.argv[4] if len(sys.argv)>4 else "paired"
output.mkdir(parents=True, exist_ok=True)


def save(name, value):
    (output / (name + ".json")).write_text(json.dumps(value, separators=(",", ":")) + "\n")


def size(path):
    raw = path.read_bytes()
    return {"bytes": len(raw), "gzip": len(gzip.compress(raw, 9, mtime=0)),
            "sha256": hashlib.sha256(raw).hexdigest()}


sizes = {"demo": size(next(demo.rglob("*.wasm")))}
for build in ["base", "candidate"]:
    tree = stage / build
    sizes[build] = {app: size(next((tree / "dist" / app).glob("*.wasm")))
                    for app in ("studio", "cad")}
    paired = tree / "out" / run
    for action in ["picks", "bench", "soak"]:
        directory = tree / "out/quick/soak" if action == "soak" else paired
        save(build + "-" + action, json.loads((directory / (action + ".json")).read_text()))
    data = json.loads((paired / "gestures.json").read_text())
    assert data["pass"] and not data["errors"]
    motion = {key: data[key] for key in ["date", "args", "cpu", "canvases", "summary", "drift"]}
    motion["totals"] = [[f["total"] for f in data[key]] for key in ["initial", "final"]]
    motion["samples"] = [{
        "handle": g["handle"], "inputs": [i["at"] for i in g["inputs"]],
        "submissions": [[f["submitted"] for f in view] for view in g["views"]],
        "raf": g["raf"], "latencies": g["latencies"], "commit": g["commitMs"],
    } for g in data["gestures"]]
    save(build + "-motion", motion)
save("sizes", sizes)
