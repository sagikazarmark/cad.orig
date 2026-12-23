"""Compare whole modules and pin the reviewed differences between the trees."""
import difflib
import hashlib
import json
from pathlib import Path
import sys

root = Path("crates")
candidate = Path("projects/dioxus-viewport/crates")
known = Path("docs/m6.46/parity.json")
deltas = {}
for original, package in [("preview","dioxus-viewport-core"),("view-wgpu","dioxus-viewport-wgpu"),
                          ("dioxus-viewport","dioxus-viewport")]:
    for path in sorted((root/original/"src").rglob("*")):
        if not path.is_file():
            continue
        dest = candidate/package/path.relative_to(root/original)
        if path.name in ("metrics.rs","quality.rs"):
            dest = candidate/"dioxus-viewport-core/src"/("render.rs" if path.name=="metrics.rs" else path.name)
        a,b = path.read_text().splitlines(),dest.read_text().splitlines()
        if a==b:
            print("identical",path)
            continue
        diff = "\n".join(difflib.unified_diff(a,b,str(path),str(dest),n=1))
        deltas[str(path)] = hashlib.sha256(diff.encode()).hexdigest()
        if "--show" in sys.argv:
            print(diff)
if "--propose" in sys.argv:
    print(json.dumps(deltas,indent=2))
else:
    expected = json.loads(known.read_text())
    if deltas != expected:
        raise SystemExit("Check parity with python3 scripts/parity646.py --show --propose; review changes before updating parity.json")
    print("reviewed deltas",len(deltas))
