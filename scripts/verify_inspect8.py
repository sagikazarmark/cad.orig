"""Verify view independence at matched export positions with fresh workers."""
import argparse
import json
from pathlib import Path
from zipfile import ZipFile

import lib3mf
import verify1 as v


def read(path, wrapper):
    with ZipFile(path) as z:
        report, points = v.verify(z, wrapper)
        members = {k: z.read(k) for k in z.namelist()}
    return report, points, members


def check(directory, wrapper):
    checks = {}
    controls = {}
    for mode in ("control", "desktop", "narrow"):
        before = None
        for position in ("before", "after"):
            name = f"{mode}-{position}"
            report, points, members = read(directory / f"{name}.zip", wrapper)
            assert report["design"]["model"] == "enclosure"
            assert report["dimensions"] == dict(slots=9, paired_holes=4, lip_gap_mm=.25, cutout=False)
            base, lid = report["assembly"]
            v.close(base["bounds_mm"], (0, 0, 0, 96, 64, 29.6))
            v.close(lid["bounds_mm"], (0, 0, 26.6, 96, 64, 32))
            if before is not None:
                # OCCT's generated assembly identifiers advance within one worker.
                # Keep the original bytes and require exact STEP at the same ordinal.
                assert members.keys() == before.keys()
                assert all(data == before[k] for k, data in members.items() if k != "assembly.step")
            before = members.copy()
            manifest = json.loads(members.pop("manifest.json"))
            timings = manifest.pop("timings_ms")
            assert set(timings) == {"validation", "solid", "mesh", "packet", "total"}
            reference = controls.setdefault(position, (members, manifest, report, points))
            assert (members, manifest) == reference[:2], name
            delta = v.compare(reference[2], report, reference[3], points)
            assert not any(delta.values())
            checks[name] = dict(assembly=report["assembly"], delta_mm=delta)
    if (directory / "devices.zip").exists():
        report, _, _ = read(directory / "devices.zip", wrapper)
        assert report["design"]["model"] == "nuc-rackmount"
        assert report["references"] == ["nuc7", "nuc8"]
        assert [p["part"] for p in report["assembly"]] == ["left", "right"]
        assert [p["part"] for p in report["plate"]] == ["left", "right"]
        checks["devices"] = report
    return checks


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("app", choices=["customizer", "cad-studio"])
    args = parser.parse_args()
    if not __debug__:
        parser.error("verification requires Python assertions")
    wrapper = lib3mf.get_wrapper()
    checks = check(args.directory, wrapper)
    assert ("devices" in checks) == (args.app == "customizer")
    with (args.directory / "geometry.json").open("x") as f:
        json.dump(checks, f, indent=2, allow_nan=False)
    print(args.app, len(checks), "bundles verified, matched STEP and print files")
