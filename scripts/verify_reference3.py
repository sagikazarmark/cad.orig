"""Verify STEP attachment and reference exclusion from exported B-reps."""
import json
import math
from pathlib import Path
import sys
from zipfile import ZipFile

import verify1 as v
from verify3 import axes


def verify(path, count, occurrence, pose):
    with ZipFile(path) as archive:
        manifest = json.loads(archive.read("manifest.json"))
        parts = manifest["configuration"]["parameters"]["definitions"]
        refs = {p["id"] for p in parts if p["reference"]}
        assert refs
        assert all(not name.startswith(f"parts/{ref}.") for name in archive.namelist()
                   for ref in refs)
        printed = [i for i in manifest["instances"] if not parts[i["part"]]["reference"]]
        assert len(printed) == count
        solid, item = next((s, i) for s, i in zip(v.step(archive, "assembly.step", count),
                                                printed, strict=True) if i["id"] == occurrence)
        component = parts[item["part"]]["component"]
        assert component["model"] == "washer"
        features = axes(solid, component, v.matrix(pose))
        return {"manufactured": count, "excluded": sorted(refs), "features": features}


# The wedge surface has dz/dx = 1/4. The parent rotates the slope around
# Z by 90°, so the washer normal is (0, -1, 4)/sqrt(17) in world space.
sample = verify(sys.argv[1], 1, "washer-top", {
    "translation": [12, 24, 15], "rotation": [0, -math.degrees(math.atan(.25)), 90]})
result = {"sample": sample}
if len(sys.argv) > 2:
    # Separate browser experiment: deliberately use a different local frame.
    pose = {"translation": [47, -6, 14], "rotation": [30, 0, 90]}
    for label, path in zip(("worker", "cli"), sys.argv[2:], strict=True):
        result[label] = verify(path, 3, "spacer-left", pose)
print(json.dumps(result, indent=2))
