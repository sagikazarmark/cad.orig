"""Audit synthetic Studio downloads and native exports, including nested archives."""
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from zipfile import ZipFile

import lib3mf
import verify1
from verify3 import axes, check_print

root = Path(sys.argv[1])
browser = root / "reference"
source = (root / "drilled.step").read_bytes()
token = b"M35_HEADER_9fa6bc"
assert token in source and __debug__
cad = Path(os.getenv("CARGO_TARGET_DIR", "target")) / "release/cad"
report = {}


def run(*args, reject=None):
    p = subprocess.run([cad, *args, "--json"], capture_output=True)
    if reject:
        assert p.returncode and reject in p.stderr + p.stdout, (args, p.stderr[:300])
        return
    assert not p.returncode, (args, p.stderr[:300])
    return json.loads(p.stdout)


def check_json(data):
    doc = json.loads(data)
    design = doc.get("configuration", doc)
    ref = design["parameters"]["definitions"][-1]
    assert ref["reference"]
    params = ref["component"]["parameters"]
    assert params["step"].encode() == source and params["sha256"] == sha256(source).hexdigest()
    return design


def geometry(data):
    assert data and token not in data and source not in data
    if data.startswith(b"PK"):
        with ZipFile(BytesIO(data)) as package:
            assert "3D/3dmodel.model" in package.namelist()
            for entry in package.namelist():
                assert token not in package.read(entry)


def bundle(path, loose):
    with ZipFile(path) as archive:
        for name in archive.namelist():
            data = archive.read(name)
            if name in {"config.json", "manifest.json"}:
                assert check_json(data) == design
            else:
                geometry(data)
        assert {"config.json", "manifest.json"} <= set(archive.namelist())
        assert {n.split(".")[0] for n in archive.namelist() if n.startswith("parts/")} == {"parts/plate", "parts/spacer"}
        solids = verify1.step(archive, "assembly.step", 3)
        definitions = {d["id"]: d for d in design["parameters"]["definitions"]}
        printable = [("plate", verify1.IDENTITY),
                     ("spacer", verify1.matrix({"translation": [47, -6, 14], "rotation": [30, 0, 90]})),
                     ("spacer", verify1.matrix({"translation": [24, 0, 4], "rotation": [0, 0, 0]}))]
        for solid, (name, pose) in zip(solids, printable, strict=True):
            verify1.component_dimensions(definitions[name]["component"], solid, pose)
        manifest = json.loads(archive.read("manifest.json"))
        parts = {p["id"]: p for p in manifest["parts"] if not p["reference"]}
        meshes, items, _ = verify1.package(archive.read("assembly.3mf"), lib3mf.get_wrapper())
        assert [k for k, _ in items] == [k for k, _ in printable]
        assert set(meshes) == set(parts) == {"plate", "spacer"}
        verify1.glb(archive.read("assembly.glb"), meshes, printable, parts, check_normals=True)
        for ext in ("3mf", "glb"):
            assert (loose / f"assembly.{ext}").read_bytes() == archive.read(f"assembly.{ext}")
        return dict(axes=axes(solids[1], definitions["spacer"]["component"], printable[1][1]),
                    print_copies=check_print(archive, (loose / "assembly.stl").read_bytes(), definitions))


design = check_json((browser / "reference.json").read_bytes())
for name in ("manifest.json", "part-manifest.json"):
    assert check_json((browser / name).read_bytes()) == design
for ext in ("step", "stl", "glb", "3mf"):
    geometry((browser / f"assembly.{ext}").read_bytes())
report["worker"] = bundle(browser / "reference.zip", browser)
with tempfile.TemporaryDirectory() as work:
    out = Path(work)
    generated = out / "native"
    stdout = run("generate", browser / "reference.json", "--out", generated)
    assert check_json(json.dumps(stdout)) == design
    for path in generated.rglob("*"):
        if path.is_file() and path.suffix != ".zip":
            if path.suffix == ".json":
                assert check_json(path.read_bytes()) == design
            else:
                geometry(path.read_bytes())
    report["native"] = bundle(generated / "bundle.zip", generated)
    for name, path in [("drilled", generated / "config.json"), ("wedge", "examples/reference.json")]:
        findings = run("interference", path)
        assert token not in json.dumps(findings).encode()
        report[name] = findings
    file = out / "edge.json"
    assert report["wedge"]["pairs"][0]["status"] == "contact"
    assert any(p["instances"] == [1, 4] and p["status"] == "overlap" and p["volume_mm3"] > 65
               for p in report["drilled"]["pairs"])
    # Above the low end of the wedge, still within its overall bounding box.
    wedge = json.loads(Path("examples/reference.json").read_text())
    base, washer = wedge["parameters"]["instances"]
    base.update(translation=[0]*3, rotation=[0]*3)
    del washer["attachment"]
    for z, status in [(10, "unknown"), (25, "separation")]:
        washer.update(translation=[-15, 0, z])
        file.write_text(json.dumps(wedge))
        pair, = run("interference", file)["pairs"]
        assert pair["status"] == status, pair
        report[status] = pair
    params = design["parameters"]["definitions"][-1]["component"]["parameters"]

    def case(data, reject=None, digest=None):
        params.update(step=data.decode(), sha256=digest or sha256(data).hexdigest())
        file.write_text(json.dumps(design))
        run("validate", file, reject=reject)
        if not reject:
            run("generate", file, "--format", "step", "--out", out / str(len(data)))

    case(source, b"reference.digest", "0"*64)
    case(b"not STEP", b"reference.step")
    for size in (262143, 262144, 262145):
        case(source.ljust(size), b"maxLength: 262144" if size > 262144 else None)
    count = len(re.findall(rb"#\d+\s*=", source))
    for total in (4095, 4096, 4097):
        extra = b"".join(f"#{10000+i}=CARTESIAN_POINT('',(0.,0.,0.));\n".encode()
                         for i in range(total-count))
        case(source.replace(b"DATA;", b"DATA;\n"+extra), b"reference.step" if total > 4096 else None)
    case(source)
    report["limits"] = "bytes -1/limit/+1, entities -1/limit/+1, digest, malformed, recovery passed"
(root / "audit.json").write_text(json.dumps(report, indent=2)+"\n")
print("Source, nested geometry, washer frame, solid counts, limits and recovery passed")
