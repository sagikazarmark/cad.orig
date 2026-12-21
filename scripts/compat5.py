"""Use only synthetic M4.5 smoke outputs. Never print project contents."""
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

if not __debug__:
    raise SystemExit("Require assertions")
old=Path(os.environ["M45_CLI"])
new=Path(os.environ.get("CARGO_TARGET_DIR","target"))/"release/cad"

def run(exe,*args):
    p=subprocess.run([exe,*args,"--json"],capture_output=True,check=True)
    assert not p.stderr
    return json.loads(p.stdout)

catalog=run(old,"list")
current={s["id"]:s for s in run(new,"list")}
for model in catalog:
    key=model["id"]
    assert current[key].items()>=model.items()
    for action in ("schema","defaults","presets","describe"):
        assert run(old,action,key)==run(new,action,key),(action,key)
assert run(old,"materialize","examples/subrack.json")==run(new,"materialize","examples/subrack.json")
controls=0
with TemporaryDirectory() as tmp:
    for name in ("portable","mixed","pair","reimported"):
        path=Path(os.environ["M45_SMOKE"])/(name+".json")
        before=path.read_bytes()
        assert run(new,"project","validate",path)==run(old,"project","validate",path)
        info=run(old,"project","list",path)
        assert run(new,"project","list",path)==info
        for i,doc in enumerate(info["documents"]):
            if doc["trashed"]:
                continue
            outputs=[]
            for label,exe in [("old",old),("new",new)]:
                root=Path(tmp)/f"{name}-{i}-{label}"
                run(exe,"project","extract",path,doc["id"],"--out",root)
                outputs.append(json.loads((root/"design.json").read_bytes()))
            assert outputs[0]==outputs[1]
            controls+=1
        assert before==path.read_bytes()
assert subprocess.run([old,"project","validate","examples/gridfinity.cadproject.json","--json"],
                      capture_output=True).returncode==1
print(len(catalog),"legacy catalog entries and",controls,"live synthetic extractions matched; unknown IDs rejected")
