"""Reproduce the picking table from a release run."""
import csv
import sys
from itertools import groupby
from pathlib import Path
from statistics import median

with Path(sys.argv[1]).open() as source:
    for (layout, size), rows in groupby(
        csv.DictReader(source), lambda r: (r["layout"], r["triangles"])
    ):
        data = list(rows)
        assert len(data) == 100 and all(r["equal"] == "true" for r in data)
        first = data[0]
        hits = sum(r["hit"] == "true" for r in data)
        build_ms = int(first["build_ns"]) / 1e6
        print(
            f"| {size} | {layout} | {first['instances']} | {hits} | {build_ms:.3f} "
            f"| {first['index_bytes']} |",
            end="",
        )
        for key in ["linear_ns", "bvh_ns"]:
            us = sorted(int(r[key]) / 1000 for r in data)
            print(f" {median(us):.3f} / {us[94]:.3f} |", end="")
        hit_us = [int(r["bvh_ns"]) / 1000 for r in data if r["hit"] == "true"]
        print(f" {median(hit_us):.3f} |")
