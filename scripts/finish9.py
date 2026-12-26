"""M9.7 mounting plate, in mm. Run in order:

CAD=/path/to/cad python3 scripts/finish9.py FRESH_DIR
DIST=/path/to/site node scripts/finish9.mjs DIR
CAD=/path/to/cad PYTHON=/path/to/ocp-python python3 scripts/finish9.py --read DIR

cases.json indexes KEY.json worker inputs. For each accepted case, steps
lists native and retained-worker paths relative to DIR. reader, when present,
is the argument list for finish_step9.py before those paths.
"""
from copy import deepcopy
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys


def load(path):
    return json.loads(path.read_bytes())


def write(name, data):
    path = root / f"{name}.json"
    with path.open("x") as f:
        json.dump(data, f, indent=2, allow_nan=False)
    return path


def run(*args, out=None, reject=False):
    inputs = {p: p.read_bytes() for p in args if isinstance(p, Path)}
    cmd = [os.environ["CAD"], "--json", *args]
    if out:
        cmd.extend(["--out", root/out])
    p = subprocess.run(cmd, capture_output=True, timeout=40)
    assert all(path.read_bytes() == data for path, data in inputs.items()), args
    assert p.returncode == int(reject), (args, p.returncode, p.stderr[:800])
    if not reject:
        assert not p.stderr, p.stderr[:800]
        return json.loads(p.stdout)
    assert not p.stdout and (not out or not os.path.lexists(root/out)), args
    error, = json.loads(p.stderr)["diagnostics"]
    assert error["warning"] is False
    return error


def batch(revision, *edits):
    return dict(expected_revision=revision, action=dict(batch=dict(edits=edits)))


def solid(name):
    return dict(id=name, role="solid")


def history(doc):
    return doc["parameters"]["history"]


def formula(name, value):
    return dict(formula=dict(id=name, text=f"{value}mm"))


def volume(width, drilled, radius, setback):
    return 6 * (50*width - (16*math.pi if drilled else 0)
                - radius**2*(1-math.pi/4) - setback**2/2)


def geometry(row, case):
    assert abs(row["volume_mm3"] - case["volume"]) <= .001, row
    assert all(abs(a-b) <= .0001 for point, want in zip(row["bounds"], case["bounds"], strict=True)
               for a, b in zip(point, want, strict=True)), row


