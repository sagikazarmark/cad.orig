"""M9.3 native corpus: CAD=/path/to/cad python3 scripts/solve9.py FRESH_DIR"""
import argparse
from copy import deepcopy
import json
import os
from pathlib import Path
import re
import subprocess


sample = Path(__file__).resolve().parents[1] / "examples/sketch/plate.json"


def save(name, value):
    path = root / f"{name}.json"
    with path.open("x", encoding="utf-8") as f:
        json.dump(value, f, indent=2, allow_nan=False)
        f.write("\n")
    return path


def run(*args, out=None, reject=False):
    inputs = {p: p.read_bytes() for p in args if isinstance(p, Path)}
    cmd = [cad, "--json", *args]
    if out:
        cmd.extend(["--out", root / out])
    p = subprocess.run(cmd, cwd=root, capture_output=True, timeout=30)
    for path, data in inputs.items():
        assert path.read_bytes() == data, (args, "modified input", path)
    assert p.returncode == int(reject), (args, p.returncode, p.stdout[-500:], p.stderr[-500:])
    if not reject:
        assert not p.stderr, (args, p.stderr[:500])
        return json.loads(p.stdout)
    assert not p.stdout and (not out or not os.path.lexists(root / out)), args
    error = json.loads(p.stderr)
    assert error["valid"] is False, error
    return next(d for d in error["diagnostics"] if d["warning"] is False)


def sketch(doc, index=1):
    return doc["parameters"]["history"][index]["op"]["sketch"]


def mm(value):
    return dict(literal=dict(unit="mm", value=value))


def parameter(doc, name, expr):
    doc["parameters"]["parameters"].append(dict(id=name, symbol=name, label=name, expr=expr))


def set_mm(doc, name, value):
    next(p for p in doc["parameters"]["parameters"] if p["id"] == name)["expr"] = mm(value)


def distance(name, start, end, axis, value):
    return dict(id=name, rule=dict(distance=dict(start=start, end=end, axis=axis, value=value)))


diameter = dict(id="by_diameter", rule=dict(diameter=dict(circle="hole", value="dia")))
radius = dict(id="by_radius", rule=dict(radius=dict(circle="hole", value="rad")))


def fixture():
    doc = json.loads(sample.read_bytes())
    assert (doc["format_version"], doc["model"], doc["model_version"]) == (1, "solid-part", 2)
    for name, value in [("height", 50), ("y", 15), ("dia", 8), ("rad", 4),
                        ("other_width", 81), ("other_height", 51)]:
        parameter(doc, name, mm(value))
    parameter(doc, "x", dict(binary=dict(operator="sub", left=dict(ref=dict(id="width")), right=mm(12))))
    s = sketch(doc)
    # Keep the fixed datum at the origin. Displace every other seed so
    # even the first solve must move both coordinates of B, C and D.
    s["points"][1].update(u=79, v=3)
    s["points"][2].update(u=81, v=48)
    s["points"][3].update(u=2, v=47)
    s["constraints"] = [
        dict(id="pin_a", rule=dict(fixed=dict(point="a"))),
        dict(id="bottom", rule=dict(horizontal=dict(line="ab"))),
        dict(id="top", rule=dict(horizontal=dict(line="cd"))),
        dict(id="right_side", rule=dict(vertical=dict(line="bc"))),
        dict(id="left_side", rule=dict(vertical=dict(line="da"))),
        distance("drive", "a", "b", "u", "width"),
        distance("rise", "b", "c", "v", "height"),
    ]
    bore = dict(plane="xy", lines=[], points=[dict(id="origin", u=0, v=0), dict(id="center", u=61, v=13)],
                circles=[dict(id="hole", center="center", radius=3, construction=False)],
                profiles=[dict(id="cutout", edges=["hole"])], constraints=[
                    dict(id="pin_origin", rule=dict(fixed=dict(point="origin"))),
                    distance("offset_u", "origin", "center", "u", "x"),
                    distance("offset_v", "origin", "center", "v", "y"),
                    deepcopy(diameter),
                ])
    doc["parameters"]["history"].append(dict(id="bore", label="Bore", suppressed=False, op=dict(sketch=bore)))
    return doc


