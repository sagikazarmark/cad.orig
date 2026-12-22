"""Cold subprocess wall time, Rust warm samples, and restart controls."""
import json
import subprocess
import time
from pathlib import Path

root = Path("results")
native = root / "native"
root.mkdir(exist_ok=True)


def run(*args):
    return subprocess.check_output(["target/native/release/m6", *args], text=True)


cold = []
for _ in range(20):
    t = time.perf_counter_ns()
    size = int(run("cold"))
    cold.append((time.perf_counter_ns() - t) // 1000)
    assert size > 84

probe = json.loads(run("probe"))
result = json.loads(run("bench", "fixtures/plate.json", native, "20"))
replay = json.loads(run("bench", native / "base.json", root / "replay", "1"))
run("reopen", native / "edited.json", root / "reopen.stl")
assert (root / "reopen.stl").read_bytes() == (native / "plate-undo-cut.stl").read_bytes()
for file in native.glob("*.stl"):
    assert file.read_bytes() == (root / "replay" / file.name).read_bytes()
result.update(probe=probe, cold_us=cold, restart_rows=len(replay["rows"]))
(root / "native.json").write_text(json.dumps(result, separators=(",", ":")) + "\n")
print("native", len(result["rows"]), "samples; restart passed", probe)
