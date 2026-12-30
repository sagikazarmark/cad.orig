"""Private CLI controls. No geometry readers or optional browser dependencies."""
import json
from hashlib import sha256
import os
from pathlib import Path
import subprocess
import sys
from zipfile import ZipFile
from io import BytesIO
from copy import deepcopy

cad = Path(os.environ.get("CARGO_TARGET_DIR","target"))/"release/cad"
if not __debug__:
    raise SystemExit("Require assertions")
root = Path(sys.argv[1])
root.mkdir(exist_ok=True,parents=True)


def run(*args, fail=False):
    p = subprocess.run([cad,"prepare",*args,"--json"],capture_output=True,check=False)
    assert p.returncode == int(fail), (args,p.stderr[:500])
    return json.loads(p.stderr if fail else p.stdout)


def save(name, value):
    path = root/name
    path.write_text(json.dumps(value))
    return path


def arrange(name,source,*args):
    report = run("arrange",source,*args,"--out",root/name)
    path = root/name/"project.cadproject.json"
    # The before/after counts describe the review action, not saved state.
    assert run("inspect",path) == dict(report,review=None)
    return path,report


grid,report = arrange("grid","examples/gridfinity-layout.json","--printer","a1")
subprocess.run([cad,"generate","examples/gridfinity-layout.json",
                "--format","3mf","--out",root/"row"],check=True,stdout=subprocess.DEVNULL)
assert report["plates"] == [{"plate":1,"quantity":5}] and report["valid"]
assert [c["size_mm"][:2] for c in report["copies"]] == [[126,84],[83.5,41.5],[41.5,83.5],[41.5,41.5],[41.5,41.5]]
assert run("validate",grid)==report
assert run("export",grid,"--plate","1","--out",root/"default")==report
save("default-report.json",report)
small,multi = arrange("small","examples/gridfinity-layout.json","--bed","150","150","256")
assert sum(a*b for a,b,*_ in [c["size_mm"] for c in multi["copies"]])>140**2
assert [p["quantity"] for p in multi["plates"]]==[3,2]
run("export",small,"--all","--out",root/"multi")
assert run("export",small,"--plate","2","--out",root/"single")["partial"]
run("export",small,"--plate","3","--out",root/"rejected",fail=True)
save("multi-report.json",multi)
for suffix in ("a1","small"):
    saved=run("validate",f"examples/prepare-{suffix}.cadproject.json")
    assert saved["valid"] and saved["requested"]==5
    if suffix=="a1":
        assert saved["copies"][0]["xy_mm"]==[18.5,63]
        assert report["copies"][0]["xy_mm"]==[39.75,62.75]
    else:
        assert saved==multi
assert run("validate","examples/prepare-edited.cadproject.json")["valid"]
for case,dy in (("a1",0),("edited",-5.246)):
    file=f"examples/prepare-{case}.cadproject.json"
    check=run("predict",file)["prediction"]
    assert check["status"]=="no_risk_detected"
    x,y=check["plates"][0]["shift_mm"]
    assert abs(x)<1e-6 and abs(y-dy)<1e-6
risk=json.loads(Path(file).read_text())
profile=risk["documents"][0]["plan"]["profile"]
profile["keepouts"]=[[20000,58000,500,500]]
hazard=save("hazard.json",risk)
prediction=run("predict",hazard)["prediction"]
assert prediction["status"]=="import_risk" and prediction["plates"][0]["violations"][0]["copies"]==[1]
observations={"hazard":prediction}
for scope in (["--all"],["--plate","1"]):
    run("export",hazard,*scope,"--out",root/"rejected",fail=True)
    assert run("export",hazard,*scope,"--accept-recentering","--out",root/scope[0])["valid"]
