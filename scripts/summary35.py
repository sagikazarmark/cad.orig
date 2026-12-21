"""Revalidate paired samples and print nearest-rank tables. Standard library only."""
from math import ceil
from pathlib import Path
from statistics import median
import gzip
import json
import sys

root = Path(sys.argv[1] if len(sys.argv)>1 else "docs/m3.5/evidence")


def load(path):
    with (gzip.open(path, "rt") if path.suffix==".gz" else path.open()) as f:
        return json.load(f)


def stats(seq):
    v = sorted(seq)
    return f"{median(v):.2f}/{v[ceil(.95*len(v))-1]:.2f}"


def row(*args):
    print("| " + " | ".join(map(str,args)) + " |")


def paired(reps):
    print("Release ms, median/p95: total solid mesh transfer decode submit; >1s; worst; shared/cached")
    outputs = {}
    for path in reps:
        run = load(path)
        assert run["pass"] and run["n"] in [1,20]
        edits = run["edits"]
        keys = [(e["path"],e["configuration"],e["instances"],e["volumes"],e["frame"]["triangles"]) for e in edits]
        signature = [keys,run["host"],run["args"],run["startups"][0]["browser"],run["startups"][0]["warm"]["adapter"]]
        assert outputs.setdefault(run["seed"],signature)==signature
        group=lambda key:[e for e in edits if e["path"]==key]
        for key,hits in [("shared",0),("cached",2),("nuc7 → nuc8",1),("nuc8 → nuc7",1)]:
            data=group(key)
            for e in data:
                c=e["cache"]
                assert c["solid_hits"]==c["mesh_hits"]==hits and c["solid_builds"]==c["mesh_misses"]==2-hits
            if hits!=1:
                continue
            assert len(data)==(8 if run["n"]==1 else 20)
            row(path.parent.name,key,len(data),*(stats(e[k] for e in data) for k in ("ms","solid","mesh","transfer","decode")),
                stats(e["frame"]["submitMs"] for e in data),sum(e["ms"]>1000 for e in data),
                round(max(e["ms"] for e in data),2),*(stats(e["ms"] for e in group(k)) for k in ("shared","cached")))
        gap=lambda key:sorted(e["configuration"]["parameters"]["side_clearance"] for e in group(key))
        assert gap("nuc7 → nuc8")==gap("nuc8 → nuc7")
    if reps:
        assert len(outputs)*2==len(reps)


def memory(files):
    print("UI live change per 100 commits, blocks/100; final live, UI capacity, worker, heap, history, cancel delta, fresh live")
    for path in files:
        d=load(path)
        assert d["pass"]
        cycles=[s for s in d["samples"] if s["phase"]=="cycle"]
        a=next((s for s in cycles if s["commits"]==200),cycles[0])
        b=cycles[-1]
        cancel,fresh=d["samples"][-2:]
        assert all(s["total"]["geometry"]==a["total"]["geometry"] for s in cycles+[cancel])
        assert fresh["undo"]==fresh["redo"]==fresh["historyBytes"]==0
        n=(b["commits"]-a["commits"])/100
        if n<=0: continue
        row(path.stem,round((b["live"]-a["live"])/n,1),round((b["count"]-a["count"])/n,1),
            *(b[k] for k in ("live","ui","worker","heap","historyBytes")),cancel["live"]-b["live"],fresh["live"])
        if path.stem.startswith("after-"):
            assert abs(b["live"]-a["live"])<=65536 and abs(b["count"]-a["count"])<=256
            assert b["historyBytes"]==b["currentSource"] and b["undo"]==64


def display(files):
    print("CPU ms: idle, input, active RAF, each view, move to all, release to all, paced views")
    for path in files:
        d=load(path)
        assert d["pass"]
        s=d["summary"]
        assert not any(s["geometryUploads"]) and s["buildsDuringDrag"]==0
        if "compositor" in d:
            row(path.parent.name,d["compositor"])
            continue
        for i,k in enumerate(("translation","rotation")):
            t=s[k]
            moves=sum(len(g["inputs"]) for g in d["gestures"] if g["handle"][0]=="tr"[i])
            assert moves>=300 or d["smoke"]
            times=[t[m] for m in ("inputMs","rafMs","mainFrameMs","topFrameMs","frontFrameMs",
                "moveToAllViewsMs","releaseToAcceptedViewsMs") if m in t]
            if "paced" in d: times+=d["paced"][i]["frameIntervals"]
            row(path.parent.name,k,moves,stats(b-a for a,b in zip(d["idle"],d["idle"][1:])),
                *(f"{v['median']:.1f}/{v['p95']:.1f}" for v in times))


assert __debug__
memory(sorted(root.glob("memory/*.json")))
paired(sorted(root.glob("balanced/*/results.json*")))
display(sorted(root.glob("display/*/gestures.json*")))
if (root/"scale.json").exists():
    for r in load(root/"scale.json"):
        row(r["name"], stats(r["ms"]),r["triangles"],r["ui"],r["worker"],r["resident"],r["uploads"])
