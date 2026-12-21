"""Recheck M5 observations. Standard library only, no browser or network."""
from collections import defaultdict
import json
import math
from pathlib import Path
from statistics import median
import sys

if not __debug__:
    raise SystemExit("Require assertions")
root = Path(sys.argv[1] if len(sys.argv)>1 else "docs/m5/evidence")

def read(name, folder=root):
    return json.loads((folder/(name+".json")).read_text())

def group(rows):
    out = defaultdict(list)
    for r in rows:
        out[r["action"]].append(r)
    return out

def stats(rows,key="ms"):
    seq=sorted(r[key] for r in rows)
    assert len(seq)>=20 and all(math.isfinite(x) and x>=0 for x in seq)
    return f"{median(seq):.2f}/{seq[math.ceil(.95*len(seq))-1]:.2f}"

geometry=read("geometry")
for engine in ["native","worker"]:
    result=geometry[engine]
    assert len(result["bounds"])==5 and result["slicer_manifold"]==4
    assert len(result["seat_mm"])==4 and all(0<=d<=.001 for d in result["seat_mm"])
    gaps=sorted(result["bin_gaps_mm"])
    assert len(gaps)==6 and all(abs(x-y)<=.001 for x,y in zip(gaps,[.5]*5+[42.5]))
    assert abs(result["print_row_mm"]-354)<=.1
    for test in ["S_plate","S_bin","stack","S_stack"]:
        distance,volume,wrong=result["fit"][test]
        assert 0<=distance<=.001 and 0<=volume<=.001 and wrong>.001
    assert result["fit"]["oversized_mm3"]>.001
    for bed in result["bed"].values():
        assert bed[:3]==[0]*3 and max(bed)<=256
for part,v in geometry["native"]["volumes"].items():
    assert v>0 and abs(geometry["worker"]["volumes"][part]-v)<.001
assert geometry["native"]["bounds"]==geometry["worker"]["bounds"]
print("Geometry:",geometry["native"]["fit"])
def actions(name, required):
    rows=read(name)
    assert required<=set(group(rows))
    assert all(not row.get("violations") for row in rows)

actions("grid-tour",{"drag","offset drag","turn double","copy turned","undo","shared divider",
                     "fork","snapshot","plate snapshot","local edit","bundle","export"})
actions("rollback/grid-rollback",{"change","old edit","new model","back to rack"})
actions("grid-sample" if len(sys.argv)==1 else "sample/grid-sample",
        {"divided copy","Four pockets","Drawer plate","restart layout"})
if len(sys.argv)==1:
    actions("grid-third",{"create","fork"})
    assert read("project/restart")["remaining"]==0
    files=read("payload")
    for path,before in files["base"].items():
        after=files["candidate"][path]
        assert before["sha256"]!=after["sha256"]
        print(path,"raw / gzip byte deltas",*(after[k]-before[k] for k in ("raw","gzip9")))

def grid_soak(folder):
    rows=read("grid-soak",folder)
    assert [r["i"] for r in rows]==list(range(100,1001,100))
    start=rows[1]
    for r in rows[1:]:
        assert r["undo"]==r["marks"]==0 and r["frames"]==1
        assert r["uploads"]==start["uploads"] and r["resident"]==start["resident"]
        assert r["dom"]==start["dom"]
        assert r["entries"]==start["entries"] and r["worker"]==start["worker"]
        assert abs(r["live"]-start["live"])<=65536 and abs(r["blocks"]-start["blocks"])<=256
        assert abs(r["stored"]-start["stored"])<64
    print("200 → 1,000", {k:rows[-1][k]-start[k] for k in ("live","blocks","heap","stored","db","worker")})

def grid_timings(folder):
    grid=group(read("grid-bench",folder))
    assert {"preview","layout","move","rotate","height","divider","undo","fork","export"}<=grid.keys()
    display=read("display",folder)
    assert display==read("display")
    print(display["adapter"])
    print("median/p95 ms · total, dispatch, worker, solid, mesh, upload, submit; counts · hits, misses, builds, uploads")
    for name,cases in grid.items():
        print(name,len(cases),stats(cases),end=" ")
        if "worker" in cases[0]:
            print(*(stats(cases,k) for k in ["dispatch","worker","solid","mesh","upload","submit","hits","misses","builds","uploads"]),end="")
            assert all(not c["violations"] for c in cases)
        if name in ("preview","move","rotate","undo","fork","return"):
            assert all(c["uploads"]+c["builds"]+c.get("misses",0)==0 for c in cases)
        if name in ("height","divider"):
            assert all((c["hits"],c["misses"],c["builds"],c["uploads"])==(3,1,1,5) for c in cases)
        print()

def controls(folder,file):
    a,b=(read(f"{version}/{file}",folder) for version in ("base","candidate"))
    for k in ["cpu","browser","display","args"]:
        assert a[k]==b[k],(k,a[k],b[k])
    print(file,a["cpu"],a["browser"],a["display"]["pixels"])
    if file=="timings":
        assert b["display"]==read("display",folder)
        for size in ("small","heavy"):
            for key in a[size][0]:
                print(size,key,stats(a[size],key),stats(b[size],key))
    else:
        assert a["finished"] and b["finished"]
        before,after=group(a["samples"]),group(b["samples"])
        assert before.keys()==after.keys()
        for event,cases in before.items():
            print(event,stats(cases),stats(after[event]))

for folder in [root,root/"repeat"] if len(sys.argv)==1 else [root]:
    print("Samples:",folder)
    grid_soak(folder)
    grid_timings(folder)
    controls(folder,"timings")
    controls(folder,"bench")

if len(sys.argv)==1:
    print("Final grid")
    grid_soak(root/"final")
    grid_timings(root/"final")
