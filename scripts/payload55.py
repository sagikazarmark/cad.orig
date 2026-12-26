"""Compare production builds, excluding allocator instrumentation."""
import gzip
import hashlib
import json
from pathlib import Path
import sys

result = {}
for label, directory in zip(("before", "after"), sys.argv[1:], strict=True):
    for path in ("studio/studio_bg.wasm", "cad/cad_worker_bg.wasm", "studio/app.css"):
        asset = path.replace("studio", "customizer") if label == "after" else path
        data = (Path(directory) / asset).read_bytes()
        result.setdefault(path, {})[label] = [
            len(data), len(gzip.compress(data, 9, mtime=0)), hashlib.sha256(data).hexdigest()
        ]
for name, pair in result.items():
    if name.endswith(".wasm") and pair["before"] == pair["after"]:
        raise SystemExit(f"Unchanged {name}: check baseline and candidate")
print(json.dumps(result, indent=2))