def solution(report, authored, positions, radii=None, freedom=0, free=None, redundant=()):
    assert type(report["freedom"]) is int and report["freedom"] == freedom, report
    assert type(report["residual_mm"]) in (int, float) and 0 <= report["residual_mm"] <= 1e-7, report
    assert report["redundant"] == list(redundant), report
    flags = {key: [False, False] for key in [*positions, *(radii or {})]}
    flags.update(free or {})
    assert report["free"] == flags, report
    assert all(type(v) is bool for pair in report["free"].values() for v in pair)
    # Compare every scalar to an independent drawing, then put the seeds
    # back and require identical IDs, order, rules, topology and metadata.
    solved = deepcopy(report["sketch"])
    for kind, targets, axes in [("points", positions, ("u", "v")), ("circles", radii or {}, ("radius",))]:
        assert {obj["id"] for obj in solved[kind]} == targets.keys()
        for obj, seed in zip(solved[kind], authored[kind], strict=True):
            for axis, want in zip(axes, targets[obj["id"]], strict=True):
                assert type(obj[axis]) in (int, float) and abs(obj[axis] - want) <= 1e-7, (obj, axis, want)
                obj[axis] = seed[axis]
    assert solved == authored, solved


def inspect(name, doc, *, saved=False):
    path = root / f"{name}.json" if saved else save(name, doc)
    assert json.loads(path.read_bytes()) == doc
    assert run("validate", path) == {"valid": True, "diagnostics": []}
    info = run("solid", "explain", path)
    assert run("solid", "explain", path) == info, name
    assert info["kernel_calls"] == 0 and info["evaluated"] == [], name
    plan = info["plan"]
    authored = {f["id"]: f["op"]["sketch"] for f in doc["parameters"]["history"] if "sketch" in f["op"]}
    assert plan["active"] == ["block"] and plan["sketches"] == authored, name
    assert plan["solutions"].keys() == authored.keys(), name
    cases["accepted"][name] = plan["solutions"]
    return plan


def plate(name, doc, width=80, *, saved=False, floating=False, duplicate=False,
          center=(68, 15), hole_radius=4, free=None, redundant=()):
    plan = inspect(name, doc, saved=saved)
    assert plan["values"]["width"] == ["mm", width] and plan["values"]["x"] == ["mm", width - 12]
    h = 47 if floating else 50
    solution(plan["solutions"]["outline"], sketch(doc),
             dict(a=(0, 0), b=(width, 0), c=(width, h), d=(0, h)),
             freedom=int(floating), free=dict(c=[False, True], d=[False, True]) if floating else {},
             redundant=["repeat_width"] if duplicate else [])
    solution(plan["solutions"]["bore"], sketch(doc, 2), dict(origin=(0, 0), center=center),
             dict(hole=(hole_radius,)), freedom=sum(sum(pair) for pair in (free or {}).values()),
             free=free, redundant=redundant)
    return plan


def reject(name, doc, code, *participants):
    path = save(name, doc)
    d = run("validate", path, reject=True)
    assert d == run("solid", "explain", path, reject=True), name
    assert d["code"] == code and d["message"] and isinstance(d["path"], str), d
    if participants:
        ids = {c["id"] for f in doc["parameters"]["history"] if "sketch" in f["op"]
               for c in f["op"]["sketch"]["constraints"]}
        reported = [word for word in re.findall(r"\w+", d["message"]) if word in ids]
        assert sorted(reported) == sorted(participants), d
    cases["rejected"][name] = d
    return d


