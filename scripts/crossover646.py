"""Reconcile disposable UI/worker crossovers and paired scene packets."""
import json
import math
from pathlib import Path
import re
from statistics import median
import sys

from paired646 import ORDER, COUNTERS
from results646 import p95


SIDES = ("base", "candidate")
ORDERED = ("base-candidate", "candidate-base", "candidate-candidate", "base-base")


def packets(rows):
    indices = [0, 1, *range(100, 1501, 100)]
    assert [(r["index"], r["i"]) for r in rows] == [(side, i) for side in range(2) for i in indices]
    assert len({(r["bytes"], r["capacity"]) for r in rows}) == 1
    for a, b in zip(rows[:17], rows[17:], strict=True):
        assert re.fullmatch("[0-9a-f]{64}", a["hash"]) and a["hash"] == b["hash"]
        assert a["capacity"] >= a["bytes"] > 0
        assert a["cache"] == b["cache"]
        assert a["cache"]["solid_builds"] == a["cache"]["mesh_misses"] == 0
    for series in (rows[:17], rows[17:]):
        assert all(a["time"] < b["time"] for a, b in zip(series, series[1:]))
    print("17 matched packets per worker, bytes/capacity", rows[0]["bytes"], rows[0]["capacity"])


def summarize(picks, bench):
    assert bench["started"] < bench["finished"] and bench["mode"] == "bench"
    assert bench["browser"] == picks["browser"]
    assert picks["device"]["adapter"] == bench["display"]["adapter"]
    assert all(device["dpr"] == 1 and device["navigatorGPU"] is False
               for device in (picks["device"], bench["display"]))
    samples = picks["samples"]
    assert len(samples) == 100
    hit = samples[0]["hit"]
    assert hit and all(p["hit"] == hit and len(p["submit"]) == 3 for p in samples)
    assert [s["action"] for s in bench["samples"]] == ORDER*20
    stats = {"selection": [s["toAll"] for s in samples]}
    for action, hits in (("width", 8), ("device", 9)):
        edits = [r for r in bench["samples"] if r["action"] == action]
        assert all(tuple(row[k] for k in COUNTERS) == (1, hits, 1, 5) for row in edits)
        for field in ("ms", "worker", "dispatch", "solid", "mesh"):
            stats[action+"."+field] = [r[field] for r in edits]
        stats[action+".remainder"] = [r["ms"]-r["worker"]-r["dispatch"] for r in edits]
    for series in stats.values():
        assert all(type(v) in (float, int) and math.isfinite(v) and v >= 0 for v in series)
    setup = (bench["browser"], bench["cpu"], bench["args"], bench["display"], picks["device"], hit)
    return setup, {k: (median(values), p95(values)) for k, values in stats.items()}


def check(read):
    packets(list(map(json.loads, read("logs/worker-packets.jsonl").splitlines())))
    baseline = previous = None
    metrics = {}
    for pair in ORDERED:
        picks, bench = (json.loads(read(f"cross/{pair}/{name}.json")) for name in ("picks", "bench"))
        setup, metrics[pair] = summarize(picks, bench)
        baseline = baseline or setup
        assert setup == baseline
        assert previous is None or previous <= bench["started"]
        previous = bench["finished"]
        print(pair, "median/p95 ms", {k: tuple(round(x, 3) for x in v) for k, v in metrics[pair].items()})
    print("change one side, other side held constant; descriptive, single order")
    held = False
    for fixed in SIDES:
        for factor, before, after in (("UI", "base-"+fixed, "candidate-"+fixed),
                                      ("worker", fixed+"-base", fixed+"-candidate")):
            for name in metrics[before]:
                a, b = metrics[before][name], metrics[after][name]
                review = any(y > 1.10*x for x, y in zip(a, b))
                held |= review
                print(factor, "fixed", fixed, name, "median/p95 delta ms",
                      *(round(y-x, 3) for x, y in zip(a, b)), "review" if review else "")
    return held


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 2:
        sys.exit("python3 -B scripts/crossover646.py COMPAT_DIRECTORY")
    stage = Path(sys.argv[1]).resolve()
    # compat646.sh stages a pinned pre-split tree with its own crossover script.
    app = "customizer" if (stage/"candidate/dist/customizer").is_dir() else "studio"
    for pair in ORDERED:
        for subdir, side in zip((app, "cad"), pair.split("-"), strict=True):
            directory = stage/"cross"/pair/subdir
            assert directory.is_symlink() and directory.resolve(strict=True) == stage/side/"dist"/subdir
    sys.exit(int(check(lambda name: (stage/name).read_bytes())))
