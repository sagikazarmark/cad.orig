"""Verify the fourth PS1 copy alone moved 1 mm up in the saved browser plan."""
import json
from pathlib import Path
import sys
import lib3mf
from fixtures55 import world
from verify1 import package, mesh_volume, close

if not __debug__:
    raise SystemExit("Require assertions")
expected=json.loads(Path("docs/m5-followups/evidence/geometry.json").read_text())["a1"]
meshes,items,_=package(Path(sys.argv[1]).read_bytes(),lib3mf.get_wrapper())
assert len(items)==len(meshes)==5
for (name,m),reference in zip(items,expected,strict=True):
    assert name==reference["name"]
    pts,faces=meshes[name]
    points=[world(v,m) for v in pts]
    assert len(faces)==reference["triangles"]
    assert abs(mesh_volume(points,faces)-reference["volume"])<.001
    for key,extreme in [("lo",min),("hi",max)]:
        x,y,z=reference[key]
        close([extreme(a) for a in zip(*points)],(x,y+(name=="part-004"),z))