def variations(doc):
    floating = deepcopy(doc)
    sketch(floating)["constraints"].pop()
    bore = sketch(floating, 2)
    bore["points"][1].update(u=68, v=15)
    bore["circles"][0]["radius"] = 4
    bore["constraints"] = bore["constraints"][:1]
    plate("free", floating, floating=True, free=dict(center=[True, True], hole=[True, False]))

    radial = deepcopy(doc)
    bore = sketch(radial, 2)
    bore["constraints"][-1] = deepcopy(radius)
    plate("radius", radial)
    bore["constraints"].pop()
    plate("free-radius", radial, hole_radius=3, free=dict(hole=[True, False]))
    bore["constraints"].pop()
    plate("free-v", radial, center=(68, 13), hole_radius=3, free=dict(center=[False, True], hole=[True, False]))

    # Check the residual in diameter units. Halving the second target
    # before comparing would incorrectly accept the larger discrepancy.
    near = deepcopy(doc)
    sketch(near, 2)["constraints"].insert(-1, deepcopy(radius))
    set_mm(near, "dia", 8.00000005)
    plan = plate("near", near, redundant=["by_diameter"])
    assert abs(plan["solutions"]["bore"]["residual_mm"] - 5e-8) < 1e-12
    set_mm(near, "dia", 8.00000015)
    reject("diameter-tolerance", near, "sketch.conflict", "by_radius", "by_diameter")

    negative = deepcopy(doc)
    for axis, value in [("u", -32), ("v", -17)]:
        parameter(negative, f"neg_{axis}", mm(value))
    rules = sketch(negative, 2)["constraints"]
    rules[1:3] = [distance(f"offset_{axis}", "center", "origin", axis, f"neg_{axis}") for axis in "uv"]
    plate("negative", negative, center=(32, 17))
    for i, axis in enumerate("uv", 1):
        wrong = deepcopy(negative)
        sketch(wrong, 2)["constraints"][i]["rule"]["distance"].update(start="origin", end="center")
        reject(f"branch-{axis}", wrong, "sketch.branch", f"offset_{axis}")
    collapsed = deepcopy(doc)
    set_mm(collapsed, "width", 12)
    reject("branch-zero", collapsed, "sketch.branch", "offset_u")

    # A and B have identical authored U. Earlier rules determine a tiny
    # *negative* A→B offset. Its sign matters even at 8e-8 mm residual.
    tiny = deepcopy(doc)
    parameter(tiny, "tiny", mm(4e-8))
    parameter(tiny, "shift", mm(9.99999996))
    s = sketch(tiny)
    s["points"][1]["u"] = 0
    s["points"][2]["u"] = -10
    s["constraints"] = [
        dict(id="pin_c", rule=dict(fixed=dict(point="c"))),
        distance("ca_drive", "c", "a", "u", "size"),
        distance("cb_drive", "c", "b", "u", "shift"),
        distance("tiny_drive", "a", "b", "u", "tiny"),
    ]
    reject("tiny-reversal", tiny, "sketch.branch", "tiny_drive")
    set_mm(tiny, "tiny", 0)
    aligned = inspect("zero-with-residual", tiny)["solutions"]["outline"]
    assert aligned["freedom"] == 4 and aligned["redundant"] == ["tiny_drive"]
    assert abs(aligned["residual_mm"] - 4e-8) < 1e-14
    assert abs(aligned["sketch"]["points"][1]["u"] + 4e-8) < 1e-14
    parameter(tiny, "adjacent", mm(-2e-8))
    s["points"][3]["u"] = -2e-8
    s["constraints"].append(distance("adjacent_drive", "a", "d", "u", "adjacent"))
    incident = inspect("incident-drive", tiny)["solutions"]["outline"]
    assert incident["freedom"] == 3 and incident["redundant"] == ["tiny_drive"]
    assert incident["sketch"]["points"][3]["u"] == -2e-8
    assert abs(incident["residual_mm"] - 4e-8) < 1e-14

    duplicate = deepcopy(doc)
    sketch(duplicate)["constraints"].append(distance("repeat_width", "a", "b", "u", "width"))
    sketch(duplicate, 2)["constraints"].append(radius)
    plate("redundant", duplicate, duplicate=True, redundant=["by_radius"])
    inconsistent = deepcopy(duplicate)
    set_mm(inconsistent, "rad", 5)
    reject("circle-conflict", inconsistent, "sketch.conflict", "by_diameter", "by_radius")
    sketch(duplicate)["constraints"].append(distance("wrong_width", "a", "b", "u", "other_width"))
    reject("direct", duplicate, "sketch.conflict", "drive", "wrong_width")
    sketch(duplicate)["constraints"].append(distance("wrong_height", "b", "c", "v", "other_height"))
    reject("simultaneous", duplicate, "sketch.conflict", "drive", "wrong_width", "rise", "wrong_height")
    indirect = deepcopy(doc)
    sketch(indirect)["constraints"].append(distance("across", "d", "c", "u", "other_width"))
    reject("indirect", indirect, "sketch.conflict", "drive", "left_side", "right_side", "across")
    for version in (1, 3):
        reject(f"v{version}", dict(doc, model_version=version), "model.version")


