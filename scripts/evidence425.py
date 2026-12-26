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


def motion_samples(directory):
    data = json.loads((directory / "gestures.json").read_text())
    assert data["pass"] and not data["errors"]
    motion = {key: data[key] for key in ["date", "args", "cpu", "canvases", "summary", "drift"]}
    motion["totals"] = [[f["total"] for f in data[key]] for key in ["initial", "final"]]
    motion["samples"] = [{
        "handle": g["handle"], "inputs": [i["at"] for i in g["inputs"]],
        "submissions": [[f["submitted"] for f in view] for view in g["views"]],
        "raf": g["raf"], "latencies": g["latencies"], "commit": g["commitMs"],
    } for g in data["gestures"]]
    if data.get("paced"):
        motion["paced"] = [{k: g[k] for k in ("handle", "inputIntervals", "frameIntervals")}
                           for g in data["paced"]]
    return motion


sizes = {"demo": size(next(demo.rglob("*.wasm")))}
for build in ["base", "candidate"]:
    tree = stage / build
    dist = tree / "dist"
    # Attribute the enclosure and rack workloads to the measured UI only.
    app = "customizer" if (dist / "customizer").is_dir() else "studio"
    sizes[build] = {app: size(dist / app / f"{app}_bg.wasm"),
                    "cad": size(dist / "cad/cad_worker_bg.wasm")}
    paired = tree / "out" / run
    for action in ["picks", "bench", "soak"]:
        directory = tree / "out/quick/soak" if action == "soak" else paired
        save(build + "-" + action, json.loads((directory / (action + ".json")).read_text()))
    save(build + "-motion", motion_samples(paired))
    virtual = tree / "out" / ("virtual" if run == "first" else "virtual-reverse")
    if virtual.is_dir():
        save(build + "-virtual", motion_samples(virtual))
save("sizes", sizes)

if run == "first" and (stage / "cross").is_dir():
    cross = {}
    for directory in sorted((stage / "cross").iterdir()):
        bench = json.loads((directory / "bench.json").read_text())
        assert bench["finished"] and len(bench["samples"]) == 360
        picks = json.loads((directory / "picks.json").read_text())
        cross[directory.name] = {
            "picks": picks, "display": bench["display"], "started": bench["started"],
            "width": [r for r in bench["samples"] if r["action"] == "width"],
        }
    save("cross", cross)
