"""Headless CLI replay on local synthetic examples; no private inputs."""
import json
import os
from pathlib import Path
import subprocess
import sys

root=Path(sys.argv[1])
root.mkdir(parents=True,exist_ok=True)
cad=Path(os.environ.get("CARGO_TARGET_DIR","target"))/"release/cad"

def run(*a):
    return json.loads(subprocess.check_output([cad,*a,"--json"]))

def rejected(action,path,field):
    p=subprocess.run([cad,action,path,"--json"],capture_output=True)
    assert p.returncode==1 and not p.stdout
    result=json.loads(p.stderr)
    assert not result["valid"] and any(d["path"]==field for d in result["diagnostics"]),result

catalog={s["id"]:s for s in run("list")}
if not __debug__:
    raise SystemExit("Require assertions")
run("generate","examples/gridfinity-divided.json","--format","zip","--out",root/"divided")
for kind in ("bin","baseplate","layout"):
    model="gridfinity-"+kind
    assert catalog[model]["family"]=="Gridfinity"
    assert catalog[model]["materialize"]==catalog[model]["quantities"]==(kind=="layout")
    d=run("defaults",model)
    path=Path(f"examples/{model}.json")
    assert json.loads(path.read_text())==d
    assert run("validate",path)["valid"]
    if kind!="layout":
        for action in ("quantities","materialize"):
            rejected(action,path,"/model")
        if kind=="bin":
            for preset in ("Double","Divided"):
                assert run("defaults",model,"--preset",preset)==json.loads(Path(f"examples/gridfinity-{preset.lower()}.json").read_text())
        continue
    fork=run("materialize",path)
    assert fork["model_version"]==2
    assert len(fork["parameters"]["definitions"])==4
    assert len(fork["parameters"]["instances"])==5
    bom=run("quantities",path)
    assert [r["quantity"] for r in bom["bom"]]==[1,1,1,2]
    assert bom==json.loads(Path("examples/gridfinity-bom.json").read_text())
    manifest=run("generate",path,"--out",root/"native")
    assert manifest["gridfinity"]==bom and "prototype_parts" not in manifest
    assert "prototype" not in manifest["formats"] and not (root/"native/prototype.zip").exists()
    assert json.loads((root/"native/bom.json").read_text())==bom
    assert (root/"native/bom.txt").read_text()==manifest["bom_text"]
    assert run("inspect",root/"native/assembly.step")["solids"]==5
    contact=run("interference",path)
    assert [p["status"] for p in contact["pairs"]].count("contact")==4,contact
    assert all(p["status"] in ("separation","contact") for p in contact["pairs"])
    turned=run("defaults",model)
    turned["parameters"]["bins"]=turned["parameters"]["bins"][:1]
    turned["parameters"]["bins"][0]["turns"]=1
    turned_path=root/"turned.json"
    turned_path.write_text(json.dumps(turned))
    run("generate",turned_path,"--format","zip","--out",root/"turned")
    fork["parameters"]["instances"][1]["translation"][2]=-0.5
    collision=root/"collision.json"
    collision.write_text(json.dumps(fork))
    assert any(p["status"]=="overlap" for p in run("interference",collision)["pairs"])
    for x in [-1,1,3,2**63]:
        d["parameters"]["bins"][2]["x"]=x
        bad=root/"bad.json"
        bad.write_text(json.dumps(d))
        for action in ("validate","materialize","quantities"):
            rejected(action,bad,"/bins/3/x" if x==1 else "/bins/2/x")
sample="examples/gridfinity.cadproject.json"
assert run("project","validate",sample)
project=run("project","list",sample)
assert project["active"]==project["documents"][0]["id"]
for doc,name in zip(project["documents"],("layout","bin","baseplate","divided"),strict=True):
    dest=root/("extracted-"+name)
    run("project","extract",sample,doc["id"],"--out",dest)
    assert json.loads((dest/"design.json").read_text())==json.loads(Path(f"examples/gridfinity-{name}.json").read_text())
print("CLI: discovery, layout, quantities, fork, contact, penetration, rejection, project passed")