def maximum(doc):
    # Four independent 32-scalar, 48-row systems. A fixed datum and 15
    # coincident pairs exhaust the rank; eight more pairs close cycles.
    full = deepcopy(doc)
    history = full["parameters"]["history"]
    del history[1:]
    for i in range(4):
        points = [dict(id=f"p{i}_{j}", u=j, v=i+j) for j in range(16)]
        rules = [dict(id=f"pin{i}", rule=dict(fixed=dict(point=f"p{i}_0")))]
        for j in range(1, 24):
            start, end = (j-1, j) if j <= 15 else (0, j-8)
            pair = dict(start=f"p{i}_{start}", end=f"p{i}_{end}")
            rules.append(dict(id=f"join{i}_{j}", rule=dict(coincident=pair)))
        grid = dict(plane="xy", points=points, lines=[], circles=[], constraints=rules, profiles=[])
        history.append(dict(id=f"grid{i}", label="Grid", suppressed=False, op=dict(sketch=grid)))
    plan = inspect("maximum", full)
    for i in range(4):
        solution(plan["solutions"][f"grid{i}"], sketch(full, i+1), {f"p{i}_{j}": (0, i) for j in range(16)},
                 redundant=[f"join{i}_{j}" for j in range(16, 24)])
    grid["constraints"].append(distance("excess", "p3_0", "p3_1", "u", "size"))
    reject("over-limit", full, "budget.sketch")
    # The last two scalar rows conflict through the entire chain. Their
    # witness must include each coincident rule only once and omit the pin.
    grid["constraints"][-2:] = [distance(f"last_{axis}", "p3_0", "p3_15", axis, "size") for axis in "uv"]
    reject("maximum-conflict", full, "sketch.conflict", "last_u", "last_v",
           *(f"join3_{j}" for j in range(1, 16)))


def batch(revision, *edits):
    return dict(expected_revision=revision, action=dict(batch=dict(edits=edits)))


def edits(doc, initial):
    source = root / "plate.json"
    widen = batch(0, dict(formula=dict(id="width", text="100mm")))
    wide = deepcopy(doc)
    set_mm(wide, "width", 100)
    bad = deepcopy(sketch(doc))
    bad["constraints"].append(distance("across", "d", "c", "u", "other_width"))
    invalid = batch(0, dict(rename=dict(id="outline", label="Discard")),
                    dict(properties=dict(id="outline", op=dict(sketch=bad))))
    d = run("solid", "apply", source, save("invalid", invalid), out="invalid", reject=True)
    indirect = cases["rejected"]["indirect"]
    assert d == dict(indirect, message="Command 0: " + indirect["message"]), d
    assert plate("plate", doc, saved=True) == initial
    applied = run("solid", "apply", source, save("widen", widen), out="widen")
    assert applied["accepted"] == 1 and applied["saved"] == "design.json"
    final = plate("widen/design", wide, 100, saved=True, center=(88, 15))
    assert final["signature"] == initial["signature"]

    def replay(name, commands, reject=False):
        return run("solid", "replay", save(name, commands), "--source", source, "--evaluate",
                   out=name, reject=reject)

    failure = replay("rollback", [widen, dict(invalid, expected_revision=1)], reject=True)
    assert failure["code"] == "sketch.conflict" and failure["message"].startswith("Command 1:"), failure
    undo = dict(expected_revision=1, action="undo")
    redo = dict(expected_revision=2, action="redo")
    replay("undo", [widen, undo])
    assert plate("undo/design", doc, saved=True) == initial
    commands = [widen, undo, redo]
    result = replay("redo", commands)
    assert result["accepted"] == 3 and result["saved"] == "design.json" and len(result["changes"]) == 3
    for i, row in enumerate(result["changes"], 1):
        assert row["revision"] == i and row["affected"] == ["bore", "outline", "width", "x"], row
        assert not row["geometry_changed"] and row["signature"] == initial["signature"], row
        assert abs(row["build"]["Ok"] - 1000) <= 0.001, row
    assert replay("repeat", commands) == result
    for name in ("redo", "repeat"):
        assert (root / name / "design.json").read_bytes() == (root / "widen/design.json").read_bytes()
        assert plate(f"{name}/design", wide, 100, saved=True, center=(88, 15)) == final
    cases["replay"] = result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    root = parser.parse_args().directory.absolute()
    if not __debug__ or not os.environ.get("CAD"):
        parser.error("require assertions and CAD=/path/to/cad")
    cad = Path(os.environ["CAD"]).resolve(strict=True)
    root.mkdir(parents=True)
    cases = dict(accepted={}, rejected={})
    doc = fixture()
    initial = plate("plate", doc)
    variations(doc)
    maximum(doc)
    edits(doc, initial)
    print("M9.3 CLI checks passed:", save("cases", cases))
