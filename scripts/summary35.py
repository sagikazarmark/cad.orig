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
    by_label = {}
    for path in reps:
        run = load(path)
        assert run["pass"] and run["n"] in [1,20]
        label = path.parent.name.split("-")[0]
        assert path.parent.name == f'{label}-{run["seed"]}'
        assert by_label.setdefault(label,run["payload"])==run["payload"]
        assert all(not s["errors"] for s in run["startups"])
        edits = run["edits"]
        keys = [(e["path"],e["configuration"],e["instances"],e["volumes"],e["frame"]["triangles"]) for e in edits]
        signature = [keys,run["host"],run["args"],run["noGpu"],run["headed"],
                     run["startups"][0]["browser"],run["startups"][0]["warm"]["adapter"]]
        assert outputs.setdefault(run["seed"],signature)==signature
        group=lambda key:[e for e in edits if e["path"]==key]
        for key,hits in [("shared",0),("cached",2),("nuc7 → nuc8",1),("nuc8 → nuc7",1)]:
            data=group(key)
            assert len(data)==(8 if run["n"]==1 else 20)*(2 if hits!=1 else 1)
            for e in data:
                c=e["cache"]
                assert c["solid_hits"]==c["mesh_hits"]==hits
                assert c["solid_builds"]==c["solid_misses"]==c["mesh_misses"]==2-hits
            if hits!=1:
                continue
            row(path.parent.name,key,len(data),*(stats(e[k] for e in data) for k in ("ms","solid","mesh","transfer","decode")),
                stats(e["frame"]["submitMs"] for e in data),sum(e["ms"]>1000 for e in data),
                round(max(e["ms"] for e in data),2),*(stats(e["ms"] for e in group(k)) for k in ("shared","cached")))
        gap=lambda key:sorted(e["configuration"]["parameters"]["side_clearance"] for e in group(key))
        assert gap("nuc7 → nuc8")==gap("nuc8 → nuc7")
    if reps:
        assert len(outputs)*2==len(reps)
        assert {k for k in by_label}=={"base","candidate"}
        assert by_label["base"]["studio/studio_bg.wasm"]!=by_label["candidate"]["studio/studio_bg.wasm"]
        if run["n"]==20:
            assert set(outputs)=={0,1,2}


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
        if "replacements" in d:
            samples=d["replacements"]
            assert samples[-1]["round"]==100
            assert all(s["historyBytes"]==s["undo"]==s["redo"]==0 for s in samples)
            row(path.stem, "100 replacement cycles", samples[-1]["live"]-samples[0]["live"],
                samples[-1]["count"]-samples[0]["count"])
            continue
        n=(b["commits"]-a["commits"])/100
        if n<=0: continue
        row(path.stem,round((b["live"]-a["live"])/n,1),round((b["count"]-a["count"])/n,1),
            *(b[k] for k in ("live","ui","worker","heap","historyBytes")),cancel["live"]-b["live"],fresh["live"])
        if path.stem.startswith("after-") and b["commits"]>=200:
            for s in d["samples"]:
                assert s["marks"]==s["measures"]==0
                if s["commits"]<200 or s["phase"]=="fresh":
                    continue
                assert abs(s["live"]-a["live"])<=65536 and abs(s["count"]-a["count"])<=256
                assert s["historyBytes"]==s["currentSource"] and s["undo"]==64


def historical(files):
    pairs=[]
    for path in files:
        d=load(path)
        assert d["pass"] and len(d["edits"])==283 and len(d["exports"])==40 and len(d["startups"])==20
        pairs.append([(e["configuration"],e["instances"],e["volumes"],e["frame"]["triangles"]) for e in d["edits"]])
        row(path.name,*(stats(e["ms"] for e in d["edits"] if e["path"]==k)
                        for k in ("nuc7 → nuc8","nuc8 → nuc7","shared clearance","return to A")),
            stats(e["clickMs"] for e in d["exports"]))
    if files:
        assert len(pairs)==2 and pairs[0]==pairs[1]


def display(files):
    print("CPU ms: idle, input, active RAF, each view, move to all, release to all, paced views")
    for path in files:
        d=load(path)
        assert d["pass"]
        s=d["summary"]
        assert not any(s["geometryUploads"]) and s["buildsDuringDrag"]==s["solidBuilds"]==0
        if "compositor" in d:
            row(path.parent.name,d["compositor"])
            continue
        for i,k in enumerate(("translation","rotation")):
            t=s[k]
            gestures=[g for g in d["gestures"] if g["handle"][0]=="tr"[i]]
            moves=sum(len(g["inputs"]) for g in gestures)
            assert moves>=300 or d["smoke"]
            def intervals(seq):
                return [b-a for a,b in zip(seq,seq[1:])]
            def per_drag(key):
                return [x for g in gestures for x in intervals(key(g))]
            times=[per_drag(lambda g:[m["at"] for m in g["inputs"]]),per_drag(lambda g:g["raf"])]
            for j in range(len(d["initial"])):
                times.append(per_drag(lambda g:[f["submitted"] for f in g["views"][j]]))
            times += [[x for g in gestures for x in g["latencies"]],[g["commitMs"] for g in gestures]]
            assert stats(times[-1])==f"{t['releaseToAcceptedViewsMs']['median']:.2f}/{t['releaseToAcceptedViewsMs']['p95']:.2f}"
            if "paced" in d:
                times += [intervals([f["submitted"] for f in frames]) for frames in d["paced"][i]["views"]]
            row(path.parent.name,k,moves,stats(b-a for a,b in zip(d["idle"],d["idle"][1:])),
                *(stats(v) for v in times))


assert __debug__
assert root.is_dir(), root
memory(sorted(root.glob("memory/*.json")))
paired(sorted(root.glob("balanced/*/results.json*")))
historical(sorted(root.glob("historical/*.json*")))
display(sorted(root.glob("display/*/gestures.json*")))
if (root/"scale.json").exists():
    for r in load(root/"scale.json"):
        row(r["name"], stats(r["moveMs"]),stats(r["ms"]),r["triangles"],r["ui"],r["worker"],r["resident"],r["uploads"])
