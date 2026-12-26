"""Revalidate paired samples and print nearest-rank tables. Standard library only."""
from math import ceil
from pathlib import Path
from statistics import median
import gzip
import json
import sys

root = Path(sys.argv[1] if len(sys.argv)>1 else "docs/m3.5/evidence")
archive = root.resolve()==Path("docs/m3.5/evidence").resolve()


def load(path):
    with (gzip.open(path, "rt") if path.suffix==".gz" else path.open()) as f:
        return json.load(f)


def p95(seq):
    v=sorted(seq)
    return v[ceil(.95*len(v))-1]


def stats(seq):
    v = list(seq)
    return f"{median(v):.2f}/{p95(v):.2f}"


def row(*args):
    print("| " + " | ".join(map(str,args)) + " |")


def paired(reps):
    print("Release ms, median/p95: total solid mesh transfer decode submit; >1s; worst; shared/cached; ≤1000 ms")
    outputs = {}
    by_label = {}
    pools = {}
    starts = []
    for path in reps:
        run = load(path)
        assert run["pass"] and run["n"] in [1,20]
        label = path.parent.name.split("-")[0]
        starts.append((run["date"],label,run["seed"]))
        assert path.parent.name == f'{label}-{run["seed"]}'
        assert by_label.setdefault(label,run["payload"])==run["payload"]
        if archive:
            hashes = root/"gate/assets.sha256" if label=="candidate" else Path("docs/m3/evidence/tests/assets.sha256")
            expected = {path.removeprefix("dist/"):digest for digest,path in
                        (line.split() for line in hashes.read_text().splitlines()) if path.startswith(("dist/cad/","dist/studio/"))}
            assert {k:v["sha256"] for k,v in run["payload"].items()}==expected
        assert all(not s["errors"] for s in run["startups"])
        edits = run["edits"]
        keys = [(e["path"],e["configuration"],e["instances"],e["volumes"],e["frame"]["triangles"],e["cache"]) for e in edits]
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
            pools.setdefault((label,key),[]).extend(data)
            row(path.parent.name,key,len(data),*(stats(e[k] for e in data) for k in ("ms","solid","mesh","transfer","decode")),
                stats(e["frame"]["submitMs"] for e in data),sum(e["ms"]>1000 for e in data),
                round(max(e["ms"] for e in data),2),*(stats(e["ms"] for e in group(k)) for k in ("shared","cached")),
                "smoke" if run["n"]==1 else ("pass" if p95(e["ms"] for e in data)<=1000 else "miss"))
        gap=lambda key:sorted(e["configuration"]["parameters"]["side_clearance"] for e in group(key))
        assert gap("nuc7 → nuc8")==gap("nuc8 → nuc7")
        assert len(set(gap("nuc7 → nuc8")))==len(data)
    if reps:
        assert len(outputs)*2==len(reps)
        assert {k for k in by_label}=={"base","candidate"}
        def ui_wasm(payload):
            app = "customizer" if "customizer/customizer_bg.wasm" in payload else "studio"
            return payload[f"{app}/{app}_bg.wasm"]
        assert ui_wasm(by_label["base"])!=ui_wasm(by_label["candidate"])
        if run["n"]==20:
            assert set(outputs)=={0,1,2}
            assert [(label,seed) for _,label,seed in sorted(starts)]==[
                ("base",0),("candidate",0),("candidate",1),("base",1),("base",2),("candidate",2)]
        print("Pooled by direction: n, total, >1s, dispatch delay, validation, solid, mesh, packet, encode, transfer, decode, upload, submit, receipt to submit")
        for (label,key),data in pools.items():
            row(label,key,len(data),stats(e["ms"] for e in data),sum(e["ms"]>1000 for e in data),
                stats(e["start"]-e["input"] for e in data),
                *(stats(e[k] for e in data) for k in ("validation","solid","mesh","packet","encoding","transfer","decode")),
                *(stats(e["frame"][k] for e in data) for k in ("uploadMs","submitMs")),
                stats(e["frame"]["submitted"]-e["received"] for e in data))
        for label,payload in by_label.items():
            bay=pools[label,"nuc7 → nuc8"]+pools[label,"nuc8 → nuc7"]
            row(label,"all one-bay",len(bay),stats(e["ms"] for e in bay),
                "solid %",stats(100*e["solid"]/e["ms"] for e in bay))
            row(label,"delivered raw / gzip9",*(sum(asset[k] for asset in payload.values()) for k in ("bytes","gzip9")))
        for key in ("nuc7 → nuc8","nuc8 → nuc7"):
            deltas=[b["ms"]-a["ms"] for a,b in zip(pools["base",key],pools["candidate",key],strict=True)]
            row(key,"paired candidate minus base",stats(deltas),"faster",sum(delta<0 for delta in deltas))
    return by_label


