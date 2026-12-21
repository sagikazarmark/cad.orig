"""CLI contracts, synthetic inputs only."""
import json
import os
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory

cad = Path(os.getenv("CARGO_TARGET_DIR", "target")) / "release/cad"

def project(*args, fail=False):
    p = run([cad, "project", *args, "--json"], capture_output=True)
    assert p.returncode == int(fail), p.stderr[:200]
    for token in [b"Secret", b"ISO-10303", b"FILE_NAME", b"fixture-base"]:
        assert token not in p.stderr + p.stdout
    result = json.loads(p.stderr if fail else p.stdout)
    assert result["valid"] is not fail
    return result

with TemporaryDirectory() as temp:
    root = Path(temp)
    sample = Path("examples/rack.cadproject.json")
    assert project("validate", sample)["count"] == 4
    info = project("pack", "examples/subrack.json", "examples/reference.json",
                   "examples/mount.json", "--name", "Secret", "--out", root/"pack")
    file = root/"pack/project.cadproject.json"
    assert project("list", file) == info
    for i, d in enumerate(info["documents"]):
        project("extract", file, d["id"], "--out", root/str(i))
        project("extract", file, d["id"], "--out", root/str(i), fail=True)
        design = json.loads((root/str(i)/"design.json").read_bytes())
        assert design == json.loads(file.read_bytes())["documents"][i]["design"]
        if i == 2:
            assert design["model_version"] == 2
    bad = root/"bad.json"
    for data in [b" "*(1048576+1), b"{}"]:
        bad.write_bytes(data)
        project("pack", bad, "--out", root/"unused", fail=True)
    raw = Path("examples/mount.json").read_bytes()
    bad.write_bytes(raw.ljust(1048576))
    project("pack", bad, "--out", root/"limit")
    for data in [file.read_bytes().replace(b"ISO-10303", b"ISO-10304"),
                 file.read_bytes().replace(b'"project_version":1', b'"project_version":9'),
                 b" "*(9*1048576+1)]:
        bad.write_bytes(data)
        project("extract", bad, info["active"], "--out", root/"unused", fail=True)
    assert not (root/"unused").exists()
print("Project CLI exchange, redaction, limits, migration and fresh destinations passed")
