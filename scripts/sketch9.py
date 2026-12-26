"""M9.1 CLI integration checks: CAD=/path/to/cad python3 scripts/sketch9.py FRESH_DIR"""
import argparse
from copy import deepcopy
import json
import os
from pathlib import Path
import subprocess


sample = Path(__file__).resolve().parents[1] / "examples/sketch/plate.json"


def load(path):
    return json.loads(path.read_bytes())


def save(name, value):
    path = root / f"{name}.json"
    with path.open("x", encoding="utf-8") as f:
        # Raw strings preserve duplicate keys and out-of-range number tokens.
        f.write(value if isinstance(value, str) else json.dumps(value, indent=2, allow_nan=False))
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
    d = next(d for d in error["diagnostics"] if d["warning"] is False)
    assert d["code"] and d["message"] and isinstance(d["path"], str), error
    return d


def validate(path):
    assert run("validate", path) == {"valid": True, "diagnostics": []}, path


def inspect(path, expected):
    assert load(path) == expected, path
    validate(path)
    info = run("solid", "explain", path)
    assert info["kernel_calls"] == 0 and info["evaluated"] == [], info
    plan = info["plan"]
    sketches = {f["id"]: f["op"]["sketch"] for f in expected["parameters"]["history"]
                if "sketch" in f["op"]}
    assert plan["sketches"] == sketches and plan["active"] == ["block"], plan
    for name, data in sketches.items():
        rules = [next(iter(c["rule"].values())) for c in data["constraints"]]
        deps = sorted({r["value"] for r in rules if "value" in r})
        assert plan["dependencies"][name] == deps, plan
        assert name in plan["order"], plan
        assert all(plan["order"].index(dep) < plan["order"].index(name) for dep in deps)
    return info


def batch(revision, *edits):
    return {"expected_revision": revision, "action": {"batch": {"edits": edits}}}


def replay(name, source, commands, reject=False):
    transcript = save(name, commands)
    return run("solid", "replay", transcript, "--source", source, "--evaluate",
               out=name, reject=reject)


def width(doc):
    return next(p for p in doc["parameters"]["parameters"] if p["id"] == "width")


def sketch(doc):
    return doc["parameters"]["history"][1]["op"]["sketch"]


