"""Recompute the evidence tables without Cargo, OCCT, network or browser."""
from collections import defaultdict
from hashlib import sha256
import json
import math
from pathlib import Path
from statistics import median
import sys
from zipfile import ZipFile

if not __debug__:
    raise RuntimeError("Enable assertions")
root = Path(sys.argv[1])
if (root/"SHA256SUMS").exists():
    for line in (root/"SHA256SUMS").read_text().splitlines():
        digest, file = line.split("  ")
        assert sha256((root/file).read_bytes()).hexdigest()==digest, file
geometry = json.loads((root/"geometry.json").read_text())


def stats(us):
    p95=sorted(us)[math.ceil(.95*len(us))-1]
    return f"{median(us)/1000:.3f}/{p95/1000:.3f}"


def work(w):
    return f"{w['hits']}+{len(w['evaluated'])}/{w['calls']}/{w['meshes']}/{w['handles']}"


print("Median/p95 ms. Work = hits+misses/calls/meshes/retained")
prior=None
with ZipFile(root/"geometry.zip") as archive:
    assert len(archive.namelist())==64 and archive.testzip() is None
    for target in ("native","wasm"):
        data=json.loads((root/f"{target}.json").read_text())
        probe=data["probe"]
        assert probe["slot_history"]==2 and probe["clean_history"]==3
        assert not probe["caps_distinct"] and probe["step_pairs"]==0
        if target=="native":
            assert data["restart_rows"]==99
        g=geometry[target]
        assert len(g["checked"])==16 and len(g["rejected"])==8
        for name,m in g["checked"].items():
            assert abs(m["volume_mm3"]-m["expected"])<.001
            assert abs(m["mesh_mm3"]/m["expected"]-1)<.002
            assert m["max_ring_error"]<.05
            for ext in ["step","stl"]:
                assert archive.getinfo(f"{target}/{name}.{ext}").file_size>84
        rows=data["rows"]
        assert len(rows)==1401
        control=[r[:4]+r[5:] for r in rows]
        if prior is not None:
            assert prior==control
        prior=control
        times=defaultdict(list)
        meta={}
        print(target,"cold",len(data["cold_us"]),stats(data["cold_us"]),data.get("memory",data.get("capacity")))
        for case,i,edit,mode,us,size,w,err in rows:
            assert bool(err)==(edit in ("invalid","fail"))
            if edit=="fail": assert "NotOne(0)" in err
            if edit=="invalid": assert "shape.holes" in err
            if mode=="graph" and edit=="branch": assert w["evaluated"]==["pilot","left"]
            if mode=="graph" and edit in ("swap","undo"): assert not w["evaluated"]
            if edit=="start" and i>0: continue
            key=case,edit
            times[key,mode].append(us)
            meta[key,mode]=(size,work(w))
        print("case/edit n bytes full graph tape graph-work tape-work")
        for key,mode in times:
            if mode!="full":continue
            size,_=meta[key,mode]
            print("/".join(key),len(times[key,mode]),size,
                  *(stats(times[key,k]) for k in ("full","graph","tape")),
                  *(meta[key,k][1] for k in ("graph","tape")))
