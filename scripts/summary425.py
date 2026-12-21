"""Recheck counts and compare medians/p95 from portable, offline evidence."""
import csv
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
    assert rows and all(math.isfinite(r) and r >= 0 for r in rows)
    return median(rows), rows[math.ceil(.95 * len(rows)) - 1]


def gaps(values):
    return [b-a for a,b in zip(values, values[1:])]


def compare(key, a, b):
    review = any(y > 1.1*x for x, y in zip(a, b))
    print(f"{key:26} {a[0]:7.2f}/{a[1]:7.2f} {b[0]:7.2f}/{b[1]:7.2f}",
          "*" if review else "")


def check_motion(build, motion):
    summary = motion["summary"]
    assert not summary["smoke"] and summary["gestures"] == len(motion["samples"]) == 120
    assert summary["cancellations"] == ["Escape", "pointercancel", "lostpointercapture"]
    assert len(motion["drift"]) == 30
    assert all(r["mm"] == r["basisError"] == 0 for r in motion["drift"])
    assert summary["maxDriftMm"] == summary["maxDriftBasisError"] == 0
    assert summary["solidBuilds"] == summary["buildsDuringDrag"] == 0
    assert not any(summary["geometryUploads"]+summary["geometryBytes"])
    assert all(r["resident"] == summary["retained"][0]["resident"] for r in summary["retained"])
    assert [len(row) for row in motion["totals"]] == [3,3]
    for a,b in zip(*motion["totals"]):
        assert a["geometry"] == b["geometry"]
        for field in ("instances","uniforms"):
            assert a[field]["allocations"] == b[field]["allocations"]
    print(build, "writes per view", [[b[k]["bytes"]-a[k]["bytes"] for k in ("instances","uniforms")]
                                    for a,b in zip(*motion["totals"])])
    for kind in ("translation", "rotation"):
        assert summary[kind]["builds"] == summary[kind]["gestures"] == 60
        group = [g for g in motion["samples"] if g["handle"].startswith(kind[0])]
        assert len(group) == 60 and all(len(g["submissions"]) == 3 for g in group)
        assert sum(len(g["inputs"]) for g in group) >= 300
        assert sum(len(g["latencies"]) for g in group) >= 300
        intervals = [stats(t for g in group for t in gaps(g["submissions"][i])) for i in range(3)]
        print(build, kind, "p95", [round(q,2) for _,q in intervals],
              "PASS" if all(q <= 33 for _,q in intervals) else "MISS", "(33 ms)")


sizes = read("sizes")
for name, size in sizes.items():
    print(name, size)
results = []
devices = []
for build in ["base", "candidate"]:
    picks, bench, soak, motion = [read(build+"-"+key) for key in ("picks","bench","soak","motion")]
    check_motion(build, motion)
    summary = motion["summary"]
    devices.append((summary["device"], summary["browser"], motion["canvases"], picks["device"],
                    bench["display"], soak["display"], [r["hit"] for r in picks["samples"]]))
    assert len(picks["samples"]) == 20 and bench["finished"] and soak["finished"]
    assert picks["browser"] == summary["browser"] == bench["browser"] == soak["browser"]
    assert bench["cpu"] == motion["cpu"] and bench["args"] == motion["args"]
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
        for metric in ("inputs","raf","latencies","commit","main","top","front"):
            if metric in ("inputs","raf","latencies"):
                times = [t for g in moves for t in (g[metric] if metric=="latencies" else gaps(g[metric]))]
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
    compare(key, a, b)
if root.resolve() == Path("docs/m4.25/evidence").resolve():
    provenance = read("provenance")
    for key in ("metadata", "no_deps"):
        graph = provenance[key]
        assert graph["before"] == graph["after"] and graph["defaults"] == ["preview"]
    assert provenance["local_files"]["candidate"] == provenance["local_files"]["base"]
    assert provenance["application_locks"]["base"] == provenance["Cargo.lock"]
    assert len(read("packages")) == 3
    assert len(read("cross")) == 4
    for mode in ("plain", "synthetic", "fill"):
        control = [r for r in read("cancel") if r["mode"] == mode]
        assert [r["i"] for r in control] == list(range(0,1301,100))
        tail = [r["nodes"] for r in control[-4:]]
        assert max(tail) - min(tail) <= 16
        print(mode, "nodes 1000-1300", tail)
    assert read("probe")["browser"] == devices[0][1]
    for build in ("base", "candidate"):
        assert read(build+"-soak") == read("reverse/"+build+"-soak")
        for prefix in ("", "reverse/"):
            assert read(prefix+build+"-virtual")["summary"]["browser"] == devices[0][1]
    assert sizes == read("reverse/sizes")

if (root/"probe.json").exists():
    probe = read("probe")
    assert not probe["plain"]["profiled"]
    for kind in ("internal","stats"):
        r = probe[kind]
        assert r["held"] == {"bytes":16384,"blocks":4}
        assert r["freed"] == {"bytes":0,"blocks":0}
        assert r["marks"] == r["measures"] == 0
        for series in ("rerender","mount"):
            assert len(r[series]) == 10 and all(v == r[series][0] for v in r[series])
        print(kind, "churn ms", stats(r["times"]))

if (root/"cross.json").exists():
    cross = read("cross")
    assert set(cross) == {a+"-"+b for a in ("base","candidate") for b in ("base","candidate")}
    for name,r in cross.items():
        picks = r["picks"]["samples"]
        width = r["width"]
        assert len(picks) == 100 and len(width) == 20
        assert all(p["hit"] == devices[0][-1][0] for p in picks)
        assert r["display"] == devices[0][4] and r["picks"]["device"] == devices[0][3]
        assert all((w["builds"],w["hits"],w["misses"],w["uploads"]) == (1,8,1,5) for w in width)
        print(name, "selection / width / worker", stats(p["toAll"] for p in picks),
              stats(w["ms"] for w in width), stats(w["worker"] for w in width))

if (root/"base-virtual.json").exists():
    virtual = [read(b+"-virtual") for b in ("base","candidate")]
    for name,run in zip(("base","candidate"),virtual):
        assert run["summary"]["device"]["backend"].startswith("WebGPU")
        for field in ("cpu","args","canvases"):
            assert run[field] == virtual[0][field]
        assert run["summary"]["device"] == virtual[0]["summary"]["device"]
        check_motion("virtual "+name, run)
        assert [g["handle"] for g in run["paced"]] == ["tx", "rz"]
        assert all(g["inputIntervals"]["n"] == 95 for g in run["paced"])
    for kind in ("translation", "rotation"):
        for field in ("inputMs", "rafMs", "mainFrameMs", "topFrameMs", "frontFrameMs",
                      "moveToAllViewsMs", "releaseToAcceptedViewsMs"):
            pair = [r["summary"][kind][field] for r in virtual]
            compare("WebGPU "+kind[0]+" "+field, *[(r["median"], r["p95"]) for r in pair])

if (root/"rays.csv").exists():
    with (root/"rays.csv").open() as source:
        rays = list(csv.DictReader(source))
    assert len(rays) == 700 and all(r["equal"] == "true" for r in rays)
    assert read("assembly")["pass"] and read("tour")["finished"]
    assert len(read("backends")) == 12 and all(b["pass"] for b in read("backends"))
    worker = read("worker")
    assert worker["same"] and worker["warm"]["solid_builds"] == 0
    assert read("geometry")["slicer_manifold"] == 4
    print("700 rays, assembly, M4 tour, backend matrix, worker and slicer passed")