def edits(source, doc):
    initial = inspect(source, doc)
    plan = initial["plan"]
    assert plan["values"]["size"] == ["mm", 10] and plan["values"]["width"] == ["mm", 80]
    assert sketch(doc)["constraints"][0]["rule"]["distance"]["value"] == "width"
    wide = deepcopy(doc)
    width(wide)["expr"] = {"literal": {"value": 96, "unit": "mm"}}
    changed = deepcopy(wide)
    sketch(changed)["plane"] = "xz"
    sketch(changed)["points"][2]["v"] += 0.125
    renamed = deepcopy(changed)
    renamed["parameters"]["history"][1]["label"] = "Mounting outline"
    # A construction line and a circle profile coexist on a second datum.
    guide = dict(id="guide", label="Guide", suppressed=False, op=dict(sketch=dict(
        plane="yz", points=[dict(id="p", u=-1, v=0), dict(id="q", u=1, v=0)],
        lines=[dict(id="pq", start="p", end="q", construction=True)],
        circles=[dict(id="hole", center="p", radius=5, construction=False)],
        constraints=[dict(id="dia", rule=dict(diameter=dict(circle="hole", value="size")))],
        profiles=[dict(id="bore", edges=["hole"])])))
    both = deepcopy(renamed)
    both["parameters"]["history"].append(guide)
    deleted = deepcopy(renamed)
    deleted["parameters"]["history"].pop()
    steps = [
        ("width", batch(0, {"formula": {"id": "width", "text": "96mm"}}),
         wide, ["outline", "width"]),
        ("properties", batch(1, {"properties": {"id": "outline", "op": {"sketch": sketch(changed)}}}),
         changed, ["outline"]),
        ("rename", batch(2, {"rename": {"id": "outline", "label": "Mounting outline"}}), renamed, []),
        ("insert", batch(3, {"insert": {"feature": guide}}), both, ["guide"]),
        ("delete", batch(4, {"delete": {"id": "guide"}}), renamed, ["guide"]),
        ("undo", {"expected_revision": 5, "action": "undo"}, both, ["guide"]),
        ("redo", {"expected_revision": 6, "action": "redo"}, renamed, ["guide"]),
        ("remove-outline", batch(7, {"delete": {"id": "outline"}}), deleted, ["outline"]),
        ("restore-outline", {"expected_revision": 8, "action": "undo"}, renamed, ["outline"]),
    ]
    commands, previous = [], []
    for name, command, expected, affected in steps:
        commands.append(command)
        result = replay(name, source, commands)
        assert result["accepted"] == len(commands) and result["saved"] == "design.json", result
        rows = result["changes"]
        assert rows[:-1] == previous, name
        previous = rows
        last = rows[-1]
        assert last["revision"] == len(commands) and last["affected"] == affected, last
        assert not last["geometry_changed"] and last["signature"] == plan["signature"], last
        assert abs(last["build"]["Ok"] - 1000) < 1e-6, last
        if len(commands) == 1:
            assert last["work"]["evaluated"] == ["block"] and last["work"]["kernel_calls"] > 0
        else:
            assert last["work"] == {"evaluated": [], "kernel_calls": 0}, last
        reopened = inspect(root / name / "design.json", expected)
        assert reopened["plan"]["values"]["width"] == ["mm", 96]
        assert reopened["plan"]["signature"] == last["signature"]
        assert reopened["frames"] == initial["frames"]
    assert replay("repeat", source, commands) == result
    for before, after in [("insert", "undo"), ("rename", "delete"), ("rename", "redo"),
                          ("rename", "restore-outline"), ("restore-outline", "repeat")]:
        assert (root / before / "design.json").read_bytes() == (root / after / "design.json").read_bytes()
    # Reopen the last saved revision as a fresh source and actually change the root.
    resized = replay("resize", root / "repeat/design.json",
                     [batch(0, {"formula": {"id": "size", "text": "12mm"}})])
    row, = resized["changes"]
    assert row["affected"] == ["block", "size"] and row["geometry_changed"], row
    assert row["signature"] != plan["signature"] and abs(row["build"]["Ok"] - 1728) < 1e-6
    cases["history"] = result
    cases["resize"] = resized

    bad = deepcopy(sketch(doc))
    bad["lines"][0]["start"] = "missing"
    invalid = batch(1, {"rename": {"id": "outline", "label": "Discard"}},
                    {"properties": {"id": "outline", "op": {"sketch": bad}}})
    d = replay("rollback", source, [commands[0], invalid], reject=True)
    assert d["code"] == "sketch.line" and d["message"].startswith("Command 1:"), d
    cases["rollback"] = d
    duplicate = duplicate_plane([commands[0], commands[1]], "xz")
    d = replay("duplicate-command", source, duplicate, reject=True)
    assert d["code"] == "doc.duplicate" and d["path"].endswith("/sketch/plane"), d
    cases["duplicate-command"] = d
    d = replay("delete-driver", source, [batch(0, {"delete": {"id": "width"}})], reject=True)
    assert d["code"] == "param.missing", d
    cases["delete-driver"] = d
    reuse = batch(5, {"insert": {"feature": dict(guide, id="another")}})
    d = replay("reserved-id", source, commands[:5] + [reuse], reject=True)
    assert d["code"] == "edit.id" and d["path"] == "/action/batch/edits/0/insert/feature/op/sketch", d
    cases["reserved-id"] = d


def duplicate_plane(value, plane):
    key = f'"plane": "{plane}"'
    raw = json.dumps(value)
    assert raw.count(key) == 1
    return raw.replace(key, key + r', "pl\u0061ne": "yz"')


def rejected(name, doc, *codes):
    path = save(name, doc)
    d = run("validate", path, reject=True)
    assert run("solid", "explain", path, reject=True) == d, name
    assert d["code"] in codes, (name, codes, d)
    cases[name] = d
    return path


