"""Recompute the M3 comparison tables from the raw browser observations."""
from collections import Counter
import json
from math import ceil
from pathlib import Path
from statistics import median
import sys

root = Path(sys.argv[1] if len(sys.argv) > 1 else "docs/m3/evidence/perf")


def load(name):
    data = json.loads((root / (name + ".json")).read_text())
    assert data["pass"], name
    return data


def stats(values):
    v = sorted(values)
    return f"{median(v):.2f} / {v[ceil(.95 * len(v)) - 1]:.2f}"


def table(*cells):
    print("| " + " | ".join(map(str, cells)) + " |")


def workload():
    runs = [load(name) for name in ("base", "upgrade", "final")]
    groups = []
    for run in runs:
        edits = run["edits"]
        assert len(edits) == 283 and len(run["startups"]) == 20
        assert edits[-1]["builds"] == 284 and len(run["exports"]) == 40
        assert run["host"] == runs[0]["host"]
        assert [r["configuration"] for r in edits] == [r["configuration"] for r in runs[0]["edits"]]
        group = {k: [r[k] for r in run["startups"]] for k in ("cold", "warm")}
        group["one bay"] = [r for r in edits if "→" in r["path"]]
        for key in ["shared clearance", "return to A"]:
            group[key] = [r for r in edits if r["path"] == key]
        groups.append(group)
    table("ms", "n", "M2.5", "A", "M3")
    table("---", "---:", "---:", "---:", "---:")
    for key in groups[0]:
        n = len(groups[0][key])
        assert all(len(g[key]) == n for g in groups)
        table(key, n, *(stats(r["ms"] for r in g[key]) for g in groups))
    for run in runs:
        edits = run["edits"]
        totals = {k: sum(e["cache"][k] for e in edits)
                  for k in ("solid_builds", "solid_hits", "mesh_misses", "mesh_hits", "evictions")}
        peaks = {k: max(r["memory"][k] for r in edits + run["exports"])
                 for k in ("ui", "worker", "heap")}
        print(run["date"], totals, "peak bytes", peaks)


def gestures(name):
    data = load(name)
    rows = data["gestures"]
    assert len(rows) == 120
    assert not any(m["held"] for m in data["traffic"])
    print("\n", name, data["device"]["backend"])
    print("All dispatches including setup:", Counter(m["kind"] for m in data["traffic"]))
    table("ms", "moves", "input interval", "main", "top", "front", "input to all", "release to all")
    table("---", *(["---:"] * 7))
    for kind, prefix in [("translation", "t"), ("rotation", "r")]:
        sample = [g for g in rows if g["handle"].startswith(prefix)]
        assert len(sample) == 60 and all(g["build"]["at"] >= g["pointerup"] for g in sample)
        def intervals(events, key):
            return stats(b[key]-a[key] for g in sample
                         for a,b in zip(events(g), events(g)[1:]))
        table(kind, sum(len(g["inputs"]) for g in sample),
              intervals(lambda g: g["inputs"], "at"),
              *(intervals(lambda g: g["views"][i], "submitted") for i in range(3)),
              stats(v for g in sample for v in g["latencies"]),
              stats(g["commitMs"] for g in sample))
    for before, after in zip(data["initial"], data["final"], strict=True):
        assert before["total"]["geometry"] == after["total"]["geometry"]
        print("Device bytes: resident / instance writes", after["residentBytes"],
              after["total"]["instances"]["bytes"] - before["total"]["instances"]["bytes"])
    print("Maximum errors:", *(max(d[k] for d in data["drift"]) for k in ("mm","basisError")))
    for r in data["retained"]:
        print(r["gestures"], "UI / worker / JS bytes", r["ui"], r["worker"], r["heap"]["usedSize"])
    for t in data.get("paced", []):
        print("Synthetic", t["handle"], "input / main / top / front intervals",
              *(stats(b[k]-a[k] for a, b in zip(items, items[1:]))
                for items, k in [(t["inputs"], "at"), *((v,"submitted") for v in t["views"])]))


workload()
for path in sorted(root.glob("*.json")):
    if path.stem not in ("base", "upgrade", "final") and "gestures" in json.loads(path.read_text()):
        gestures(path.stem)
