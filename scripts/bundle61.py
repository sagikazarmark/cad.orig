"""Build a synthetic, data-only local handoff and verify an extracted copy."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_DEFLATED
import json
import sys

assert __debug__
root,archive=map(Path,sys.argv[1:])
files={}
# No recursive archiving: this directory also holds disposable browser profiles.
states="bigger bracket case common diameter key larger long moved nested plate redo renamed restored ring row same suppressed swapped turn undo walls wide wider".split()
for state in states:
    path=f"designs/{state}.json"
    files[path]=(root/path).read_bytes()
for folder in ("native","worker"):
    for path in ["planned.3mf",*(f"{s}.{ext}" for s in states for ext in ("step","stl","3mf"))]:
        files[f"{folder}/{path}"]=(root/folder/path).read_bytes()
for name in json.loads((root/"errors.json").read_text()):
    assert name.replace("-","").isalpha()
    files[f"negative/{name}.json"]=(root/(name+".invalid")).read_bytes()
examples=[f"{s}{suffix}" for s in "bracket case common key plate ring".split() for suffix in ("",".replay")]
examples.extend(f"{s}.edits" for s in ("bracket","case","plate","ring"))
examples.extend(f"{s}.apply" for s in "disjoint nested repair row turn width".split())
for name in examples+["invalid/cycle","invalid/duplicate","invalid/future"]:
    path=Path(f"examples/solid/{name}.json")
    files[str(path)]=path.read_bytes()
for name in ("replay","worker","native","geometry","placement","errors","limits","diagnostics"):
    files[f"evidence/{name}.json"]=(root/f"{name}.json").read_bytes()
for name in ("schema.json","tutorial.md","commands.md","document.md","evaluation.md","editor-handoff.md","testing.md","measurements.md","decision.md","plan.md","upstream/issues.md"):
    files["docs/m6.1/"+name]=(Path("docs/m6.1")/name).read_bytes()
for name in ("summary61.py","verify61.py","verify1.py"):
    files["scripts/"+name]=(Path("scripts")/name).read_bytes()
files["README.txt"]=b"""Part Studio M6.1 | private synthetic digital examples

From the extracted directory:
  sha256sum -c SHA256SUMS
  python3 scripts/summary61.py evidence
  python3 scripts/verify61.py . > fresh-check.json
The last command needs Python 3.13, cadquery-ocp-novtk==8.0.1.1.0 and
lib3mf==2.5.0. Keep assertions enabled. Use a fresh destination.
See docs/m6.1/testing.md for prerequisites and docs/m6.1/tutorial.md
for source replay from the matching repository checkout (no CAD binaries
included). examples/solid contains commands and Designs. designs contains
the accepted states. negative contains controls, including acceptable
intent with failed Booleans. See evidence/errors.json for expected codes.
Native and worker files are named after those states; planned.3mf is
the prepared plate. STEP is local. STL and Core 3MF are in print space.
Keep local. No physical or redistribution qualification.
"""
for name,data in files.items():
    if name.endswith(".3mf"):
        with ZipFile(BytesIO(data)) as package:
            data=b"".join(package.read(item) for item in package.namelist())
    assert not any(token in data for token in (b"/home/",b"/nix/store/",b"/tmp/",b"/dev/shm/",b"C:\\Users",b"PRIVATE_STEP")),name
    if name.endswith((".stl",".3mf",".step")):
        assert not any(token in data for token in (b"solid-part",b"Overall width",b"parameters",b"history",b"configuration")),name
    assert not Path(name).is_absolute() and ".." not in Path(name).parts
files["SHA256SUMS"]="".join(f"{sha256(data).hexdigest()}  {name}\n" for name,data in sorted(files.items())).encode()
with ZipFile(archive,"x",ZIP_DEFLATED) as z:
    for name,data in sorted(files.items()):z.writestr(name,data)
with TemporaryDirectory() as tmp,ZipFile(archive) as z:
    assert z.testzip() is None
    z.extractall(tmp)
    for name,data in files.items():
        assert (Path(tmp)/name).read_bytes()==data
print(len(files),"files extracted and compared;",archive.stat().st_size,"bytes;",sha256(archive.read_bytes()).hexdigest())
