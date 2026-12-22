"""Recheck both live and recorded samples. Keep restored startups separate."""
import json
from pathlib import Path
import sys


def verify(root):
    def read(name):
        return json.loads((root / (name + ".json")).read_text())

    lengths = read("lengths")
    assert len(lengths) == 241 and 0 < lengths[11] < lengths[0]
    assert lengths == [lengths[0]] + ([lengths[0]] * 10 + [lengths[11], lengths[0]]) * 20
    for mode in ("sequential", "periodic", "control", "compaction"):
        data = read(mode)
        rows = [r for r in data if r["phase"] == "settled"]
        expected = range(2500, 120001, 2500) if mode == "compaction" else range(500, 10001, 500)
        assert [r["i"] for r in rows] == list(expected)
        restarts = list(range(2500, 10001, 2500)) if mode == "periodic" else [expected[-1]]
        for phase in ("idle", "restart"):
            assert [r["i"] for r in data if r["phase"] == phase] == restarts
        assert all(r["revision"] == r["writes"] + 1 == 1 + 12*r["i"]//500 for r in data)
        assert all((r["stored"], r["previous"]) == (lengths[0], lengths[11]) for r in data)
        assert all(r["db"] > 0 and r["heap"] > 0 for r in data)
        if mode == "compaction":
            drops = [b["writes"] for a, b in zip(rows, rows[1:]) if b["db"] < a["db"]]
            print("Storage-only usage drops at writes:", drops)
        if mode in ("sequential", "periodic"):
            for k in ("frames", "uploads", "worker", "resident", "entries", "requests"):
                assert len({r[k] for r in data}) == 1, (mode, k)
            for local in (False, True):
                batch = [r for r in rows if (r["generation"] > 1) == local]
                if not batch:
                    continue
                assert max(r["live"] for r in batch) - min(r["live"] for r in batch) < 65536
                assert max(r["blocks"] for r in batch) - min(r["blocks"] for r in batch) < 256
                assert all(r["dom"] == batch[1]["dom"] for r in batch[1:])
                print(mode, "restored" if local else "loose", "live bytes/blocks",
                      [(r["live"], r["blocks"]) for r in (batch[0], batch[-1])])
        print(mode, "heap/db", [(r["heap"], r["db"]) for r in (rows[0], rows[-1], data[-1])])


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Require assertions")
    verify(Path(sys.argv[1]))
