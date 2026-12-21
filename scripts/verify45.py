"""Reproduce the two active-document bundles from the reimported project."""
import json
import subprocess
from zipfile import ZipFile
from verify4 import audit, cad, inspect, root

result = {}
pair = json.loads((root/"pair.json").read_bytes())
assert len(pair["documents"])==2 and pair["active"]==pair["documents"][0]["id"]
assert b"M35_HEADER_9fa6bc" in (root/"pair.json").read_bytes()
assert b"M35_HEADER_" not in (root/"pair.step").read_bytes()
with ZipFile(root/"pair-source.zip") as bundle:
    for member in bundle.namelist():
        assert b"M35_HEADER_" not in bundle.read(member)
audit(root/"pair.zip",root/"pair-source.zip",marked=False)
audit(root/"private-check.zip",root/"coupon.zip",marked=False)
mixed = json.loads((root/"mixed.json").read_bytes())
embedded = mixed["documents"][-1]
assert embedded["id"] != mixed["active"]
step = next(d["component"]["parameters"]["step"]
            for d in embedded["design"]["parameters"]["definitions"]
            if d["component"]["model"] == "step-reference")
assert "M35_HEADER_9fa6bc" in step and step.encode() == (root/"drilled.step").read_bytes()
result["inactive_source_bytes"] = len(step)
file = root/"reimported.json"
p = json.loads(file.read_bytes())
for case, index in [("fork", 3), ("coupon", 0)]:
    directory = root/(case+"-native")
    d = p["documents"][index]
    subprocess.run([cad,"project","extract",file,d["id"],"--out",directory],check=True)
    assert json.loads((directory/"design.json").read_bytes()) == d["design"]
    subprocess.run([cad,"generate",directory/"design.json","--format","zip",
                    "--out",directory/"job"],check=True)
    for path in [root/(case+".zip"),directory/"job/bundle.zip"]:
        with ZipFile(path) as z:
            assert json.loads(z.read("config.json")) == d["design"]
            for entry in z.namelist():
                assert b"M35_HEADER_" not in z.read(entry)
            row = inspect(case,z,nominal=case=="coupon",root_shift=5 if case=="fork" else None)
            assert result.setdefault(case,row)==row
        if case=="coupon":
            audit(path.parent/"prototype.zip",path,marked=False)
(root/"geometry.json").write_text(json.dumps(result,indent=2)+"\n")
print("Matched reimported fork and nominal coupon: OCP, lib3mf, STL, GLB and privacy")
