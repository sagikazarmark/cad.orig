"""Verify the independently prepared washer and solid, including cross-app exports."""
import json
import math
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

import lib3mf
from verify1 import apply, bounds, close, mesh_volume, package

if not __debug__:
    raise SystemExit("Require assertions")

root = Path(sys.argv[1])
wrapper = lib3mf.get_wrapper()
print("lib3mf", wrapper.GetLibraryVersion())
for app, other in (("customizer", "cad-studio"), ("cad-studio", "customizer")):
    path = root / app / "restored.3mf"
    data = path.read_bytes()
    assert data == (root / other / "foreign.3mf").read_bytes()
    meshes, items, _ = package(data, wrapper)
    (name, transform), = items
    assert name == "part-001"
    vertices, faces = meshes[name]
    points = [apply(transform, v) for v in vertices]
    limits = bounds(points)
    volume = mesh_volume(points, faces)
    project = json.loads((path.parent / "local.cadproject.json").read_text())
    copy, = project["documents"][0]["plan"]["copies"]
    x, y = [i / 1000 for i in copy["xy"]]
    close(limits[:3], (x, y, 0), 1e-6)
    if app == "customizer":
        # The bed pose uses tessellated minima. The ring's axis is at
        # local (0,0), a fraction of a facet off the mesh bounds' centre.
        radii = {round(math.hypot(u, v), 6) for u, v, _ in vertices}
        assert radii == {3.3, 6}
        assert math.isclose(volume, math.pi * (36 - 3.3**2) * 2, rel_tol=.001)
        close(limits[3:], (x + 12, y + 12, 2), .003)
    else:
        assert math.isclose(volume, 6000, abs_tol=1e-5)
        a, b = (40, 30) if copy["turn"] % 2 == 0 else (30, 40)
        close(limits[3:], (x + a, y + b, 5))
    with TemporaryDirectory() as temp:
        info = subprocess.check_output(["prusa-slicer", "--datadir", temp, "--info", path], text=True)
        assert info.count("manifold = yes") == 1 and f"number_of_facets = {len(faces)}" in info
    print(app, "identical cross-app plates, manifold", len(faces), "faces", limits, volume)
