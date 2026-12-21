"""Recheck counts and compare medians/p95 from portable, offline evidence."""
import json
import math
from pathlib import Path
from statistics import median
import sys

if not __debug__:
    sys.exit("Enable Python assertions")
root = Path(sys.argv[1]) if len(sys.argv)>1 else Path("docs/m4.25/evidence")


def read(name):
    return json.loads((root / (name+".json")).read_text())


def stats(rows):
    rows = sorted(rows)
    return median(rows), rows[math.ceil(.95 * len(rows)) - 1]


def gaps(values):
    return [b-a for a,b in zip(values, values[1:])]


sizes = read("sizes")
for name, size in sizes.items():
    print(name, size)
results = []
devices = []
for build in ["base", "candidate"]:
    picks, bench, soak, motion = [read(build+"-"+key) for key in ("picks","bench","soak","motion")]
    summary = motion["summary"]
    devices.append((summary["device"], summary["browser"], motion["canvases"], picks["device"],
                    bench["display"], soak["display"], [r["hit"] for r in picks["samples"]]))
    assert not summary["smoke"] and len(picks["samples"]) == 20
    assert summary["maxDriftMm"] == summary["maxDriftBasisError"] == 0
    assert summary["solidBuilds"] == summary["buildsDuringDrag"] == 0
    assert not any(summary["geometryUploads"]+summary["geometryBytes"])
    assert all(r["resident"] == summary["retained"][0]["resident"] for r in summary["retained"])
    for a,b in zip(*motion["totals"]):
        assert a["geometry"] == b["geometry"]
        for field in ("instances","uniforms"):
            assert a[field]["allocations"] == b[field]["allocations"]
    print(build, "writes per view", [[b[k]["bytes"]-a[k]["bytes"] for k in ("instances","uniforms")]
                                    for a,b in zip(*motion["totals"])])
    samples = soak["samples"][1:]
    assert [s["i"] for s in samples] == list(range(200,1001,100))
    for sample in samples:
        assert sample["geometry"] == samples[0]["geometry"]
        assert sample["marks"] == sample["measures"] == 0
        assert abs(sample["live"]-samples[0]["live"]) <= 65536
        assert abs(sample["blocks"]-samples[0]["blocks"]) <= 256
    print(build, "live", [(s["live"],s["blocks"]) for s in samples])
    rows = {key:[r[key] for r in picks["samples"]] for key in ["pick","toAll"]}
    assert len(bench["samples"]) == 360
    for r in bench["samples"]:
        rows.setdefault(r["action"],[]).append(r["ms"])
        if r["action"] in ("move","swap"):
            assert r["builds"] == r["uploads"] == 0
    assert all(len(v)==20 for v in rows.values())
    assert all(s["undo"]==64 and s["redo"]==0 for s in samples)
    for kind in ("translation","rotation"):
        moves = [g for g in motion["samples"] if g["handle"].startswith(kind[0])]
        assert sum(len(g["inputs"]) for g in moves) >= 300
        assert sum(len(g["latencies"]) for g in moves) >= 300
        for metric in ("inputs","latencies","commit","main","top","front"):
            if metric in ("inputs","latencies"):
                times = [t for g in moves for t in (gaps(g[metric]) if metric=="inputs" else g[metric])]
            elif metric=="commit":
                times = [g["commit"] for g in moves]
            else:
                i = ("main","top","front").index(metric)
                times = [t for g in moves for t in gaps(g["submissions"][i])]
            rows[kind+" "+metric] = times
    results.append(rows)
assert devices[0] == devices[1]
print("ms: baseline median/p95, candidate median/p95; * = review >10%")
for key in results[0]:
    a,b = (stats(r[key]) for r in results)
    print(f"{key:26} {a[0]:7.2f}/{a[1]:7.2f} {b[0]:7.2f}/{b[1]:7.2f}",
          "*" if any(y > 1.1*x for x,y in zip(a,b)) else "")
if (root/"probe.json").exists():
    probe = read("probe")
    for kind in ("internal","stats"):
        r = probe[kind]
        assert r["held"] == {"bytes":16384,"blocks":4}
        assert r["freed"] == {"bytes":0,"blocks":0}
        assert r["marks"] == r["measures"] == 0
        print(kind, "churn ms", stats(r["times"]))
