"""Recompute the 720-move WebGL orbit in both orders from the retained series."""
from bisect import bisect_right
from collections import Counter
import json
import math
from pathlib import Path
from statistics import median
import sys


def intervals(ts):
    assert all(type(t) in (float, int) and math.isfinite(t) and t >= 0 for t in ts)
    assert all(a < b for a, b in zip(ts, ts[1:]))
    return [b-a for a, b in zip(ts, ts[1:])]


def rank(values, fraction):
    return sorted(values)[math.ceil(len(values)*fraction)-1]


def audit(data):
    events, draws = data["inputs"], data["submits"]
    assert data["captured"] is True and len(events) == 720
    assert 301 <= len(draws) <= len(events)
    assert 0 <= draws[0]-events[0] < 150 and 0 <= draws[-1]-events[-1] < 150
    assert 54 <= 1000*(len(events)-1)/(events[-1]-events[0]) <= 66
    incoming, outgoing = intervals(events), intervals(draws)
    assert data["orbitInputMs"]["raw"] == incoming
    assert data["orbitMs"]["raw"] == outgoing
    for key, n in (("startupMs", 5), ("selectionMs", 20),
                   ("orbitInputMs", len(incoming)), ("orbitMs", len(outgoing))):
        stats = data[key]
        raw = stats["raw"]
        assert len(raw) == stats["n"] == n
        assert all(type(v) in (int, float) and math.isfinite(v) and v >= 0 for v in raw)
        assert stats["median"] == median(raw) and stats["worst"] == max(raw)
        for field, p in (("p95", .95), ("p99", .99)):
            assert abs(stats[field]-rank(raw, p)) <= .0050001
    active = intervals([t for t in draws if events[0] <= t <= events[-1]])
    assert len(active) == data["activeIntervals"] >= 300
    assert rank(active, .95) == data["activeP95"]
    held = data["activeP95"] > 33 or max(outgoing) > 150
    # Events in (a,b] describe demand between callbacks. They do not prove
    # which pose the GPU used, or which frames reached a physical display.
    demand = Counter(bisect_right(events, b)-bisect_right(events, a)
                     for a, b in zip(draws, draws[1:]))
    return held, demand


def compare(read, version):
    logs = f"logs/r{version}-"
    timed = f"timed{version}/"
    receipts = {}
    for prefix in (logs, timed):
        runs = [line.split() for line in read(prefix+"runs").decode().splitlines()]
        for row in runs:
            if row[-1] != "start":
                assert row[1] not in receipts
                receipts[row[1]] = int(row[-1])
    sizes = {}
    browser = None
    failed = False
    for prefix, order in ((logs, ["reference", "wgpu"]), (timed, ["wgpu", "reference"])):
        for label in order:
            reverse = prefix == logs
            stage = f"r{version}-reverse-{label}" if reverse else label
            source = "logs/"+stage if reverse else timed+label+".out"
            out = read(source).decode().splitlines()
            report, = [json.loads(line) for line in out if line.startswith('{"backend"')]
            backend = "three-d" if label == "reference" else label
            assert report["backend"] == backend
            end, = [line for line in out if line.endswith(f"demo {backend} WebGL2 reload and local-only checks passed")]
            browser = browser or end.split()[0]
            assert end.split()[0] == browser
            payload = (report["raw"], report["gzip"])
            assert payload[0] > payload[1] > 0 and sizes.setdefault(label, payload) == payload
            held, demand = audit(report)
            assert receipts[stage] == int(held), (source, receipts[stage], held)
            errors = out if reverse else read(timed+label+".err").decode().splitlines()
            assert any(line.startswith("HOLD: inspect sustained orbit timing "+backend+" ") for line in errors) == held
            failed |= held
            print(source, browser, len(report["inputs"]), len(report["submits"]),
                  report["activeIntervals"], "active p95", round(report["activeP95"], 3),
                  "ms, inputs between submissions", dict(sorted(demand.items())),
                  "HOLD" if held else "PASS")
    return failed


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 3 or not sys.argv[2].isdigit():
        sys.exit("python3 -B scripts/orbit646.py RUN_DIRECTORY VERSION")
    sys.exit(int(compare(lambda name: (Path(sys.argv[1])/name).read_bytes(), int(sys.argv[2]))))