def malformed(doc):
    rejected("duplicate-key", duplicate_plane(doc, "xy"), "doc.duplicate")
    overflow = deepcopy(doc)
    sketch(overflow)["points"][0]["u"] = "overflow"
    # Native JSON decoding can reject overflow before the finite-value check.
    rejected("nonfinite", json.dumps(overflow).replace('"overflow"', "1e400"), "invalid_json", "value.range")
    for name, code, change in [
        ("missing-plane", "value.type", lambda s: s.pop("plane")),
        ("unknown-plane", "value.type", lambda s: s.update(plane="camera")),
        ("tagged-plane", "doc.encoding", lambda s: s.update(plane={"xy": None})),
        ("positional-point", "doc.encoding", lambda s: s.update(points=[["a", 0, 0], *s["points"][1:]])),
        ("unknown-field", "value.type", lambda s: s["points"][0].update(selected=True)),
        ("unknown-rule", "value.type", lambda s: s["constraints"][0].update(rule={"spline": {}})),
        ("unknown-axis", "value.type", lambda s: s["constraints"][0]["rule"]["distance"].update(axis="x")),
        ("duplicate-point", "doc.id", lambda s: s["points"].append(s["points"][0])),
        ("duplicate-line", "doc.id", lambda s: s["lines"].append(s["lines"][0])),
        ("duplicate-constraint", "doc.id", lambda s: s["constraints"].append(s["constraints"][0])),
        ("duplicate-profile", "doc.id", lambda s: s["profiles"].append(s["profiles"][0])),
        ("parameter-collision", "doc.id", lambda s: s["profiles"][0].update(id="size")),
        ("far-point", "sketch.point", lambda s: s["points"][0].update(u=-1000.001)),
        ("missing-point", "sketch.line", lambda s: s["lines"][0].update(end="absent")),
        ("self-line", "sketch.line", lambda s: s["lines"][0].update(end="a")),
        ("small-radius", "sketch.circle", lambda s: s["circles"].append(
            dict(id="circle", center="a", radius=0.049, construction=False))),
        ("missing-edge", "sketch.profile", lambda s: s["profiles"][0].update(edges=["absent"])),
        ("repeated-edge", "sketch.profile", lambda s: s["profiles"][0]["edges"].append("ab")),
        ("construction-edge", "sketch.profile", lambda s: s["lines"][0].update(construction=True)),
        ("wrong-entity", "sketch.constraint", lambda s: s["constraints"][0]["rule"]["distance"].update(start="ab")),
        ("missing-driver", "param.missing", lambda s: s["constraints"][0]["rule"]["distance"].update(value="absent")),
    ]:
        bad = deepcopy(doc)
        change(sketch(bad))
        rejected(name, bad, code)
    for unit in ("deg", "scalar"):
        bad = deepcopy(doc)
        width(bad)["expr"]["literal"]["unit"] = unit
        rejected(f"unit-{unit}", bad, "param.units")
    bad = deepcopy(doc)
    width(bad)["expr"]["literal"]["value"] = 2001
    rejected("distance-range", bad, "sketch.dimension")
    bad = deepcopy(doc)
    width(bad)["expr"] = {"ref": {"id": "width"}}
    rejected("driver-cycle", bad, "graph.cycle")
    bad = deepcopy(doc)
    bad["parameters"]["history"][1]["id"] = "block"
    rejected("duplicate-feature", bad, "doc.id")
    bad = deepcopy(doc)
    bad["parameters"]["history"][1]["op"] = {"drawing": sketch(bad)}
    rejected("unknown-operation", bad, "value.type")
    for feature, role in [("outline", "sketch"), ("outline", "solid"), ("block", "sketch")]:
        bad = deepcopy(doc)
        bad["parameters"]["root"] = dict(id=feature, role=role)
        rejected(f"root-{feature}-{role}", bad, "root.invalid")
    for feature, role, code in [("outline", "solid", "port.type"), ("outline", "sketch", "port.type"),
                                ("move", "solid", "graph.cycle")]:
        bad = deepcopy(doc)
        link = dict(id=feature, role=role)
        move = dict(input=link, x="size", y="size", z="size")
        bad["parameters"]["history"].append(dict(
            id="move", label="Move", suppressed=False, op=dict(translate=move)))
        rejected(f"translate-{feature}-{role}", bad, code)
    # Cutters normally permit collections, but cannot take sketch outputs.
    bad = deepcopy(doc)
    cut = dict(target=bad["parameters"]["root"], cutters=[dict(id="outline", role="sketch")])
    bad["parameters"]["history"].append(dict(
        id="cut", label="Cut", suppressed=False, op=dict(difference=cut)))
    rejected("sketch-cutter", bad, "port.type")
    bad["parameters"]["history"][-1]["suppressed"] = True
    rejected("sketch-bypassed-cutter", bad, "port.type")
    pattern = dict(input=dict(id="outline", role="sketch"), pitch_x="size", pitch_y="size",
                   count_x="count", count_y="count")
    bad["parameters"]["parameters"].append(dict(id="count", symbol="count", label="Count",
        expr=dict(literal=dict(unit="scalar",value=2))))
    bad["parameters"]["history"][-1].update(suppressed=False, op=dict(rectangular_pattern=pattern))
    rejected("sketch-pattern", bad, "port.type")