def accept(name, doc, width, drilled, radius=0, setback=0, *, inactive=False, repeat=False):
    path = inputs[name] = write(name, doc)
    assert run("validate", path)["valid"]
    explanation = run("solid", "explain", path)
    assert explanation["kernel_calls"] == 0
    plan = plans[name] = explanation["plan"]
    assert re.fullmatch("[0-9a-f]{64}", plan["source"])
    assert all(s["freedom"] == 0 and s["residual_mm"] <= 1e-7 for s in plan["solutions"].values())
    base = "pocket" if drilled else "plate"
    candidate = plan["selectable"][base]
    bounds = [[0, 0, 0], [width, 50, 6]]
    assert [candidate["lo"], candidate["hi"]] == bounds
    assert candidate.get("bore") == (dict(center=[width-12, 15], radius=4) if drilled else None)
    assert candidate["lineage"]["corners"] == list("abcd")
    picks = {f["id"]: f["op"]["selection"]["reference"] for f in history(doc) if "selection" in f["op"]}
    assert plan.get("selections", {}) == picks
    finishes = plan.get("finishes", {})
    assert set(finishes) == ({"round"} if radius else set()) | ({"bevel"} if setback else set())
    for key, f in finishes.items():
        fillet = key == "round"
        size, pick = ("rad", "edge_a") if fillet else ("step", "edge_c")
        target = base if fillet or not radius else "round"
        assert plan["dependencies"][key] == sorted([target, pick, size])
        assert (f["target"], f["selection"]) == (target, pick)
        assert plan["values"][size] == ["mm", radius if fillet else setback]
        assert (key in plan["active"]) == (pick in plan["active"]) == (not inactive)
        assert key not in plan["selectable"] and f["map"] == candidate
        assert f["radius"] == (radius or None) and f["setback"] == (None if fillet else setback)
        assert abs(f["volume_mm3"] - volume(width, drilled, radius, 0 if fillet else setback)) <= .001

    if inactive:
        radius = setback = 0
    output = "bevel" if setback else "round" if radius else base
    assert doc["parameters"]["root"] == solid(output) and plan["active"][-1] == output
    case = dict(width=width, drilled=drilled, radius=radius, setback=setback, bounds=bounds,
                volume=volume(width, drilled, radius, setback), repeat=repeat,
                steps=[f"{name}/parts/root.step", f"{name}/assembly.step"])
    # A fillet attests the live input for a guarded chamfer on saved C.
    # It remains outside the ordinary rectangular selection map.
    if output == "round":
        assert picks["edge_c"] == dict(lineage=candidate["lineage"], member=dict(edge="c"))
    if output in plan["selectable"] or output == "round":
        case["selection_source"] = plan["source"]
    if radius or setback:
        args = case["reader"] = ["--width", str(width)]
        if not drilled:
            args.append("--plain")
        args.extend(["--radius", str(radius)] if radius else ["--chamfer-only"])
        args.extend(["--setback", str(setback)] if setback else ["--fillet-only"])
    for app in ("customizer", "cad-studio"):
        case["steps"].append(f"{app}-{name}.step")
        if repeat:
            case["steps"].append(f"{app}-{name}-repeat.step")
    m = run("generate", path, "--format", "step,3mf", out=name)
    assert m["configuration"] == doc == load(root/name/"config.json")
    assert m == load(root/name/"manifest.json") and m["units"] == "mm"
    assert ("selection_source" in m) == ("selection_source" in case)
    assert m.get("selection_source") == case.get("selection_source")
    part, = m["parts"]
    assert part["id"] == "root" and not part["reference"] and part["triangles"] > 0
    geometry(part, case)
    printed = (root/name/"assembly.3mf").read_bytes()
    assert printed.startswith(b"PK\x03\x04") and printed == (root/name/"parts/root.3mf").read_bytes()
    if repeat:
        run("generate", path, "--format", "3mf", out=name+"-repeat")
        for stem in ("parts/root", "assembly"):
            assert (root/(name+"-repeat")/f"{stem}.3mf").read_bytes() == printed
    accepted[name] = case


def pick(key, corner):
    target = load(inputs[key])["parameters"]["root"]
    lineage = plans[key]["selectable"][target["id"]]["lineage"]
    return dict(select=dict(source=plans[key]["source"], id="edge_"+corner, label="Edge "+corner.upper(),
                            target=target, reference=dict(lineage=lineage, member=dict(edge=corner))))


def finish(key, kind):
    if kind == "fillet":
        name, edge, dim, param, driver, divisor = "round", "edge_a", "radius", "rad", "depth", 2
    else:
        name, edge, dim, param, driver, divisor = "bevel", "edge_c", "setback", "step", "dia", 4
    fields = dict(target=load(inputs[key])["parameters"]["root"], selection=dict(id=edge, role="selection"),
                  expected=plans[key]["selections"][edge])
    fields[dim] = param
    expr = dict(binary=dict(operator="div", left={"ref": dict(id=driver)},
                            right=dict(literal=dict(value=divisor, unit="scalar"))))
    parameter = dict(id=param, symbol=param, label=dim, expr=expr)
    return dict(finish=dict(source=plans[key]["source"], id=name, label=kind.title(),
                            op={kind: fields}, parameter=parameter))


def apply(name, key, edit):
    out = "apply-"+name
    result = run("solid", "apply", inputs[key], write(out, batch(0, edit)), out=out)
    assert result["accepted"] == 1
    expected = load(inputs[key])
    p = expected["parameters"]
    if "formula" in edit:
        change = edit["formula"]
        param, = [v for v in p["parameters"] if v["id"] == change["id"]]
        param["expr"] = dict(literal=dict(value=float(change["text"].removesuffix("mm")), unit="mm"))
    elif "root" in edit:
        p["root"] = edit["root"]["source"]
    else:
        f = edit.get("select") or edit["finish"]
        if "finish" in edit:
            p["parameters"].append(f["parameter"])
            p["root"] = solid(f["id"])
            op = f["op"]
        else:
            op = dict(selection=dict(target=f["target"], reference=f["reference"]))
        p["history"].append(dict(id=f["id"], label=f["label"], suppressed=False, op=op))
    saved = load(root/out/"design.json")
    assert saved == expected, name
    return saved