mixed=deepcopy(risk)
plan=mixed["documents"][0]["plan"]
plan.update(plates=[1,2],next_plate=3,next_copy=7)
plan["copies"].append(dict(plan["copies"][4],extra=True,id=6,xy=[5000,5000],plate=2))
two=save("mixed-risk.json",mixed)
observations["mixed"]=run("predict",two)["prediction"]
observations["safe_selected"]=run("predict",two,"--plate","2")["prediction"]
assert observations["mixed"]["status"]=="import_risk"
assert observations["safe_selected"]["status"]=="no_risk_detected"
assert run("export",two,"--plate","2","--out",root/"partial-safe")["partial"]
for scope in (["--all"],["--plate","1"]):
    run("export",two,*scope,"--out",root/"rejected",fail=True)
    assert run("export",two,*scope,"--accept-recentering","--out",root/("accepted"+scope[0]))["valid"]
plan["copies"][-1]["plate"]=None
unplaced=save("unplaced-risk.json",mixed)
run("export",unplaced,"--all","--accept-recentering","--out",root/"rejected",fail=True)
run("export",unplaced,"--plate","1","--out",root/"rejected",fail=True)
assert run("export",unplaced,"--plate","1","--accept-recentering","--out",root/"partial-risk")["partial"]
assert (root/"partial-risk/plate-001.3mf").read_bytes()==(root/"--plate/plate-001.3mf").read_bytes()
profile["keepouts"][0][1]=64000
invalid=save("invalid-risk.json",risk)
observations["invalid_source"]=run("predict",invalid)["prediction"]
assert observations["invalid_source"]["status"]=="invalid_source"
run("export",invalid,"--all","--accept-recentering","--out",root/"rejected",fail=True)
save("risk-report.json",observations)
for name in ("subrack","subrack-fork","subrack-coupon","mount"):
    path,r=arrange(name,"examples/"+name+".json")
    if name in ("mount","subrack-coupon"):
        assert r["valid"] and r["requested"]==(3 if name=="mount" else 4)
        run("export",path,"--plate","1","--out",root/(name+"-file"))
    else:
        assert r["copies"][0]["size_mm"][0]==420 and r["unplaced"]==r["requested"]
        run("export",path,"--all","--out",root/"rejected",fail=True)
coupon=json.loads((root/"subrack-coupon/project.cadproject.json").read_text())
for mode in ("extra","exclude","split"):
    altered=deepcopy(coupon)
    plan=altered["documents"][0]["plan"]
    copy=plan["copies"][-1]
    if mode=="extra":
        plan["copies"].append(dict(copy,id=plan["next_copy"],extra=True,plate=None))
        plan["next_copy"]+=1
    elif mode=="exclude":
        copy.update(included=False,plate=None)
    else:
        plan.update(plates=[1,2],next_plate=3)
        copy.update(plate=2)
    run("export",save(mode+".json",altered),"--plate","1","--out",root/"rejected",fail=True)
