"""Compare equivalent browser states and isolate restore costs in schema 5."""
import hashlib
import json
from pathlib import Path
from statistics import median
import sys


EMBEDDER = "embedderHeapUsedSize"
FIELDS = ("usedSize", EMBEDDER, "backingStorageSize")


def load(path):
    blob = path.read_bytes()
    print(path.name, hashlib.sha256(blob).hexdigest())
    return [json.loads(line) for line in blob.splitlines()]


def changes(values):
    return [b-a for a, b in zip(values, values[1:])]


def summary(label, values):
    assert len(values) >= 10 and all(type(v) is int and v > 0 for v in values)
    a, b = median(values[:5]), median(values[-5:])
    steps = changes(values)
    rises = sum(v > 0 for v in steps)
    print(label, "medians", a, b, f"{100*(b/a-1):+.3f}%", "last-first",
          values[-1]-values[0], "median step", median(steps), "rises", rises, "/", len(steps))
    return b > 1.01*a or (rises >= .8*len(steps) and b > a)


def hour(rows, identity):
    assert len(rows) == 242 and rows[0]["phase"] == "start" and rows[-1]["phase"] == "complete"
    assert all([r["revision"], r["bundle"]] == identity and r["schema"] == 5
               and r["mode"] == "hour" and r["gc"] is True and not r["errors"] for r in rows)
    samples = rows[1:-1]
    assert [r["phase"] for r in samples] == ["moving","idle","churn","idle"]*60
    assert rows[-1]["time"]-rows[0]["time"] >= 3600000
    print("hour", *identity, "browser", rows[0]["browser"], "adapter", rows[0]["adapter"])
    held = False
    for field in FIELDS:
        # Skip the initial restore for within-cycle deltas: there is no
        # previous post-churn idle observation for that first cycle.
        restore = [r["restoreHeap"][field] for r in samples[::4]]
        moving, idle_m, churn, idle_c = [[r["heap"][field] for r in samples[i::4]] for i in range(4)]
        for label, series in [("restore",restore),("idle after motion",idle_m),("idle after churn",idle_c)]:
            held |= summary(label+" "+field, series)
        if field == EMBEDDER:
            for label, before, after in [
                ("restore", idle_c[:-1], restore[1:]), ("motion", restore, moving),
                ("first idle", moving, idle_m), ("churn", idle_m, churn), ("second idle", churn, idle_c)
            ]:
                delta = [y-x for x,y in zip(before, after, strict=True)]
                print("embedder delta", label, "median", median(delta), "positive/zero/negative",
                      sum(d>0 for d in delta), delta.count(0), sum(d<0 for d in delta))
    return held


def cases(rows, modes, indices, key="n"):
    assert [(r["mode"], r[key]) for r in rows] == [(m,i) for m in modes for i in indices]
    assert len({r["browser"] for r in rows}) == 1
    for mode in modes:
        group = [r for r in rows if r["mode"] == mode]
        assert all(r.get("errors", []) == [] for r in group)
        adapters = {r.get("state", r)["adapter"] for r in group}
        assert len(adapters) == 1
        print(mode, group[0]["browser"], adapters.pop())
        yield mode, group


def visibility(rows):
    held = False
    modes = ("idle","keys","canvas","gl","restore","edges")
    for mode, group in cases(rows, modes, range(61), "i"):
        values = [r["heap"][EMBEDDER] for r in group]
        held |= summary(mode+" embedder", values)
        steps = changes(values[::2])
        print("per two cycles", median(steps), "rises", sum(v>0 for v in steps), "/", len(steps))
    return held


def resources(rows):
    held = False
    kinds = {"Texture","Framebuffer","Renderbuffer","Buffer","VertexArray","Sampler",
             "Sync","Query","TransformFeedback","Shader","Program"}
    for mode, group in cases(rows, ("idle","edges","resize","restore","one"), (0,20,60,100,200)):
        assert all(set(r["totals"]) == kinds for r in group)
        for kind in sorted(kinds):
            stats = [r["totals"][kind] for r in group]
            assert all(set(s) == {"made","deleted","unmatched"} and
                       all(type(v) is int and v>=0 for v in s.values()) and
                       s["unmatched"] == 0 and s["made"] >= s["deleted"] for s in stats)
            for key in ("made","deleted"):
                assert min(changes([s[key] for s in stats])) >= 0
            live = [s["made"]-s["deleted"] for s in stats]
            made = stats[-1]["made"]-stats[0]["made"]
            if kind in ("Framebuffer","Texture"):
                assert stats[0]["made"] >= 3
            if made or len(set(live)) > 1:
                print(mode, kind, "created since warmup", made, "outstanding calls", live)
            held |= live[-1] > live[0]
        print("embedder", [r["heap"][EMBEDDER] for r in group])
    return held


