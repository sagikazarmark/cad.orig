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

if not __debug__:
    raise SystemExit("Enable Python assertions to check the M4 evidence.")
geometry=read("geometry")
for case,count in zip(["default","swapped","fit","coupon","fork","scale"],[5,5,5,4,5,21]):
    assert geometry[case]["solids"]==count and geometry[case]["units"]=="mm"
assert geometry["fit"]["volume_mm3"]==geometry["fork"]["volume_mm3"]
assert [(b[0],b[3]) for b in geometry["boundary_decks_mm"]]==[(.5,14.5),(205.5,219.5),(405.5,419.5)]
assert geometry["slicer_manifold"]==4
nominal=geometry["nominal_coupon"]
assert nominal["fit"]==[2.8,5.9,3.6] and nominal["private_fields_independent"]
assert set(nominal["members_bytes"])=={"plate.3mf","key.stl","slide.stl","head.stl","rail-gauge.stl"}
assert nominal["bed"]==geometry["coupon"]["bed"] and len(nominal["bed"])==4
print("Nominal prototype SHA-256:",nominal["sha256"])
prev=-5
for part, (x,y,z,X,Y,Z) in geometry["coupon"]["bed"]:
    assert x>=prev+5 and y>=0 and z==0 and max(X,Y,Z)<=256
    prev=X
print("Geometry: six pairs; coupon bounds",geometry["coupon"]["bed"])
worker=read("worker")
assert worker["same"] and worker["warm"]["solid_builds"]==0 and worker["warm"]["mesh_hits"]==8
assert worker["oversize"]=="error" and len(worker["invalid"])==5 and worker["reference"]=="assembly.reference"
pairs=read("interference")["pairs"]
assert len(pairs)==36 and sum(p["status"]=="contact" for p in pairs)==12
assert sum(p["status"]=="separation" for p in pairs)==24
print("Default contacts",sum(p["status"]=="contact" for p in pairs),
      "unresolved",sum(p["status"]=="unknown" for p in pairs))
tour=read("tour")
assert tour["finished"] and {"fit","fork move","reopen","open fork","recover","32 occurrences","narrow keyboard"} <= {r["action"] for r in tour["samples"]}
fit=read("fit")["parameters"]
fork=read("fork")["parameters"]
assert fit["frame"]=="Printed4U" and [(b["id"],b["slot"]) for b in fit["bays"]]==[("b",0),("a",6)]
assert len(fork["definitions"])==8 and len(fork["instances"])==9
occ={o["id"]:o for o in fork["instances"]}
assert occ["a-guide"]["translation"]==[35,0,0]
assert occ["a-deck"]["attachment"]["parent"]=="a-guide" and occ["a-device"]["attachment"]["parent"]=="a-deck"
def check_soak(name):
    soak=read(name)
    assert soak["finished"] and [s["i"] for s in soak["samples"]]==list(range(100,1001,100))
    start=soak["samples"][1]
    print(name,"200→1000: live bytes, blocks, UI and worker capacities, DOM nodes")
    for s in soak["samples"][1:]:
        assert s["undo"]==64 and s["redo"]==0 and s["measures"]+s["marks"]==0
        assert abs(s["live"]-start["live"])<=65536 and abs(s["blocks"]-start["blocks"])<=256
        assert s["geometry"]==start["geometry"]
        print(s["i"],s["live"],s["blocks"],s["ui"],s["worker"],s["dom"]["nodes"])
check_soak("soak")
if (root/"soak-repeat.json").exists():
    check_soak("soak-repeat")
for mode in ["plain","synthetic","fill"]:
    control=[s for s in read("cancel") if s["mode"]==mode]
    assert [s["i"] for s in control]==list(range(0,1301,100))
    nodes=[s["nodes"] for s in control]
    assert max(nodes[-4:])-min(nodes[-4:])<=16,mode
    print(mode,"DOM nodes:",nodes)
bench=read("bench")
assert bench["finished"]
assert len(bench["samples"])==360
print(bench["browser"],bench["display"]["backend"])
print("n · total, dispatch, worker, solid, mesh (median/p95 ms) · builds, hits, misses, uploads")
for action in ["load","draft","move","swap","fit","frame","return","fork","STEP",
               "fork move","recover","add","width","device","remove","coupon","coupon ZIP","field"]:
    rows=[r for r in bench["samples"] if r["action"]==action]
    assert len(rows)==20
    if action in ("move","swap","fork","fork move","recover"):
        assert all(r["builds"]+r["misses"]+r["uploads"]==0 and r["hits"]==8 for r in rows)
    if action in ("load","fit","frame","width","device","coupon"):
        expected={"load":8,"fit":4,"frame":2,"width":1,"device":1,"coupon":4}[action]
        assert all(r["builds"]==r["misses"]==expected for r in rows),action
    print(action,len(rows),*(quantiles(rows,k) for k in ("ms","dispatch","worker","solid","mesh") if k in rows[0]),
          *(sorted(set(r[k] for r in rows)) for k in ("builds","hits","misses","uploads") if k in rows[0]))