def memory(files):
    print("UI live change per 100 commits, blocks/100; final live, UI capacity, worker, heap, history, cancel delta, fresh live")
    for path in files:
        d=load(path)
        assert d["pass"]
        cycles=[s for s in d["samples"] if s["phase"]=="cycle"]
        assert cycles[-1]["commits"]==d["steps"]
        a=next((s for s in cycles if s["commits"]==200),cycles[0])
        b=cycles[-1]
        cancel,fresh=d["samples"][-2:]
        assert all(s["total"]["geometry"]==a["total"]["geometry"] for s in cycles+[cancel])
        assert fresh["undo"]==fresh["redo"]==fresh["historyBytes"]==0
        if "replacements" in d:
            samples=d["replacements"]
            assert samples[-1]["round"]>=100
            assert all(s["historyBytes"]==s["undo"]==s["redo"]==0 for s in samples)
            if path.stem.startswith("after-"):
                assert all(s["marks"]==s["measures"]==0 and abs(s["live"]-samples[0]["live"])<=65536
                           and abs(s["count"]-samples[0]["count"])<=256 for s in samples)
            row(path.stem, f'{samples[-1]["round"]} replacement cycles', samples[-1]["live"]-samples[0]["live"],
                samples[-1]["count"]-samples[0]["count"])
            continue
        n=(b["commits"]-a["commits"])/100
        if n<=0 or b["commits"]<200: continue
        row(path.stem,round((b["live"]-a["live"])/n,1),round((b["count"]-a["count"])/n,1),
            *(b[k] for k in ("live","ui","worker","heap","historyBytes")),cancel["live"]-b["live"],fresh["live"])
        if path.stem.startswith("after-") and b["commits"]>=200:
            for s in d["samples"]:
                assert s["marks"]==s["measures"]==0
                if s["commits"]<200 or s["phase"]=="fresh":
                    continue
                assert abs(s["live"]-a["live"])<=65536 and abs(s["count"]-a["count"])<=256
                assert s["historyBytes"]==s["currentSource"] and s["undo"]==64


def historical(files,assets):
    pairs=[]
    print("Historical: 7→8, 8→7, shared, cached, STEP, pooled one bay, >1s, cold, warm, selection")
    for path in files:
        d=load(path)
        assert d["pass"] and len(d["edits"])==283 and len(d["exports"])==40 and len(d["startups"])==20
        assert len(d["selections"])==20 and all(not s["errors"] for s in d["startups"])
        if assets:
            assert d["payload"] in assets.values()
            if archive:
                assert d["payload"]==assets[path.name.split(".")[0]]
        pairs.append(([(e["path"],e["configuration"],e["instances"],e["volumes"],e["frame"]["triangles"],e["cache"])
                       for e in d["edits"]],[e["bytes"] for e in d["exports"]]))
        bay=[e["ms"] for e in d["edits"] if "→" in e["path"]]
        row(path.name,*(stats(e["ms"] for e in d["edits"] if e["path"]==k)
                        for k in ("nuc7 → nuc8","nuc8 → nuc7","shared clearance","return to A")),
            stats(e["clickMs"] for e in d["exports"]),stats(bay),sum(ms>1000 for ms in bay),
            *(stats(s[k]["ms"] for s in d["startups"]) for k in ("cold","warm")),
            stats(s["ms"] for s in d["selections"]))
    if files:
        assert len(pairs)==2 and pairs[0]==pairs[1]


def display(files):
    print("CPU ms: matched/moves, idle, input, active RAF, each view, move to all, release to all, paced input and views; ≤33 ms")
    for path in files:
        d=load(path)
        assert d["pass"]
        s=d["summary"]
        assert not any(s["geometryUploads"]) and s["buildsDuringDrag"]==s["solidBuilds"]==0
        assert not d["errors"] and s["maxDriftMm"]<1e-8 and s["maxDriftBasisError"]<1e-10
        assert len(d["initial"]) in (1,3)
        if "compositor" in d:
            ts=d.get("presentationUs",[])
            assert ts==sorted(ts) and (not ts or ts[0]==0)
            row(path.parent.name,d["compositor"],"trace gaps ms",
                stats((b-a)/1000 for a,b in zip(ts,ts[1:])) if len(ts)>1 else "unavailable")
            continue
        for i,k in enumerate(("translation","rotation")):
            t=s[k]
            gestures=[g for g in d["gestures"] if g["handle"][0]=="tr"[i]]
            moves=sum(len(g["inputs"]) for g in gestures)
            assert moves>=300 or d["smoke"]
            assert len(gestures)==t["builds"]==t["gestures"]
            def intervals(seq):
                return [b-a for a,b in zip(seq,seq[1:])]
            def per_drag(key):
                return [x for g in gestures for x in intervals(key(g))]
            times=[per_drag(lambda g:[m["at"] for m in g["inputs"]]),per_drag(lambda g:g["raf"])]
            for j in range(len(d["initial"])):
                times.append(per_drag(lambda g:[f["submitted"] for f in g["views"][j]]))
            within_target=all(p95(view)<=33 for view in times[2:])
            latency=[]
            for g in gestures:
                assert g["cache"]["solid_hits"]==g["cache"]["mesh_hits"]==3
                assert g["cache"]["solid_misses"]==g["cache"]["mesh_misses"]==0
                assert not g["build"]["held"] and g["build"]["at"]>=g["pointerup"]
                matched=[]
                for idx,m in enumerate(g["inputs"]):
                    submitted=[next((f["submitted"] for f in view if f["input"]==idx),None) for view in g["views"]]
                    if None not in submitted:
                        matched.append(max(submitted)-m["at"])
                assert matched==g["latencies"]
                latency.extend(matched)
            times += [latency,[g["commitMs"] for g in gestures]]
            assert stats(times[-1])==f"{t['releaseToAcceptedViewsMs']['median']:.2f}/{t['releaseToAcceptedViewsMs']['p95']:.2f}"
            if "paced" in d:
                times.append(intervals([m["at"] for m in d["paced"][i]["inputs"]]))
                times += [intervals([f["submitted"] for f in frames]) for frames in d["paced"][i]["views"]]
            row(path.parent.name,k,f"{len(latency)}/{moves}",stats(b-a for a,b in zip(d["idle"],d["idle"][1:])),
                *(stats(v) for v in times),"smoke" if d["smoke"] else ("pass" if within_target else "miss"))


