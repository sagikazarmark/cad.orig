"""Offline evidence checks. No GUI, vendor files, browser profile or native build."""
import csv
import json
from hashlib import sha256
from pathlib import Path
from statistics import median
from endurance55 import verify

if not __debug__:
    raise SystemExit("Require assertions")
root=Path("docs/m5-followups/evidence")
def read(name):return json.loads((root/(name+".json")).read_text())

hashes={v for v,_ in (r.split() for r in Path("docs/m5.5/evidence/SHA256SUMS").read_text().splitlines())}
members={name:h for h,name in (r.split() for r in (root/"members.sha256").read_text().splitlines())}
assert len(members)==22 and hashes<=set(members.values())
assert members["comparison/single-A.3mf"]==members["comparison/single-B.3mf"]
assert members["README.md"]==sha256((root.parent/"handoff.md").read_bytes()).hexdigest()
assert members["comparison/card.md"]==sha256((root.parent/"card.md").read_bytes()).hexdigest()
kit=read("digital")
assert sha256(json.dumps(kit,indent=2).encode()).hexdigest()==members["comparison/digital.json"]
assert kit["plate"]["size_mm"]==[42,42,6.25] and kit["bin"]["size_mm"]==[41.5,41.5,24.8]
assert kit["seated_overlap_mm3"]<.001 and kit["fit"]["oversized_mm3"]>.001
for test in ("S_plate","S_bin","stack","S_stack"):
    gap,volume,offset=kit["fit"][test]
    assert 0<=gap<=.001 and 0<=volume<=.001 and offset>.001
for file in ("baseline","bench","native"):
    trials=read(file)
    assert len(trials)==20
    print(file,[(k,round(median(r[k] for r in trials),3),round(sorted(r[k] for r in trials)[18],3)) for k in trials[0]])
geometry=read("geometry")
assert geometry["browser_parity"] and geometry["lib3mf"]==[2,5,0]
assert geometry["legacy_row_mm"]==354 and list(map(len,geometry["small"]))==[3,2]
for group in [geometry["a1"],geometry["edited"],*geometry["small"]]:
    assert all(abs(obj["lo"][2])<1e-6 and obj["volume"]>0 for obj in group)
previous_payload=json.loads(Path("docs/m5.5/evidence/payload.json").read_text())
for name,pair in read("payload").items():
    assert pair["before"]==previous_payload[name]["after"]
    print(name,"raw/gzip change",*[pair["after"][i]-pair["before"][i] for i in [0,1]])
short=read("soak")
assert [r["i"] for r in short]==list(range(100,1001,100))
assert all(r["revision"]==1+2*r["i"]//100 and r["records"]==1 for r in short)
risk=read("risk-report")
assert risk["hazard"]["status"]==risk["mixed"]["status"]=="import_risk"
assert risk["hazard"]["plates"][0]["violations"][0]["copies"]==[1]
assert risk["safe_selected"]["status"]=="no_risk_detected"
assert risk["invalid_source"]["status"]=="invalid_source"
cross=(root/"cross.txt").read_text()
assert cross.count("restart, 3MF, stale refusal passed")==2
assert "Firefox " in cross and "WebKit " in cross
for app in ("bambu","orca"):
    report=read(app)
    assert sha256(json.dumps(report,indent=2).encode()).hexdigest()==members[f"results/{app}.json"]
    assert report["custom"]["bed_mm"]==[150,150,256]
    assert len(report["cases"])==7
    for case,row in report["cases"].items():
        assert row["input_sha256"] in hashes
        assert row["cli"]["shift_mm"]==[0,0,0]
        for route in ("open","add"):
            gui=row[route]
            assert gui["max_error_mm"]<.001
            if case in ("a1","edited"):
                assert gui["names"]==[f"part-{n:03}" for n in range(1,6)]
                assert gui["shift_mm"]==[0,-5.246 if case=="edited" else 0,0]
            if case.startswith("small"):
                assert gui["shift_mm"]==[53,53,0]
                gui=report["custom"][case][route]
                assert gui["shift_mm"]==[0,0,0]
            if case in ("a1","edited","small1","small2"):
                assert gui["shift_mm"][:2]==row["matching_bed_prediction_mm"]
            if case=="edited":
                assert -24<row["drag_part_004"]["shift_mm"][0]<-10
                assert row["drag_part_004"]["max_error_mm"]<.001
            if case in ("shared","distinct","baked") or case=="edited" and route=="open":
                scale=gui["scale"]
                target=4 if case=="edited" else 3 if route=="open" else 2
                assert scale["independent"] and scale["target_item"]==target
                assert len(scale["objects"])==len(row["triangles"])
                for i,obj in enumerate(scale["objects"],1):
                    assert obj["max_error_mm"]<.001
                    for a,b in zip(obj["before_mm"],obj["after_mm"],strict=True):
                        assert abs(b-a*(1.1 if i==target else 1))<.001
                    if i!=target:assert max(map(abs,obj["lower_delta_mm"]))<.001
    print(report["version"],"saved-project controls passed")

rows=list(csv.DictReader((root/"packing.tsv").open(),delimiter="\t"))
transcript=(root/"placements.tsv").read_bytes()
assert sha256(transcript).hexdigest()=="9f2ef0c05c41a1de54eb96be1a3305f2005fc6e189e1d3eacd8f4e06cb6b751a"
assert [line for line in transcript.decode().splitlines() if not line.startswith("pose")]==[
    "\t".join(line.split("\t")[:8]) for line in (root/"packing.tsv").read_text().splitlines()[1:]]
assert len(rows)==49
assert rows[1]["bounds_mm"]=="176.5x130.5"
for row in rows:
    if row["method"]=="rejected":
        assert row["name"]=="duplicates"
    elif row["method"]=="edge":
        base=row
    else:
        assert row["case"]==base["case"] and row["missing"]==base["missing"]
        assert int(row["plates"])<=int(base["plates"])
        if row["plates"]==base["plates"]:assert float(row["area_mm2"])<=float(base["area_mm2"])
print("Packing: 17 original and 8 seeded cases")
verify(root)
snapshots=[r for r in read("heap") if "snapshot" in r]
assert [r["i"] for r in snapshots]==[500,5000,10000]
assert all(r["snapshot"]["watched"]==snapshots[0]["snapshot"]["watched"] for r in snapshots)
print("Heap / code bytes",[(r["heap"],r["snapshot"]["totals"]["code"][1]) for r in snapshots])
control=read("compaction")
assert any(b["db"]<a["db"] for a,b in zip(control,control[1:]) if b["phase"]=="settled")
rack=read("rack")
assert list(rack)==["1-m45","1-m5","1-current","2-current","2-m5","2-m45"]
previous=""
for run,row in rack.items():
    assert previous<row["started"]<row["finished"]
    previous=row["finished"]
    assert all(row[k]==rack["1-m45"][k] for k in ("cpu","browser","display"))
    assert row["swap hits"]==[8]*20 and row["swap misses"]==[0]*20
    assert row["coupon hits"]==[0]*20 and row["coupon misses"]==[4]*20
    assert row["swap uploads"]==row["swap builds"]==[0]*20
    assert row["coupon uploads"]==[20]*20 and row["coupon builds"]==[4]*20
    for action in ("swap","coupon"):
        for phase in ("dispatch","worker","solid","mesh"):
            values=row[action+" "+phase]
            assert len(values)==20 and min(values)>=0
    for name in ("swap ms","coupon ms","coupon ZIP ms","coupon ZIP export_worker"):
        a=row[name]
        assert len(a)==20 and min(a)>0
        print(run,name,round(median(a),3),sorted(a)[18])