def replay(name, key, steps):
    commands = [dict(expected_revision=i, action=edit) if isinstance(edit, str) else batch(i, edit)
                for i, (edit, _) in enumerate(steps)]
    path = write(name, commands)
    args = ("solid", "replay", path, "--source", inputs[key], "--evaluate")
    report = run(*args, out=name)
    repeat = run(*args, out=name+"-repeat")
    assert report["accepted"] == len(steps) and repeat == report
    assert (root/name/"design.json").read_bytes() == (root/(name+"-repeat")/"design.json").read_bytes()
    assert load(root/name/"design.json") == load(inputs[steps[-1][1]])
    previous = plans[key]["signature"]
    for rev, (row, (_, state)) in enumerate(zip(report["changes"], steps, strict=True), 1):
        plan = plans[state]
        assert row["revision"] == rev and row["signature"] == plan["signature"]
        assert row["geometry_changed"] == (plan["signature"] != previous)
        assert abs(row["build"]["Ok"] - accepted[state]["volume"]) <= .001
        assert row["work"]["kernel_calls"] > 0
        required = set(plan["active"]) | set(plan.get("finishes", {}))
        assert required <= set(row["work"]["evaluated"])
        previous = plan["signature"]
    return report


def refuse(name, key, *edits, code="edit.finish", path="/action/batch/edits/0"):
    d = run("solid", "apply", inputs[key], write(name, batch(0, *edits)), out=name, reject=True)
    assert (d["code"], d["path"]) == (code, path), (name, d)
    refused[name] = d


def reject(name, doc, code, path):
    source = write(name, doc)
    d = run("validate", source, reject=True)
    assert (d["code"], d["path"]) == (code, path), (name, d)
    assert run("generate", source, "--format", "step,3mf", out=name, reject=True) == d
    assert run("solid", "explain", source, reject=True) == d
    rejected[name] = d