assert __debug__
assert root.is_dir(), root
if archive:
    for sub in ("balanced","historical","display","memory","gate"):
        assert (root/sub).is_dir(),sub
    for name in ("attached","embedded","plain","5000"):
        for label in ("before","after"):
            assert load(root/f"memory/{label}-{name}.json")["steps"]>=(5000 if name=="5000" else 1000)
    assert load(root/"memory/after-replacement.json")["pass"]
    assert load(root/"memory/after-replacement-500.json")["replacements"][-1]["round"]==500
    assert len(list(root.glob("balanced/*/results.json.gz")))==6
    assert len(list(root.glob("historical/*.json.gz")))==2
    for mode in ("virtual-gpu","virtual-gl","software-gpu","headless-gl"):
        for run in ("0","1","trace"):
            d=load(root/f"display/{mode}-{run}/gestures.json.gz")
            assert d["smoke"]==(run=="trace") and len(d["initial"])==(1 if run=="1" else 3)
            assert d["device"]["backend"].startswith("WebGPU" if mode.endswith("gpu") else "WebGL2")
    assert load(root/"reference/results.json")["pass"] and load(root/"tour/assembly.json")["pass"]
    gate=root/"gate"
    assert load(gate/"m3-browser/assembly.json")["pass"] and load(gate/"reference3/results.json")["pass"]
    assert all(t["pass"] for t in load(gate/"test05/browser.json"))
    assert load(gate/"gestures3/gestures.json.gz")["pass"] and load(gate/"gestures3/summary.json")["gestures"]==120
    for engine in ("firefox","webkit"):
        report=load(gate/f"compat1/compat-{engine}.json")
        assert not report.get("error") and not any(report[k].get("error") for k in ("enclosure","nuc-rackmount"))
        assert "48.000 mm" in report["assembly"]["measurement"]
    edited=load(gate/"assembly-reports/edited.json")
    assert edited["parity"]=="pass" and len(edited["bundles"])==2
    assert all(max(job["joint_gap_mm"].values())<1e-8 and job["half_turn_rejected"]==["base"]
               for job in edited["bundles"])
    audit=load(root/"audit.json")
    assert audit["unknown"]["status"]=="unknown" and audit["separation"]["status"]=="separation"
    assert audit["wedge"]["pairs"][0]["status"]=="contact"
    assert any(p["status"]=="overlap" and p["volume_mm3"]>65 for p in audit["drilled"]["pairs"])
    for producer in ("native","worker"):
        assert audit[producer]["axes"]["bore"]["bottom_mm"]==[47,-6,14]
        assert len(audit[producer]["print_copies"])==3
    assert (root/"scale.json").is_file()
memory(sorted(root.glob("memory/*.json")))
payloads=paired(sorted(root.glob("balanced/*/results.json*")))
historical(sorted(root.glob("historical/*.json*")),payloads)
display(sorted(root.glob("display/*/gestures.json*")))
if (root/"scale.json").exists():
    rows=load(root/"scale.json")
    assert [r["name"] for r in rows]==["chain-3","chain-16","wide-16","chain-32","wide-32"]
    for r in rows:
        assert len(r["moveMs"])==len(r["ms"])==20 and r["uploads"]==rows[0]["uploads"]
        row(r["name"], stats(r["moveMs"]),stats(r["ms"]),r["triangles"],r["ui"],r["worker"],r["resident"],r["uploads"],r["instanceWrites"])
