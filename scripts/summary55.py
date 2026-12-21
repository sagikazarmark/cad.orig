"""Recheck compact results offline. No generation or vendor applications."""
from pathlib import Path
import csv
import json
import math
import statistics
import sys

root=Path(sys.argv[1]) if len(sys.argv)>1 else Path("docs/m5.5/evidence")
if not __debug__:
    raise SystemExit("Require assertions")
def read(name): return json.loads((root/name).read_text())

geometry=read("geometry.json")
assert geometry["browser_parity"] and geometry["lib3mf"]==[2,5,0]
assert geometry["legacy_row_mm"]==354 and geometry["prusa_info"].startswith("PrusaSlicer")
assert len(geometry["a1"])==len(geometry["edited"])==5
assert list(map(len,geometry["small"]))==[3,2]
assert geometry["a1"][3]["volume"]==geometry["a1"][4]["volume"]
for key in ("a1","edited"):
    assert all(abs(obj["lo"][2])<1e-6 and obj["volume"]>0 for obj in geometry[key])
    assert sum(obj["triangles"] for obj in geometry[key])==30268
print("Archived Core checks: five seated objects before/after, two smaller plates")
for path in ("native.json","browser/bench.json"):
    samples=read(path)
    assert len(samples)>=20
    if path.startswith("browser"):
        assert {"turn","drag","drop","switch","validate","plan","export","worker","zip","reopen"}<=samples[0].keys()
    print(path,len(samples),"median / p95 ms")
    for key in samples[0]:
        values=sorted(x[key] for x in samples)
        assert all(math.isfinite(v) and v>=0 for v in values)
        print(f"{key:18s} {statistics.median(values):.5f} / {values[math.ceil(.95*len(values))-1]:.5f}")
soak=read("browser/soak.json")
assert [x["i"] for x in soak]==list(range(100,1001,100))
for key in ("frames","uploads","worker","entries","resident","records","stored","previous"):
    assert len({x[key] for x in soak})==1,key
assert all(x["revision"]==1+2*x["i"]//100 and x["records"]==1 for x in soak)
for x in soak[1:]:
    assert abs(x["live"]-soak[1]["live"])<=65536 and abs(x["blocks"]-soak[1]["blocks"])<=256
    assert x["dom"]==soak[1]["dom"]
print("200 → 1,000 actions")
for key in ("live","blocks","heap","db","dom"):
    print(key,soak[1][key],soak[-1][key])
if (root/"payload.json").exists():
    for name,p in read("payload.json").items():
        print(name,"raw/gzip change",*[p["after"][i]-p["before"][i] for i in [0,1]])
if (root/"packing.tsv").exists():
    table=list(csv.DictReader((root/"packing.tsv").open(),delimiter="\t"))
    assert len(table)==68
    for r in table:
        if r["case"]=="duplicates":assert r["plates"]=="duplicate_rejected"
        elif r["case"] in ("ps1","coupon","rotate","exact"):assert r["plates"]=="1" and r["missing"]=="[]"
        elif r["case"] in ("height","locked","over","rail420"):assert r["missing"]=="[0]"
        elif r["case"]=="two":assert r["plates"]=="2"
    print("Packing: 17 cases × 4 strategies")