def budgets(doc):
    complete = deepcopy(doc)
    s = sketch(complete)
    s["circles"].append(dict(id="circle", center="a", radius=10, construction=True))
    s["points"].append(dict(id="anchor", u=0, v=0))
    for tag, args in [
        ("fixed", dict(point="anchor")), ("coincident", dict(start="a", end="anchor")),
        ("horizontal", dict(line="ab")), ("vertical", dict(line="bc")),
        ("radius", dict(circle="circle", value="size")),
    ]:
        s["constraints"].append(dict(id=tag, rule={tag: args}))
    inspect(save("rules", complete), complete)
    s["constraints"][-1]["rule"]["radius"]["circle"] = "ab"
    rejected("radius-line", complete, "sketch.constraint")

    dense = deepcopy(doc)
    history = dense["parameters"]["history"]
    history.pop()
    for i in range(5):
        point = f"p{i}"
        constraints = [dict(id=f"c{i}_{j}", rule=dict(fixed=dict(point=point)))
                       for j in range(24 if i < 4 else 0)]
        grid = dict(plane="yz", points=[dict(id=point, u=0, v=0)], lines=[], circles=[],
                    constraints=constraints, profiles=[])
        history.append(dict(id=f"grid{i}", label="Grid", suppressed=False, op=dict(sketch=grid)))
    inspect(save("192-rows", dense), dense)
    grid["constraints"].append(dict(id="last", rule=dict(fixed=dict(point=point))))
    rejected("194-rows", dense, "budget.sketch")

    # Coincidence uses two scalar equations, even below the constraint count cap.
    drawing = deepcopy(doc)
    s = sketch(drawing)
    s["constraints"] = [dict(id=f"pair{i}", rule=dict(coincident=dict(start="a", end="b")))
                        for i in range(24)]
    validate(save("48-rows", drawing))
    s["constraints"].extend(sketch(doc)["constraints"])
    rejected("49-rows", drawing, "budget.sketch")

    # 16 points = 32 unknowns. One circle radius crosses the scalar limit.
    full = deepcopy(doc)
    history = full["parameters"]["history"]
    history.pop()
    for i in range(4):
        points = [dict(id=f"p{i}_{j}", u=j, v=i) for j in range(16)]
        grid = dict(plane="xy", points=points, lines=[], circles=[], constraints=[], profiles=[])
        history.append(dict(id=f"grid{i}", label="Grid", suppressed=False, op=dict(sketch=grid)))
    inspect(save("128-scalars", full), full)
    extra = deepcopy(full)
    del extra["parameters"]["history"][2:]  # Isolate the per-sketch limit.
    sketch(extra)["circles"].append(dict(id="circle", center="p0_0", radius=1, construction=False))
    rejected("33-scalars", extra, "budget.sketch")
    sketch(extra)["circles"].clear()
    sketch(extra)["points"].append(dict(id="extra", u=16, v=0))
    rejected("17-points", extra, "budget.sketch")
    grid = dict(grid, points=[dict(id="extra", u=0, v=4)])
    history.append(dict(id="grid4", label="Grid", suppressed=False, op=dict(sketch=grid)))
    rejected("130-scalars", full, "budget.sketch")