def wrappers(rows):
    """Compare live JS wrappers with explicit WebGL deletions before remount."""
    held = False
    sizes = adapter = None
    for mode, group in cases(rows, ("canvas","targets","viewer-idle","viewer-restore"),
                             (0,20,60,100,200,"remount")):
        sizes = sizes or group[0]["initial"]
        adapter = adapter or group[0]["adapter"]
        assert adapter and len(sizes)==3 and all(len(s)==2 and min(s)>1 for s in sizes)
        assert all(r["adapter"]==adapter and r["initial"]==sizes and r["errors"]==[] for r in group)
        for kind in ("Texture","Framebuffer","Renderbuffer"):
            totals = [r["totals"][kind] for r in group]
            assert all(set(t)=={"made","deleted","reachable","deletedReachable"} and
                       all(type(v) is int and v>=0 for v in t.values()) and
                       t["deletedReachable"]<=min(t["reachable"],t["deleted"]) and
                       t["reachable"]-t["deletedReachable"]<=t["made"]-t["deleted"] for t in totals)
            for key in ("made","deleted"):
                assert min(changes([t[key] for t in totals]))>=0
            for row,t in zip(group[:-1],totals[:-1],strict=True):
                if mode=="canvas":
                    assert not t["made"]
                if mode=="targets" and kind!="Renderbuffer":
                    assert t["deleted"]==6*(5+row["n"]) and t["made"]==3+t["deleted"]
                if mode=="viewer-restore" and kind=="Framebuffer":
                    assert t["deleted"]>=6*(5+row["n"])
            if totals[-1]["made"]:
                alive=[t["reachable"] for t in totals]
                deleted=[t["deletedReachable"] for t in totals]
                print(mode,kind,"reachable",alive,"including deleted",deleted)
                held |= any(min(series[-3:-1])>series[0] for series in (alive,deleted))
        sizes_used=[r["heap"][EMBEDDER] for r in group]
        print("embedder, last sample after remount",sizes_used)
        held |= min(sizes_used[-3:-1])>1.01*sizes_used[0]
    return held


def owners(rows):
    held = False
    for mode, group in cases(rows, ("idle","reload","tools","restore","mount","cancel"), (0,20,100,200)):
        assert all(r["navigations"] == (2 if mode=="reload" else 1) and
                   r["state"]["navigation"] == ("reload" if mode=="reload" else "navigate")
                   for r in group)
        print("first DOM", group[0]["first"]["dom"], "collected DOM", group[-1]["collected"]["dom"])
        for field in FIELDS:
            values = [r["collected"]["heap"][field] for r in group]
            print(field, values)
            held |= min(values[-2:]) > 1.01*values[0]
        # Counts and shallow sizes only. A class name cannot identify the
        # retaining reference or account for all GPU or embedder storage.
        growth = []
        for label in sorted(set().union(*(r["classes"] for r in group))):
            series = [r["classes"].get(label, {"n":0,"bytes":0}) for r in group]
            assert all(type(s[k]) is int and s[k]>=0 for s in series for k in ("bytes","n"))
            counts = [s["n"] for s in series]
            delta = series[-1]["bytes"]-series[0]["bytes"]
            if delta > 0 or counts[-1] > counts[0]:
                growth.append((delta, label, counts))
            if min(changes(counts)) > 0 or (label.startswith("detached:") and counts[-1]>counts[0]):
                print("review count", label, counts)
                held = True
        for category in ("native:", "object:", ""):
            print("shallow bytes and counts", category or "all",
                  sorted((s for s in growth if category in s[1]), reverse=True)[:5])
    return held


def check(root, version):
    timed = root / ("timed"+version)
    def diagnostic(name):
        return load(root / "logs" / f"r{version}-{name}.jsonl")
    held = hour(load(timed/"hour.jsonl"), (timed/"identity").read_text().split())
    held |= visibility(diagnostic("visibility"))
    held |= owners(diagnostic("owners"))
    if version != "10":
        held |= resources(diagnostic("resources"))
        held |= wrappers(diagnostic("wrappers"))
    print("HOLD for memory review" if held else "No additional flags; retain the standalone trace decision")
    return int(held)


if __name__ == "__main__":
    if not __debug__ or len(sys.argv)!=3 or not sys.argv[2].isdigit():
        sys.exit("python3 -B scripts/memory646.py RUN_DIRECTORY VERSION")
    sys.exit(check(Path(sys.argv[1]), sys.argv[2]))