def exercise():
    mount = load(Path(__file__).resolve().parents[1] / "examples/sketch/mount.json")
    wide, radius, setback = formula("width", 100), formula("rad", 4), formula("step", 2.5)
    accept("mount", mount, 80, True)
    a = pick("mount", "a")
    accept("first", apply("first", "mount", a), 80, True)
    c = pick("first", "c")
    accept("picked", apply("picked", "first", c), 80, True)
    fillet = finish("picked", "fillet")
    rounded = apply("fillet-80", "picked", fillet)
    accept("fillet-80", rounded, 80, True, 3, repeat=True)
    accept("fillet-100", apply("fillet-100", "fillet-80", wide), 100, True, 3, repeat=True)
    bevel = finish("fillet-80", "chamfer")
    both = apply("both-80", "fillet-80", bevel)
    accept("both-80", both, 80, True, 3, 2, repeat=True)
    accept("both-100", apply("both-100", "both-80", wide), 100, True, 3, 2, repeat=True)
    assert plans["both-100"]["dependencies"]["rad"] == ["depth"]
    assert plans["both-100"]["dependencies"]["step"] == ["dia"]
    accept("radius", apply("radius", "both-100", radius), 100, True, 4, 2)
    accept("resized", apply("resized", "radius", setback), 100, True, 4, 2.5, repeat=True)
    only = finish("picked", "chamfer")
    accept("chamfer-80", apply("chamfer", "picked", only), 80, True, setback=2, repeat=True)
    accept("chamfer-100", apply("chamfer-100", "chamfer-80", wide), 100, True, setback=2)
    assert plans["resized"]["selections"] == plans["picked"]["selections"]
    replayed = replay("history", "mount", [
        (a, "first"), (c, "picked"), (fillet, "fillet-80"), ("undo", "picked"),
        ("redo", "fillet-80"), (bevel, "both-80"), ("undo", "fillet-80"), ("redo", "both-80"),
        (wide, "both-100"), (radius, "radius"), (setback, "resized"), ("undo", "radius"),
        ("undo", "both-100"), ("undo", "both-80"), ("redo", "both-100"), ("redo", "radius"),
        ("redo", "resized")])
    width_row, radius_row, step_row = replayed["changes"][8:11]
    assert {"edge_a", "edge_c", "round", "bevel"} <= set(width_row["affected"])
    assert set(radius_row["affected"]) == {"rad", "round", "bevel"}
    assert set(step_row["affected"]) == {"step", "bevel"}

    plain = deepcopy(mount)
    del history(plain)[2:]
    plain["parameters"]["root"] = solid("plate")
    accept("plain", plain, 80, False)
    accept("plain-a", apply("plain-a", "plain", pick("plain", "a")), 80, False)
    accept("plain-ac", apply("plain-ac", "plain-a", pick("plain-a", "c")), 80, False)
    for name, key, kind, r, s in [("plain-fillet", "plain-ac", "fillet", 3, 0),
                                  ("plain-chamfer", "plain-ac", "chamfer", 0, 2),
                                  ("plain-both", "plain-fillet", "chamfer", 3, 2)]:
        accept(name, apply(name, key, finish(key, kind)), 80, False, r, s, repeat=True)
        accept(name+"-100", apply(name+"-100", name, wide), 100, False, r, s)

    restore = dict(root=dict(source=solid("pocket")))
    hidden = apply("inactive", "both-80", restore)
    accept("inactive", hidden, 80, True, 3, 2, inactive=True)
    accept("inactive-edit", apply("inactive-edit", "inactive", radius), 80, True, 4, 2, inactive=True)
    assert plans["mount"]["signature"] == plans["inactive"]["signature"] == plans["inactive-edit"]["signature"]
    detached = replay("disconnected", "both-80", [(restore, "inactive"), (radius, "inactive-edit"),
                                                  ("undo", "inactive"), ("undo", "both-80")])

    # Each source is current at revision zero. The stale digest comes from
    # before the second pick, with the same root, shape and saved A.
    refuse("stale", "picked", finish("first", "fillet"))
    refuse("mixed", "picked", fillet, wide)
    refuse("mixed-last", "picked", wide, fillet, path="/action/batch/edits/1")
    refuse("generic", "picked", dict(insert=dict(feature=history(rounded)[-1])))
    refuse("rewire", "both-80", dict(rewire=dict(id="bevel", port="target", source=solid("pocket"))))
    changed = deepcopy(bevel["finish"]["op"])
    changed["chamfer"]["expected"]["member"] = dict(edge="b")
    refuse("properties", "both-80", dict(properties=dict(id="bevel", op=changed)))
    off_root = deepcopy(fillet)
    off_root["finish"]["op"]["fillet"]["target"] = solid("plate")
    refuse("off-root", "picked", off_root)

    fillet_path, chamfer_path = "/history/6/op/fillet", "/history/7/op/chamfer"
    for name, param, value, path in [("excessive-radius", "rad", 50, fillet_path),
                                     ("excessive-setback", "step", 50, chamfer_path),
                                     ("bore-clearance", "step", 31, chamfer_path),
                                     ("zero", "rad", 0, fillet_path)]:
        bad = deepcopy(both)
        p, = [p for p in bad["parameters"]["parameters"] if p["id"] == param]
        p["expr"] = dict(literal=dict(value=value, unit="mm"))
        reject(name, bad, "finish.size", path)
        refuse("edit-"+name, "both-80", formula(param, value), code="finish.size", path=path)
    bad = deepcopy(both)
    history(bad).pop(6)
    reject("removed-target", bad, "ref.missing", "/history/6/op")
    refuse("delete-target", "both-80", dict(delete=dict(id="round")), code="ref.missing", path="/history/6/op")
    bad = deepcopy(both)
    history(bad)[3]["suppressed"] = True
    reject("suppressed", bad, "feature.suppressed", "/history/3/op")
    for i, kind, corner, path in [(4, "fillet", "b", fillet_path), (5, "chamfer", "d", chamfer_path)]:
        bad = deepcopy(both)
        history(bad)[i]["op"]["selection"]["reference"]["member"] = dict(edge=corner)
        reject("changed-"+kind, bad, "finish.reference", path)
        # A matching witness for a different real corner must still fail.
        history(bad)[i+2]["op"][kind]["expected"]["member"] = dict(edge=corner)
        reject("wrong-"+kind, bad, "finish.reference", path)
    bad = deepcopy(hidden)
    history(bad)[5]["op"]["selection"]["reference"]["member"] = dict(edge="b")
    reject("inactive-changed", bad, "finish.reference", chamfer_path)
    reselect = dict(reselect=dict(source=plans["inactive"]["source"], id="edge_c",
                                   **history(bad)[5]["op"]["selection"]))
    refuse("consumed", "inactive", reselect, code="finish.reference", path=chamfer_path)
    # Replace an upstream side with identical geometry and a new identity.
    bad = deepcopy(hidden)
    sketch = history(bad)[0]["op"]["sketch"]
    sketch["lines"][0]["id"] = sketch["profiles"][0]["edges"][0] = "front"
    sketch["constraints"][1]["rule"]["horizontal"]["line"] = "front"
    replace = dict(properties=dict(id="outline", op=dict(sketch=sketch)))
    reject("replaced-side", bad, "selection.changed", "/history/4/op/selection")
    refuse("replace-side", "inactive", replace, code="selection.changed", path="/history/4/op/selection")
    commands = write("rollback", [batch(0, fillet), batch(1, bevel), batch(2, restore), batch(3, replace)])
    d = run("solid", "replay", commands, "--source", inputs["picked"], "--evaluate",
            out="rollback", reject=True)
    issue = rejected["replaced-side"]
    assert d == dict(issue, message="Command 3: "+issue["message"])
    refused["rollback"] = d
    write("cases", dict(accepted=accepted, rejected=rejected, refused=refused,
                        replay=replayed, disconnected=detached))
    print(len(accepted), "builds,", len(rejected), "rejected designs,", len(refused), "rejected edits")


