"""Local synthetic-only handoff. No recursive packaging of result directories."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED
import json
import os
import subprocess
import sys

import lib3mf
from fixtures55 import world
from verify1 import package, mesh_volume, step, box, close, measure
from verify5 import fit, section, common, shift

if not __debug__:
    raise SystemExit("Require assertions")
cad = Path(os.environ.get("CARGO_TARGET_DIR","target"))/"release/cad"
docs = Path("docs/m5-followups")
old = {path:digest for digest,path in (line.split() for line in
       Path("docs/m5.5/evidence/SHA256SUMS").read_text().splitlines())}
reader = lib3mf.get_wrapper()
assert tuple(reader.GetLibraryVersion()) == (2,5,0)


def command(*args):
    return subprocess.check_output([cad,*args,"--json"])


def kit(tmp, files):
    solids, checks = [], {}
    for kind, dims in [("plate",[42,42,6.25]), ("bin",[41.5,41.5,24.8])]:
        design = {"format_version":1,"model":"gridfinity-"+("baseplate" if kind=="plate" else "bin"),
                  "model_version":1,"parameters":{"profile":"PS1","width":1,"depth":1}}
        if kind=="bin":
            design["parameters"].update(height=3,wall=1.2,floor=2.25,lip=True,columns=1,rows=1)
        path=tmp/(kind+".json")
        path.write_text(json.dumps(design))
        dest=tmp/kind
        command("generate",path,"--format","zip","--out",dest)
        with ZipFile(dest/"bundle.zip") as z:
            solid,=step(z,"assembly.step",1)
            solids.append(solid)
            bounds=box(solid)
            close([b-a for a,b in zip(bounds,bounds[3:])],dims,.01)
        command("prepare","arrange",path,"--out",dest/"plan")
        command("prepare","export",dest/"plan/project.cadproject.json","--plate","1","--out",dest/"core")
        data=(dest/"core/plate-001.3mf").read_bytes()
        meshes,items,_=package(data,reader)
        (name,m),=items
        assert name=="part-001"
        pts,faces=meshes[name]
        vertices=[world(v,m) for v in pts]
        size=[round(max(a)-min(a),6) for a in zip(*vertices)]
        close(size,dims,.01)
        assert abs(min(p[2] for p in vertices))<1e-6
        checks[kind]=dict(size_mm=size,step_bounds_mm=[round(v,5) for v in bounds],
                          volume_mm3=round(mesh_volume(vertices,faces),5))
        assert abs(checks[kind]["volume_mm3"]/measure(solid)["volume_mm3"]-1)<.002
        for label in (["one-cell"] if kind=="plate" else ["single-A","single-B"]):
            files["comparison/"+label+".3mf"]=data
    plate, single = solids
    section(plate,(21,21,6.23),(1,0,0),[20.58,21])
    section(single,(0,0,24.78),(1,0,0),[20.13,20.75])
    checks["fit"]=fit(single,plate)
    checks["seated_overlap_mm3"]=common(plate,shift(single,21,21,2))
    assert checks["seated_overlap_mm3"]<.001
    files["comparison/digital.json"]=json.dumps(checks,indent=2).encode()
    files["comparison/card.md"]=(docs/"card.md").read_bytes()
    print(json.dumps(checks))


def build(tmp):
    source=tmp/"inputs"
    subprocess.run([sys.executable,"scripts/handoff55.py",source],check=True)
    files={"README.md":(docs/"handoff.md").read_bytes()}
    controls={"a1":"a1/plate-001.3mf","edited":"edited/plate-001.3mf","small1":"small/plate-001.3mf",
              "small2":"small/plate-002.3mf","shared":"shared.3mf","distinct":"distinct.3mf","baked":"baked.3mf"}
    for name in controls.values():
        data=(source/name).read_bytes()
        assert sha256(data).hexdigest()==old[name]
        package(data,reader)
        files["geometry/"+name]=data
    plates=(source/"small/plates.zip").read_bytes()
    assert sha256(plates).hexdigest()==old["small/plates.zip"]
    with ZipFile(BytesIO(plates)) as z:
        assert z.namelist()==["plate-001.3mf","plate-002.3mf"]
        for name in z.namelist():
            assert z.read(name)==files["geometry/small/"+name]
    files["geometry/small/plates.zip"]=plates
    for case in ("a1","edited","small"):
        name=f"prepare-{case}.cadproject.json"
        data=(source/name).read_bytes()
        assert sha256(data).hexdigest()==old[name]
        files["samples/"+name]=data
        report=json.loads(command("prepare","predict",source/name))
        assert report["prediction"]["status"]=="no_risk_detected"
        files[f"results/{case}.json"]=json.dumps(report,indent=2).encode()
    kit(tmp,files)
    for app in ("bambu","orca"):
        report=json.loads((docs/f"evidence/{app}.json").read_text())
        assert report["cases"].keys()==controls.keys()
        for case,row in report["cases"].items():
            assert row["input_sha256"]==old[controls[case]]
        files[f"results/{app}.json"]=json.dumps(report,indent=2).encode()
    for name,data in files.items():
        if not name.endswith(".3mf"):
            assert not any(token in data for token in [b"/home/",b"/tmp/",b"ISO-10303",b"printer_settings_id"])
    manifest="".join(f"{sha256(data).hexdigest()}  {name}\n" for name,data in sorted(files.items()))
    files["SHA256SUMS"]=manifest.encode()
    # Fail before creating any handoff if even a text report contains an
    # unreviewed addition. The allowlist is separate from the generated ZIP.
    assert files["SHA256SUMS"]==(docs/"evidence/members.sha256").read_bytes()
    archive=tmp/"handoff.zip"
    with ZipFile(archive,"w") as z:
        for name,data in sorted(files.items()):
            z.writestr(ZipInfo(name),data,compress_type=ZIP_DEFLATED,compresslevel=9)
    with ZipFile(archive) as z:
        assert z.namelist()==sorted(files)
        z.extractall(tmp/"verify")
    for line in (tmp/"verify/SHA256SUMS").read_text().splitlines():
        digest,name=line.split()
        data=(tmp/"verify"/name).read_bytes()
        assert sha256(data).hexdigest()==digest
        if name.endswith(".3mf"):
            meshes,items,_=package(data,reader)
            for key,pose in items:
                pts,faces=meshes[key]
                vertices=[world(p,pose) for p in pts]
                assert abs(min(p[2] for p in vertices))<1e-6
                assert mesh_volume(vertices,faces)>0
    assert files["comparison/single-A.3mf"]==files["comparison/single-B.3mf"]
    dest=Path(os.environ.get("BUNDLE","Part-Studio-PS1.zip"))
    if dest.exists():
        assert dest.read_bytes()==archive.read_bytes(),"Select a new BUNDLE path"
    else:
        with os.fdopen(os.open(dest,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600),"wb") as f:
            f.write(archive.read_bytes())
    print(sha256(dest.read_bytes()).hexdigest(),dest)


with TemporaryDirectory() as work:
    build(Path(work))
