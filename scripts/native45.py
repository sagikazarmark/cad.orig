"""CLI contracts, synthetic inputs only."""
import json
import os
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory

cad = Path(os.getenv("CARGO_TARGET_DIR", "target")) / "release/cad"
if not __debug__:
    raise SystemExit("Enable assertions")

def project(*args, fail=False):
    p = run([cad, "project", *args, "--json"], capture_output=True)
    assert p.returncode == int(fail), p.stderr[:200]
    assert not (p.stdout if fail else p.stderr)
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
    before = file.read_bytes()
    project("pack", "examples/subrack.json", "--out", file.parent, fail=True)
    assert file.read_bytes() == before
    (root/"link").symlink_to(root, target_is_directory=True)
    for path in [root/"fixtures", root/"link"/"unused", root/"pack"/".."/"unused"]:
        project("extract", file, info["active"], "--out", path, fail=True)
    assert not (root/"fixtures").exists()
    for i, d in enumerate(info["documents"]):
        project("extract", file, d["id"], "--out", root/str(i))
        project("extract", file, d["id"], "--out", root/str(i), fail=True)
        design = json.loads((root/str(i)/"design.json").read_bytes())
        assert design == json.loads(file.read_bytes())["documents"][i]["design"]
        if i == 2:
            assert design["model_version"] == 2
    bad = root/"bad.json"
    project("extract", file, "../Secret", "--out", root/"unused", fail=True)
    for model in ["Secret", "assembly"]:
        p = json.loads(before)
        p["documents"][1]["trashed"] = True
        p["documents"][1]["design"].update(model=model, model_version=99)
        bad.write_text(json.dumps(p))
        project("extract", bad, info["active"], "--out", root/"unused", fail=True)
    p = json.loads(before)
    p["documents"][1]["trashed"] = True
    bad.write_text(json.dumps(p))
    project("validate", bad)
    project("extract", bad, p["documents"][1]["id"], "--out", root/"unused", fail=True)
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
