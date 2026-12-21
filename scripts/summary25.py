"""Recompute the residency, placement and transfer tables from raw browser runs."""
import json
import math
from pathlib import Path
import statistics
import sys


def stats(values):
    a = sorted(values)
    return f"{statistics.median(a):,.2f} / {a[math.ceil(.95 * len(a)) - 1]:,.2f}"


def line(*cells):
    print("|", " | ".join(map(str, cells)), "|")


def table(*cells):
    print()
    line(*cells)
    line(*["---"] * len(cells))


def load(name):
    return json.loads((root / name).read_text())


root = Path(sys.argv[1])
print("# Browser counters\n\nTimes in ms, median / nearest-rank p95. Byte counts are per viewport unless specified.")
table("Adapter", "Mode", "n", "Apply → last submit", "Worker total", "Encode", "Transfer", "Decode",
      "Worker scene bytes", "Geometry + instance bytes")
for adapter in ["webgl", "webgpu", "swiftshader"]:
    runs = load(f"{adapter}.json")
    for mode, data in runs.items():
        points = data["placements"]
        assert not data["errors"] and len(points) == 20
        assert all(p["cache"]["solid_builds"] == 0 for p in points)
        line(adapter, mode, len(points), stats(p["ms"] for p in points),
             stats(p["worker"]["total"] for p in points),
             *(stats(p[k] for p in points) for k in ("encoding", "transfer", "decode")),
             stats(p["packetBytes"] for p in points), stats(b for p in points for b in p["delta"]))

print("\nContemporaneous memory samples in MiB, first / peak / last. WASM is capacity; heap is a Chromium estimate.")
table("Build", "Phase", "n", "UI", "Worker", "Combined WASM", "JS heap", "Worker mesh capacity",
      "GPU geometry", "Of which inactive", "Inactive packet capacity")
for version in ["m2", "m2.5"]:
    data = load(f"{version}.json")
    assert data["pass"] and len(data["edits"]) == 283
    edits, i = data["edits"], data["mixedStart"]
    assert len(edits[i:]) == 160
    for label, rows in [("Rack", edits[1:i]), ("Mixed", edits[i:])]:
        def mem(fn):
            values = [fn(r) / 2**20 for r in rows]
            return " / ".join(f"{n:.3f}" for n in (values[0], max(values), values[-1]))

        line(version, label, len(rows), mem(lambda r: r["memory"]["ui"]), mem(lambda r: r["memory"]["worker"]),
             mem(lambda r: r["memory"]["worker"] + r["memory"]["ui"]), mem(lambda r: r["memory"]["heap"]),
             mem(lambda r: r["cache"]["mesh_bytes"]),
             *(mem(lambda r: r["frame"][key]) if key in rows[0]["frame"] else "—"
               for key in ["residentBytes", "inactiveBytes", "inactivePacketBytes"]))
    if version == "m2.5":
        for r in edits:
            frame = r["frame"]
            assert frame["inactiveBytes"] + frame["inactivePacketBytes"] <= 16 * 2**20
            assert frame["frame"]["geometry"]["bytes"] + frame["frame"]["instances"]["bytes"] == frame["uploaded"]
            if "→" in r["path"]:
                assert frame["frame"]["misses"] == 1 and frame["frame"]["hits"] == 1
            if r["path"] == "return to A":
                assert frame["frame"]["geometry"]["uploads"] == 0 and frame["frame"]["hits"] == 2
        assert edits[-1]["frame"]["total"]["evictions"] > 0

print("\nM2.5 single-view rack, median / p95. Scene bytes include serialization metadata.")
table("Path", "n", "Scene bytes", "Encode", "Transfer", "Geometry bytes", "Instance bytes", "Uniform bytes", "Hits", "Misses")
for label, predicate in [
    ("Shared", lambda s: s == "shared clearance"),
    ("One bay", lambda s: "→" in s),
    ("Return", lambda s: s == "return to A"),
]:
    rows = [r for r in edits if predicate(r["path"])]
    line(label, len(rows), *(stats(r[k] for r in rows) for k in ("bytes", "encoding", "transfer")),
         *(stats(r["frame"]["frame"][k]["bytes"] for r in rows) for k in ("geometry", "instances", "uniforms")),
         *(stats(r["frame"]["frame"][k] for r in rows) for k in ("hits", "misses")))
print("\nCumulative single-view counters after the last edit:\n\n```json")
print(json.dumps(edits[-1]["frame"]["total"], indent=2))
print("```")

print("\nEach paired difference is M2 minus M2.5 in ms. Dispatch includes any debounce.")
table("Path", "Pairs", "Faster", "End to end", "Dispatch", "Job", "Packet", "Decode", "After receipt")
old = load("m2.json")
new = load("m2.5.json")
for group in ["cold", "warm", "one bay", "shared clearance", "return to A", "mixed"]:
    def select(data):
        if group in ("cold", "warm"):
            return [r[group] for r in data["startups"]]
        if group == "mixed":
            return data["edits"][data["mixedStart"]:]
        return [r for r in data["edits"] if r["path"] == group or (group == "one bay" and "→" in r["path"])]

    pairs = list(zip(select(old), select(new), strict=True))
    for a, b in pairs:
        for key in ["path", "configuration", "instances", "volumes"]:
            assert a[key] == b[key]
        assert a["frame"]["triangles"] == b["frame"]["triangles"]
    line(group, len(pairs), sum(a["ms"] > b["ms"] for a, b in pairs),
         *(stats(fn(a) - fn(b) for a, b in pairs) for fn in [
             lambda r: r["ms"], lambda r: r["start"] - r["input"], lambda r: r["total"],
             lambda r: r["packet"], lambda r: r["decode"], lambda r: r["frame"]["submitted"] - r["received"],
         ]))

print("\nCold no-store gzip-9 responses (bytes); times from navigation except streaming instantiate.")
table("Build", "Route", "n", "Raw", "Compressed", "UI WASM gzip", "Streaming", "Form mounted", "Ready")
routes = load("routes.json")
for version in ["m2", "m2.5"]:
    run = routes[version]
    for path, meta in load(f"{version}.json")["payload"].items():
        assert run["assets"][path] == meta
    for name, row in run["routes"].items():
        points = [s for s in run["samples"] if s["name"] == name]
        assert len(points) == 20
        line(version, name, len(points), row["bytes"], row["gzip9"],
             run["assets"][f"{name}/{name}_bg.wasm"]["gzip9"],
             *(stats(s[k] for s in points) for k in ("streamMs", "mountMs", "readyMs")))
