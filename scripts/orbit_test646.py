"""Negative controls for orbit646.py. Mutates copies in memory only."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys

from orbit646 import audit, compare


def reject(name, check):
    try:
        with redirect_stdout(StringIO()):
            check()
    except AssertionError:
        print("rejected", name)
        return
    raise AssertionError(f"accepted corrupted evidence: {name}")


def controls(root, version):
    read = lambda key: (root / key).read_bytes()
    with redirect_stdout(StringIO()):
        compare(read, version)  # A valid timing HOLD is still valid evidence.
    prefix = f"timed{version}/"
    source = prefix + "wgpu.out"
    raw = read(source)
    line, = [l for l in raw.splitlines() if l.startswith(b'{"backend"')]
    data = json.loads(line)
    held, _ = audit(data)

    def changed(key, value):
        reject(key, lambda: compare(lambda k: value if k == key else read(k), version))

    for key, value in [
        ("activeP95", -1), ("captured", False), ("activeIntervals", 0),
        ("inputs", data["inputs"][1:]), ("submits", data["submits"][:-1]),
        ("orbitMs", dict(data["orbitMs"], worst=-1)),
        ("selectionMs", dict(data["selectionMs"], p95=-1)),
        ("orbitInputMs", dict(data["orbitInputMs"], n=720)),
    ]:
        reject(key, lambda: audit(dict(data, **{key: value})))
    changed(source, raw.replace(b"reload and local-only checks passed", b"incomplete"))
    changed(prefix + "runs", read(prefix + "runs").replace(
        f" wgpu {int(held)}\n".encode(), f" wgpu {int(not held)}\n".encode()))
    reverse = f"logs/r{version}-runs"
    changed(reverse, read(reverse).replace(b"-reverse-wgpu", b"-wrong-order"))
    if version >= 17:
        for key, value in [("losses", [123]), ("uploadDelta", 1), ("visible", False),
                           ("focused", False), ("headed", True), ("adapter", "mismatch"), ("dpr", 2)]:
            corrupted = json.dumps(dict(data, **{key: value}), separators=(",", ":")).encode()
            changed(source, raw.replace(line, corrupted))


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 3:
        sys.exit("python3 -B scripts/orbit_test646.py RUN_DIRECTORY VERSION")
    controls(Path(sys.argv[1]), int(sys.argv[2]))
