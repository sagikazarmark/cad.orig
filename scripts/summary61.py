"""Offline evidence: only stdlib, no CAD installation or profile."""
from pathlib import Path
from statistics import median
from math import ceil
import json, sys

assert __debug__
base=Path(sys.argv[1])
def load(name):return json.loads((base/(name+".json")).read_text())
def stats(xs):
    p=sorted(xs)[ceil(.95*len(xs))-1]
    return f"{median(xs):.3f}/{p:.3f}"

report=load("geometry")
limits=load("limits")
assert len(limits)==16 and limits["duplicate"]=="doc.duplicate" and limits["array"]=="budget.array"
traces=load("replay")
assert [c["work"]["kernel_calls"] for c in traces["plate.edits"]]==[19,19,9,19,0,0,0,0]
assert report["native"].keys()==report["worker"].keys() and len(report["native"])==24
assert abs(traces["ring.edits"][0]["build"]["Ok"]-report["native"]["bigger"]["expected"])<.001
assert report["negative_controls_per_target"]==6 and report["planned_transform"]==[128,128,0]
worker=load("worker")
assert len(load("errors"))==26
assert {k:v["code"] for k,v in load("diagnostics").items() if not v["warning"]}==load("errors")
assert {r["name"]:r["error"] for r in worker["cases"] if "error" in r}==load("errors")
assert len(worker["cases"])==24+len(load("errors"))
valid={r["name"]:r for r in worker["cases"] if "error" not in r}
assert valid.keys()==report["worker"].keys()
for name,row in valid.items():
    assert row["scene"]>0 and abs(row["volume"]-report["worker"][name]["expected"])<.001
assert worker["fresh"]["volume"]==worker["first"]["volume"]==valid["plate"]["volume"]
assert worker["recovered"]["volume"]==valid["common"]["volume"]
pose,=load("placement")["copies"]
assert pose["included"] and pose["plate"]==1 and pose["matrix"][9:]==report["planned_transform"]
for target in ["native","worker"]:
    data=load(target)
    samples=data["samples"]
    assert [r["name"] for r in samples]==["plate","wide","diameter","suppressed","restored",
        "wider","walls","larger","moved","long","disjoint","common"]*(40 if target=="native" else 20)
    exact=report[target]
    print(target,"solids",len(exact),"warm",len(samples),"cold ms",round(data["cold"],3),"first job",round(data["first"]["elapsed"],3))
    for row in exact.values():
        assert abs(row["volume_mm3"]-row["expected"])<.001
        assert all(abs(row[k]/row["expected"]-1)<.002 for k in ("stl","core"))
    print("worst relative mesh error",max(abs(r[k]/r["expected"]-1) for r in exact.values() for k in ("stl","core")))
    print("name n bytes scene validation solid mesh packet encode elapsed (median/p95 ms)")
    for name in dict.fromkeys(r["name"] for r in samples):
        rows=[r for r in samples if r["name"]==name]
        assert len(rows)>=20
        if name=="disjoint":
            assert all(r["error"]=="build.empty" for r in rows)
            print(name,len(rows),"rejection",stats([r["elapsed"] for r in rows]))
            continue
        assert all(abs(r["volume"]-exact[name]["expected"])<.001 for r in rows)
        print(name,len(rows),rows[0]["input"],rows[0]["scene"],
              *(stats([r[k] for r in rows]) for k in ("validation","solid","mesh","packet","encoding","elapsed")))
    metric="rss_kib" if target=="native" else "capacity"
    print("end of cycle",metric,[r[metric] for r in samples if r["name"]=="common"])
