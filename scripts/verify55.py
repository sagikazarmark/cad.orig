"""Strict lib3mf and direct package/world checks for native and browser results."""
from fixtures55 import world
from verify1 import package, mesh_volume
import json
from io import BytesIO
import lib3mf
import math
import re
import subprocess
from tempfile import TemporaryDirectory
from pathlib import Path
import sys
from zipfile import ZipFile

root=Path(sys.argv[1])
browser=Path(sys.argv[2]) if len(sys.argv)>2 else None
wrapper=lib3mf.get_wrapper()
if not __debug__:
    raise SystemExit("Require assertions")
row,original,_=package((root/"row/assembly.3mf").read_bytes(),wrapper)
assert [name for name,_ in original]==["plate","bin-1","bin-2","bin-3","bin-3"]
assert max(world(v,original[-1][1])[0] for v in row["bin-3"][0])==354
volumes=[28721.064,28055.177,28055.177,14953.919,14953.919]
nominal=[(126,84,6.25),(83.5,41.5,24.8),(41.5,83.5,24.8),(41.5,41.5,24.8),(41.5,41.5,24.8)]


def check(data,report,plate):
    models,items,_=package(data,wrapper)
    expected=[c for c in report["copies"] if c["plate"]==plate]
    assert len(items)==len(models)==len(expected)
    with TemporaryDirectory() as tmp:
        path=Path(tmp)/"prepared.3mf"
        path.write_bytes(data)
        info=subprocess.check_output(["prusa-slicer","--datadir",tmp,"--info",path],text=True)
        assert info.count("manifold = yes")==len(items)
        assert list(map(int,re.findall(r"number_of_facets = (\d+)",info)))==[len(models[n][1]) for n,m in items]
    rows=[]
    for i,((name,m),c) in enumerate(zip(items,expected,strict=True),1):
        assert name==f'part-{i:03}'
        assert math.dist(m,c["matrix"])<1e-6
        x,y=c["xy_mm"]
        a,b,h=nominal[c["copy"]-1]
        if c["turn"]%2: a,b=b,a
        assert m[:9]==[(1,0,0,0,1,0,0,0,1),(0,1,0,-1,0,0,0,0,1),
                      (-1,0,0,0,-1,0,0,0,1),(0,-1,0,1,0,0,0,0,1)][c["turn"]]
        points,faces=models[name]
        # Native and WASM can differ in triangle ordering and connectivity.
        # Compare every local vertex with the unmodified row path before posing.
        source,source_faces=row[original[c["copy"]-1][0]]
        rounded=lambda vs:sorted(tuple(round(n,6) for n in v) for v in vs)
        assert len(faces)==len(source_faces) and rounded(points)==rounded(source)
        transformed=[world(v,m) for v in points]
        v=mesh_volume(transformed,faces)
        assert math.isclose(v,volumes[c["copy"]-1],rel_tol=.002)
        lo=list(map(min,zip(*transformed)))
        hi=list(map(max,zip(*transformed)))
        assert math.dist(lo,[x,y,0])<1e-6 and math.dist(hi,[x+a,y+b,h])<1e-6,(lo,hi)
        assert all(lo[j]>=5-1e-6 and hi[j]<=report["bed_mm"][j]-5+1e-6 for j in (0,1))
        for r in rows:
            assert any(r["lo"][j]-hi[j]>=5-1e-6 or lo[j]-r["hi"][j]>=5-1e-6 for j in (0,1))
        rows.append(dict(name=name,lo=lo,hi=hi,triangles=len(faces),volume=round(v,5),turn=c["turn"]))
    return rows


def compare(a,b):
    for l,r in zip(a,b,strict=True):
        assert all(l[k]==r[k] for k in ("name","triangles","turn"))
        assert math.dist(l["lo"],r["lo"])<1e-6 and math.dist(l["hi"],r["hi"])<1e-6
        assert abs(l["volume"]-r["volume"])<.001


def plates(path):
    with ZipFile(path) as z:
        assert not z.comment and z.namelist()==["plate-001.3mf","plate-002.3mf"]
        return [check(z.read(f),multi,i) for i,f in enumerate(z.namelist(),1)]


default=json.loads((root/"default-report.json").read_text())
multi=json.loads((root/"multi-report.json").read_text())
result={"lib3mf":wrapper.GetLibraryVersion(),"a1":check((root/"default/plate-001.3mf").read_bytes(),default,1),
        "small":plates(root/"multi/plates.zip"),"legacy_row_mm":354,
        "prusa_info":subprocess.check_output(["prusa-slicer","--help"],text=True).splitlines()[0]}
for i in [0,1]:
    assert abs(min(r["lo"][i] for r in result["a1"])+max(r["hi"][i] for r in result["a1"])-256)<.001
compare(result["small"][1],check((root/"single/plate-002.3mf").read_bytes(),multi,2))
short=dict(default,bed_mm=[256,256,10],copies=[dict(default["copies"][0],
           xy_mm=[65,86],matrix=[1,0,0,0,1,0,0,0,1,65,86,0])])
check((root/"partial/plate-001.3mf").read_bytes(),short,1)
for f,count in (("subrack-coupon",4),("mount",3)):
    models,items,_=package((root/(f+"-file")/"plate-001.3mf").read_bytes(),wrapper)
    assert len(models)==len(items)==count
    for name,m in items:
        vs,fs=models[name]
        points=[world(v,m) for v in vs]
        assert abs(min(p[2] for p in points))<1e-6 and mesh_volume(points,fs)>0
for f,count in (("extra-file",6),("public",3)):
    with ZipFile(root/f/"plates.zip") as z:
        assert z.namelist()==["plate-001.3mf"]
        models,items,_=package(z.read(z.namelist()[0]),wrapper)
        assert len(models)==len(items)==count
        if f=="extra-file":
            assert models[items[3][0]]==models[items[5][0]]
            assert items[3][1]!=items[5][1]
if browser:
    with ZipFile(browser/"public.zip") as z:
        assert z.namelist()==["plate-001.3mf"] and not z.comment
        data=z.read(z.namelist()[0])
    with ZipFile(BytesIO(data)) as inner:
        assert not inner.comment
        content=b"".join(x.filename.encode()+x.comment+inner.read(x) for x in inner.infolist())
        for token in [b"private55",b"ISO-10303",b"clearance",b"spacer",b"<metadata",b"gcode",b"/home/"]:
            assert token not in content
    for data,count in ((data,3),((browser/"coupon.3mf").read_bytes(),4)):
        models,items,_=package(data,wrapper)
        assert len(models)==len(items)==count
        for i,(name,m) in enumerate(items,1):
            assert name==f"part-{i:03}"
            vs,fs=models[name]
            points=[world(v,m) for v in vs]
            assert abs(min(p[2] for p in points))<1e-6 and mesh_volume(points,fs)>0
    compare(result["a1"],check((browser/"default.3mf").read_bytes(),default,1))
    edited=json.loads((browser/"edited-report.json").read_text())
    result["edited"]=check((browser/"edited.3mf").read_bytes(),edited,1)
    compare(result["edited"],check((browser/"replay/plate-001.3mf").read_bytes(),edited,1))
    with ZipFile(browser/"edited.zip") as z:
        assert z.namelist()==["plate-001.3mf"]
        compare(result["edited"],check(z.read(z.namelist()[0]),edited,1))
    for a,b in zip(result["small"],plates(browser/"multi.zip"),strict=True): compare(a,b)
    compare(result["small"][1],check((browser/"second.3mf").read_bytes(),multi,2))
    result["browser_parity"]=True
print(json.dumps(result,indent=1))
