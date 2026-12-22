"""Verify acknowledged downloads retain every original world position."""
from pathlib import Path
from zipfile import ZipFile
from tempfile import TemporaryDirectory
import os
import subprocess
import sys
import lib3mf
from verify1 import package, mesh_volume, apply, rounded

if not __debug__:
    raise SystemExit("Require assertions")
root=Path(sys.argv[1])
reader=lib3mf.get_wrapper()
cad=Path(os.environ.get("CARGO_TARGET_DIR","target"))/"release/cad"


def vertices(data):
    models,items,_=package(data,reader)
    result=[]
    for name,m in items:
        pts,faces=models[name]
        assert mesh_volume(pts,faces)>0
        result.append((name,len(faces),sorted(rounded(apply(m,p)) for p in pts)))
    return result


with TemporaryDirectory() as tmp:
    subprocess.run([cad,"prepare","export","examples/prepare-edited.cadproject.json","--plate","1",
                    "--out",tmp],check=True,stdout=subprocess.DEVNULL)
    original=vertices((Path(tmp)/"plate-001.3mf").read_bytes())
assert len(original)==5
assert original==vertices((root/"ack.3mf").read_bytes())
with ZipFile(root/"ack.zip") as z:
    assert z.namelist()==["plate-001.3mf","plate-002.3mf"]
    assert vertices(z.read("plate-001.3mf"))==original
    assert len(vertices(z.read("plate-002.3mf")))==1