def versions(source, doc):
    assembly = dict(format_version=1, model="assembly", model_version=2, parameters=dict(
        definitions=[dict(id="plate", component=doc, reference=False)],
        instances=[dict(id="base", definition="plate", name="Plate",
                        translation=[0, 0, 0], rotation=[0, 0, 0])]))
    nested = save("assembly", assembly)
    validate(nested)
    washer = save("washer", run("defaults", "washer"))
    summary = run("project", "pack", washer, source, nested, out="mixed")
    project = root / "mixed/project.cadproject.json"
    assert summary["count"] == 3 and summary["project_version"] == 1
    assert run("project", "validate", project)["valid"]
    original = load(project)
    planned = load(sample.parents[1] / "prepare-a1.cadproject.json")
    assert planned["project_version"] == 2
    planned["documents"].extend(original["documents"][1:])
    assert run("project", "validate", save("planned", planned))["valid"]
    for index, expected in [(1, doc), (2, assembly)]:
        name = f"extract-{index}"
        run("project", "extract", project, original["documents"][index]["id"], out=name)
        extracted = root / name / "design.json"
        assert load(extracted) == expected
        validate(extracted)
    cube = run("defaults", "solid-part")
    assert cube["model_version"] == 2
    for version in (1, 3):
        # Also refuse a plain cube whose payload is valid under the old format.
        name = f"v{version}"
        rejected(f"{name}-cube", dict(cube, model_version=version), "model.version")
        wrong = dict(doc, model_version=version)
        path = rejected(name, wrong, "model.version")
        assert cases[name]["path"] == "/model_version"
        d = replay(f"{name}-replay", path, [batch(0, {"delete": {"id": "outline"}})], reject=True)
        assert d == cases[name], d
        bad = deepcopy(assembly)
        bad["parameters"]["definitions"][0]["component"] = wrong
        d = run("validate", save(f"{name}-assembly", bad), reject=True)
        assert (d["code"], d["path"]) == ("model.version", "/definitions/0/component/model_version"), d
        cases[f"{name}-assembly"] = d
        for index, design in [(1, wrong), (2, bad)]:
            with_plan = deepcopy(planned)
            with_plan["documents"][index].update(design=design, trashed=True)
            key = f"{name}-planned-{index}"
            path = save(key, with_plan)
            d = run("project", "validate", path, reject=True)
            assert d["code"] == "project" and "model.version" in d["message"], d
            assert d["message"].startswith(f"/documents/{index}/design"), d
            refusal = run("prepare", "export", path, "--plate", "1", out=key, reject=True)
            assert refusal == dict(d, code="prepare"), refusal
            cases[key] = d
            for trash in (False, True):
                key = f"{name}-project-{index}-{'trash' if trash else 'live'}"
                mixed = deepcopy(original)
                mixed["documents"][index].update(design=design, trashed=trash)
                path = save(key, mixed)
                d = run("project", "validate", path, reject=True)
                assert d["code"] == "project" and "model.version" in d["message"], d
                assert d["message"].startswith(f"/documents/{index}/design"), d
                assert run("project", "extract", path, mixed["active"], out=key, reject=True) == d
                cases[key] = d


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    root = parser.parse_args().directory.absolute()
    if not __debug__ or not os.environ.get("CAD"):
        parser.error("require assertions and CAD=/path/to/cad")
    cad = Path(os.environ["CAD"]).resolve(strict=True)
    root.mkdir(parents=True)
    cases = {}
    plate = load(sample)
    assert (plate["format_version"], plate["model"], plate["model_version"]) == (1, "solid-part", 2)
    assert plate["parameters"]["root"] == {"id": "block", "role": "solid"}
    source = save("plate", plate)
    edits(source, plate)
    malformed(plate)
    budgets(plate)
    versions(source, plate)
    print("M9.1 CLI checks passed:", save("cases", cases))
