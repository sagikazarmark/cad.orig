"""Run from the checkout root with the OCP interpreter; expects fresh output."""
from pathlib import Path
import json
import math
import statistics
import subprocess
import sys
import time

import geometry
from OCP.BRepPrimAPI import BRepPrimAPI_MakeCylinder
from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt

assert __debug__
binary, site, output = map(Path, sys.argv[1:])
output.mkdir()

# Control for an axis that intersects the correct center only at the base.
for tilt in (0, .0001):
    support = gp_Ax2(gp_Pnt(68, 15, 0), gp_Dir(math.sin(tilt), 0, math.cos(tilt)))
    cylinder = BRepPrimAPI_MakeCylinder(support, 4, 6).Shape()
    try:
        geometry.check_axes(cylinder, [(68, 15, 4, 0, 6)])
    except AssertionError as error:
        assert tilt and abs(error.args[0][0][0] - 68.0006) < 1e-8, error
        print("rejected tilted cylinder", error)
    else:
        assert not tilt
valid = {
    f"{stage}-{width}": ("blank" if stage == "extrude" else stage, width)
    for width in (80, 100) for stage in ("extrude", "cut", "fillet", "chamfer")
}
valid.update({f"revolve-{angle}-{r}": ("full" if angle == 360 else "quarter", r)
              for angle in (360, 90) for r in (7, 8)})
valid["split"] = ("split", 80)
refusals = {
    "open-profile": "kernel.extrude",
    "self-intersection": "control.accepted: kernel returned a solid for self-intersection, volume=",
    "disjoint-cut": "check.no-op",
    "tangent-cut": "check.no-op",
    "full-removal": "kernel.count: 0",
    "split-body": "kernel.count: 2",
    "excessive-fillet": "kernel.fillet",
    "excessive-chamfer": "kernel.chamfer",
    "zero-sweep": "kernel.revolve",
    "axis-crossing": "kernel.revolve",
}
# Follow every negative input by an independently verified positive replay.
cases = [*valid]
for name in refusals:
    cases.extend([name, "cut-100"])
edits = ["chamfer-80"] + [f"chamfer-{100 if i % 2 == 0 else 80}" for i in range(11)]
cases.extend(edits)
jobs = output / "jobs.json"
jobs.write_text(json.dumps(dict(cases=cases, warmup=edits[0])))

native = []
for i, case in enumerate(cases):
    dest = output / f"native-{i}.step"
    start = time.monotonic()
    result = subprocess.run([binary, case, dest], capture_output=True, timeout=15, text=True)
    ms = (time.monotonic()-start)*1000
    row = dict(name=case, ms=ms, status=result.returncode, stdout=result.stdout)
    if result.returncode:
        assert not dest.exists()
        row["refused"] = result.stderr.removeprefix("Error: ").strip()
    else:
        row["file"] = dest.name
    native.append(row)
    (output / "native.json").write_text(json.dumps(native, indent=2))
subprocess.run(["node", Path(__file__).with_name("browser.mjs"), site, output, jobs],
               check=True, timeout=180)
report = json.loads((output / "worker.json").read_text())
assert not report["errors"]
boot, failure, restart, *worker = report["results"]
assert failure == {"terminated": "watchdog"} and boot["init_ms"] > 0 and restart["init_ms"] > 0

verified = {}
for case, n, w in zip(cases, native, worker, strict=True):
    assert case == n["name"] == w["name"]
    if case in refusals:
        assert n["status"] == 1 and "file" not in w, (case, n, w)
        expected = refusals[case]
        for result in (n, w):
            message = result["refused"]
            if expected.startswith("control.accepted"):
                assert message.startswith(expected) and message.endswith(" mm³")
                assert abs(float(message[len(expected):-4])) < .001
                continue
            if expected.startswith(("kernel.count", "check.no-op")):
                assert message == expected or message.startswith(expected + ":"), (case, message)
                continue
            assert (message.startswith(expected + ":") or message.startswith(expected + "\n")
                    or message == expected), (case, message)
        assert n["refused"].split(":")[0].splitlines()[0] == w["refused"].split(":")[0]
        print(case, w["refused"])
        continue
    for result in (n, w):
        assert "file" in result and "refused" not in result, result
        measurement = geometry.read(output / result["file"], *valid[case])
        assert verified.setdefault(case, measurement) == measurement, (case, measurement)
    print(case, measurement["volume_mm3"])
assert verified.keys() == valid.keys()
(output / "geometry.json").write_text(json.dumps(verified, indent=2, allow_nan=False))
print("Chromium", report["chromium"], "OCP", geometry.v.OCP.__version__,
      "worker peak observed memory bytes", max(row.get("heap", 0) for row in worker))
for title, rows in [("native process", native), ("warm worker", worker)]:
    samples = [row["ms"] for row in rows[-11:]]
    print(title, "median ms", statistics.median(samples), "max ms", max(samples))