def readback():
    cases = load(root/"cases.json")["accepted"]
    assert len(load(root/"workers.json")) == 4
    reader = Path(__file__).with_name("finish_step9.py")
    results = {}
    for key, case in cases.items():
        paths = [root/name for name in case["steps"]]
        args = case.get("reader")
        if args is None:
            assert case["radius"] == case["setback"] == 0
            args = ["--width", str(case["width"]), "--square"]
            if not case["drilled"]:
                args.append("--plain")
        output = subprocess.check_output([os.environ["PYTHON"], "-B", reader, *args, *paths],
                                         timeout=60)
        data = json.loads(output)
        assert data["solids"] == data["shells"] == 1
        assert abs(data["volume_mm3"] - case["volume"]) <= .001
        results[key] = dict(steps=case["steps"], independent=data)
        if "reader" not in case:
            # Retain CLI inspection as a second check of the square controls.
            rows = {}
            for path in paths:
                info = run("inspect", path)
                assert info["units"] == "mm" and info["solids"] == 1
                geometry(info, case)
                rows[str(path.relative_to(root))] = info
            results[key]["inspect"] = rows
        print(key, len(paths), "STEP files", "OCP" if "reader" in case else "OCP and cad inspect")
    write("measurements", results)


if __name__ == "__main__":
    read = sys.argv[1:2] == ["--read"]
    if (not __debug__ or len(sys.argv) != (3 if read else 2) or not os.getenv("CAD")
            or (read and not os.getenv("PYTHON"))):
        raise SystemExit(__doc__)
    root = Path(sys.argv[-1])
    if read:
        readback()
    else:
        root.mkdir()
        inputs, plans, accepted, rejected, refused = {}, {}, {}, {}, {}
        exercise()
