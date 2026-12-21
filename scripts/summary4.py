"""Offline assertions; no CAD, browser, network or optional Python packages."""
import json
import math
from pathlib import Path
from statistics import median
import sys

root = Path(sys.argv[1] if len(sys.argv)>1 else "docs/m4/evidence")

def read(name):
    return json.loads((root/(name+".json")).read_text())

def quantiles(rows,key):
    seq=sorted(r[key] for r in rows)
    assert all(math.isfinite(x) and x >= 0 for x in seq)
    return f"{median(seq):.2f}/{seq[math.ceil(.95*len(seq))-1]:.2f}"

assert __debug__, "enable Python assertions"
geometry=read("geometry")
for case,count in zip(["default","swapped","fit","coupon","fork","scale"],[5,5,5,4,5,21]):
    assert geometry[case]["solids"]==count and geometry[case]["units"]=="mm"
assert geometry["fit"]["volume_mm3"]==geometry["fork"]["volume_mm3"]
assert [(b[0],b[3]) for b in geometry["boundary_decks_mm"]]==[(.5,14.5),(205.5,219.5),(405.5,419.5)]
assert geometry["slicer_manifold"]==4
prev=-5
for part, (x,y,z,X,Y,Z) in geometry["coupon"]["bed"]:
    assert x>=prev+5 and y>=0 and z==0 and max(X,Y,Z)<=256
    prev=X
print("Geometry: six pairs; coupon bounds",geometry["coupon"]["bed"])
worker=read("worker")
assert worker["same"] and worker["warm"]["solid_builds"]==0 and worker["warm"]["mesh_hits"]==8
assert worker["oversize"]=="error" and len(worker["invalid"])==5 and worker["reference"]=="assembly.reference"
pairs=read("interference")["pairs"]
assert len(pairs)==36 and not any(p["status"]=="overlap" for p in pairs)
print("Default contacts",sum(p["status"]=="contact" for p in pairs),
      "unresolved",sum(p["status"]=="unknown" for p in pairs))
tour=read("tour")
assert tour["finished"] and {"fit","fork move","reopen","open fork","recover","32 occurrences","narrow keyboard"} <= {r["action"] for r in tour["samples"]}
soak=read("soak")
assert soak["finished"] and [s["i"] for s in soak["samples"]]==list(range(100,1001,100))
start=soak["samples"][1]
for s in soak["samples"][1:]:
    assert s["undo"]==64 and s["redo"]==0 and s["measures"]+s["marks"]==0
    assert abs(s["live"]-start["live"])<=65536 and abs(s["blocks"]-start["blocks"])<=256
    assert s["geometry"]==start["geometry"]
print("200→1000: live bytes, blocks, UI and worker capacities, DOM nodes")
for s in soak["samples"][1:]:
    print(s["i"],s["live"],s["blocks"],s["ui"],s["worker"],s["dom"]["nodes"])
for mode in ["plain","synthetic","fill"]:
    control=[s for s in read("cancel") if s["mode"]==mode]
    assert [s["i"] for s in control]==list(range(0,1301,100))
    nodes=[s["nodes"] for s in control]
    assert max(nodes[-4:])-min(nodes[-4:])<=16,mode
    print(mode,"DOM nodes:",nodes)
bench=read("bench")
assert bench["finished"]
print(bench["browser"],bench["display"]["backend"])
print("n · total, dispatch, worker, solid, mesh (median/p95 ms) · builds, hits, misses, uploads")
for action in ["load","draft","move","swap","fit","frame","return","fork","STEP",
               "fork move","recover","add","width","device","remove","coupon","coupon ZIP","field"]:
    rows=[r for r in bench["samples"] if r["action"]==action]
    assert len(rows)==20
    if action in ("move","swap","fork","fork move","recover"):
        assert all(r["builds"]+r["misses"]+r["uploads"]==0 and r["hits"]==8 for r in rows)
    print(action,len(rows),*(quantiles(rows,k) for k in ("ms","dispatch","worker","solid","mesh") if k in rows[0]),
          *(sorted(set(r[k] for r in rows)) for k in ("builds","hits","misses","uploads") if k in rows[0]))