short,r=arrange("short","examples/gridfinity-layout.json","--bed","256","256","10")
assert r["unplaced"]==4
run("export",short,"--all","--out",root/"rejected",fail=True)
assert run("export",short,"--plate","1","--out",root/"partial")["partial"]
assert not (root/"rejected").exists()
edited=json.loads(grid.read_text())
doc=edited["documents"][0]
plan=doc["plan"]
plan["copies"].append(dict(plan["copies"][3],extra=True,id=6,plate=None))
plan["next_copy"]=7
extra,added=arrange("extra-arranged",save("requested.json",edited))
assert added["valid"] and added["requested"]==6
run("export",extra,"--all","--out",root/"extra-file")
doc["design"]["parameters"]["bins"][2]["bin"]["height"]=4
doc["revision"]+=1
changed=save("height.json",edited)
run("validate",changed,fail=True)
reviewed,updated=arrange("changed",changed,"--review")
assert [c["copy"] for c in updated["copies"]]==[1,2,3,4,5,6]
assert updated["valid"] and updated["requested"]==6
assert updated["review"]==dict(included_before=6,included_after=6,removed=0,reset_changed=False)
_,updated=arrange("reset",changed,"--review","--reset-changed")
assert [c["copy"] for c in updated["copies"]]==[1,2,3,5,7]
assert updated["valid"] and updated["requested"]==5
assert updated["review"]==dict(included_before=6,included_after=5,removed=2,reset_changed=True)
doc["design"]["parameters"]["bins"].pop(2)
removed=save("removed.json",edited)
blocked=run("arrange",removed,"--review","--out",root/"rejected",fail=True)
assert "--reset-changed" in json.dumps(blocked) and not (root/"rejected").exists()
for i,mutation in enumerate(("revision","duplicate","deleted","tamper","overlap","stale","future","wrong_doc","overflow")):
    project=json.loads(grid.read_text())
    d=project["documents"][0]
    plan=d["plan"]
    copies=plan["copies"]
    if mutation=="revision": d["revision"]+=2
    if mutation=="duplicate": copies.append(copies[-1])
    if mutation=="deleted": copies.pop()
    if mutation=="tamper": copies[0]["geometry"]="a"*64
    if mutation=="overlap": copies[-1]["xy"]=copies[-2]["xy"]
    if mutation=="stale": d["design"]["parameters"]["bins"].reverse()
    if mutation=="future": plan["version"]=2
    if mutation=="wrong_doc": plan["document"]="f"*32
    if mutation=="overflow": plan["profile"]["gap"]=2**63-1
    bad=save(f"invalid{i}.json",project)
    run("export",bad,"--plate","1","--out",root/"rejected",fail=True)
    if mutation=="stale":
        fixed,_=arrange("fixed",bad,"--review")
        after=json.loads(fixed.read_text())["documents"][0]["plan"]["copies"]
        assert [(c["id"],c["occurrence"],c["geometry"]) for c in after]==[(c["id"],c["occurrence"],c["geometry"]) for c in copies]
assert not (root/"rejected").exists()
marker="private55"
project=json.loads((root/"mount/project.cadproject.json").read_text())
source=project["documents"][0]
design=source["design"]
design["parameters"]["instances"][0]["name"]=marker
project["name"]=source["name"]=marker
design["parameters"]["definitions"][0]["id"]=marker
fixture=json.loads(Path("examples/reference.json").read_text())["parameters"]["definitions"][0]["component"]
ref=fixture["parameters"]
ref["step"]=ref["step"].replace("asymmetric.step","private55.step")
ref["sha256"]=sha256(ref["step"].encode()).hexdigest()
design["parameters"]["definitions"][-1]["component"]=fixture
# Keep the imported reference clear of the spacers for this clean-fit
# privacy check. A collision intentionally reports the instance names.
design["parameters"]["instances"][-1]["translation"]=[0.,0.,100.]
for c in design["parameters"]["instances"]:
    if c["definition"]=="plate": c["definition"]=marker
inactive=json.loads(grid.read_text())["documents"][0]
inactive["name"]=marker
project["documents"].append(inactive)
project["id"]="cafe"*8
rebound,_=arrange("private",save("private.json",project),"--review")
public=run("export",rebound,"--all","--out",root/"public")
with ZipFile(root/"public/plates.zip") as z:
    assert z.namelist()==["plate-001.3mf"] and not z.comment
    with ZipFile(BytesIO(z.read(z.namelist()[0]))) as inner:
        assert not inner.comment
        data=json.dumps(public).encode()+b"".join(x.filename.encode()+x.comment+inner.read(x) for x in inner.infolist())
        assert sorted(inner.namelist())==["3D/3dmodel.model","[Content_Types].xml","_rels/.rels"]
        for token in [marker,project["id"],source["id"],inactive["id"],"clearance","spacer","/home/",
                      ref["sha256"],"ISO-10303","asymmetric.step","<metadata","<components","gcode"]:
            assert token.encode() not in data
print("Plan controls passed: PS1, spill, partial, quantity, rack, stale source, privacy")
