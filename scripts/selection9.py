"""CAD=/path/to/cad python3 scripts/selection9.py FRESH_DIR

cases.json indexes the worker inputs KEY.json and the independent readback
groups (kind, width). Each native KEY/ contains assembly.{step,3mf} and
parts/root.{step,3mf}, including the single-instance assembly checks.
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


def link(name):
    return dict(id=name, role="solid")


def batch(revision, *edits):
    return dict(expected_revision=revision, action=dict(batch=dict(edits=edits)))


def history(doc):
    return doc["parameters"]["history"]


def snapshot(doc):
    return dict(format_version=1, model="assembly", model_version=2, parameters=dict(
        definitions=[dict(id="root", component=doc, reference=False)],
        instances=[dict(id="first", definition="root", name="Part",
                        translation=[0, 0, 0], rotation=[0, 0, 0])]))


def accept(name, doc, kind, width, *, eligible=True, control=None):
    path = write(name, doc)
    inputs[name] = path
    volume = 6 * (50 * width - (16 * math.pi if kind == "through" else 0))
    bounds = [[0, 0, 0], [width, 50, 6]]
    case = dict(kind=kind, width=width, volume=volume, bounds=bounds)
    if doc["model"] == "solid-part":
        plan = plans[name] = run("solid", "explain", path)["plan"]
        assert re.fullmatch("[0-9a-f]{64}", plan["source"])
        target = doc["parameters"]["root"]["id"]
        assert (target in plan.get("selectable", {})) == eligible
        if eligible:
            case["selection_source"] = plan["source"]
            candidate = plan["selectable"][target]
            assert [candidate["lo"], candidate["hi"]] == bounds
            assert ("cut" in candidate["lineage"]) == (kind == "through")
            assert candidate.get("bore") == (dict(center=[width-12, 15], radius=4)
                                             if kind == "through" else None)
        picks = {f["id"]: f["op"]["selection"] for f in history(doc) if "selection" in f["op"]}
        assert plan.get("selections", {}) == {k: v["reference"] for k, v in picks.items()}
        for key, pick in picks.items():
            assert key not in plan["active"] and plan["dependencies"][key] == [pick["target"]["id"]]
    else:
        assert not eligible
    m = run("generate", path, "--format", "step,3mf", out=name)
    assert m["configuration"] == doc == load(root/name/"config.json")
    assert m == load(root/name/"manifest.json")
    assert ("selection_source" in m) == eligible
    assert m.get("selection_source") == case.get("selection_source")
    part, = m["parts"]
    assert part["id"] == "root"
    assert abs(part["volume_mm3"] - volume) < .001
    assert all(abs(a-b) < .0001 for row, want in zip(part["bounds"], bounds, strict=True)
               for a, b in zip(row, want, strict=True))
    if control:
        case["control"] = control
        assert plans[name]["signature"] == plans[control]["signature"]
        assert plans[name]["source"] != plans[control]["source"]
        assert (root/name/"assembly.3mf").read_bytes() == (root/control/"assembly.3mf").read_bytes()
    accepted[name] = case


def pick(key, member, *, replace=False, id="pick"):
    plan = plans[key]
    target = load(inputs[key])["parameters"]["root"]
    lineage = plan["selectable"][target["id"]]["lineage"]
    fields = dict(source=plan["source"], id=id, target=target,
                  reference=dict(lineage=lineage, member=member))
    return dict(reselect=fields) if replace else dict(select=dict(fields, label="Exterior"))


def apply(name, key, edit):
    out = f"apply-{name}"
    result = run("solid", "apply", inputs[key], write(out, batch(0, edit)), out=out)
    assert result["accepted"] == 1
    doc = load(root/out/"design.json")
    if "select" in edit or "reselect" in edit:
        fields = edit.get("select") or edit["reselect"]
        selection = dict(target=fields["target"], reference=fields["reference"])
        expected = load(inputs[key])
        if "select" in edit:
            history(expected).append(dict(id=fields["id"], label=fields["label"],
                                          suppressed=False, op=dict(selection=selection)))
        else:
            history(expected)[-1]["op"] = dict(selection=selection)
        assert doc == expected and not result["changes"][0]["geometry_changed"]
    return doc


def replay(name, key, steps):
    commands = []
    for rev, (edit, state) in enumerate(steps):
        commands.append(dict(expected_revision=rev, action=edit) if isinstance(edit, str)
                        else batch(rev, edit))
        # Undoing a selection preserves both volume and signature. Reopen that
        # exact prefix to check the restored member and producer before redo.
        if edit == "undo":
            prefix = f"{name}-undo-{rev}"
            run("solid", "replay", write(prefix, commands), "--source", inputs[key], out=prefix)
            assert load(root/prefix/"design.json") == load(inputs[state])
    path = write(name, commands)
    report = run("solid", "replay", path, "--source", inputs[key], "--evaluate", out=name)
    assert report["accepted"] == len(steps)
    assert load(root/name/"design.json") == load(inputs[steps[-1][1]])
    previous = plans[key]["signature"]
    selected = bool(plans[key].get("selections"))
    for row, (_, state) in zip(report["changes"], steps, strict=True):
        assert row["signature"] == plans[state]["signature"]
        assert row["geometry_changed"] == (row["signature"] != previous)
        assert abs(row["build"]["Ok"] - accepted[state]["volume"]) < .001
        if selected or plans[state].get("selections"):
            assert row["work"]["kernel_calls"] > 0
            assert {"plate", "pocket"} <= set(row["work"]["evaluated"])
        selected = bool(plans[state].get("selections"))
        previous = row["signature"]
    return report


def refuse_edit(name, key, *edits, code="edit.selection", path="/action/batch/edits/0"):
    d = run("solid", "apply", inputs[key], write(name, batch(0, *edits)), out=name, reject=True)
    assert (d["code"], d["path"]) == (code, path), (name, d)
    refused[name] = d


def reject(name, doc, code="selection.changed", path="/history/4/op/selection"):
    source = write(name, doc)
    d = run("validate", source, reject=True)
    assert (d["code"], d["path"]) == (code, path), (name, d)
    assert run("generate", source, "--format", "step,3mf", out=name, reject=True) == d
    if doc["model"] == "solid-part":
        assert run("solid", "explain", source, reject=True) == d
    rejected[name] = d


def exercise():
    mount = load(Path(__file__).resolve().parents[1] / "examples/sketch/mount.json")
    wide = dict(formula=dict(id="width", text="100mm"))
    stock = dict(root=dict(source=link("plate")))
    accept("through-80", mount, "through", 80)
    select = pick("through-80", dict(edge="c"))
    edge = apply("edge-80", "through-80", select)
    accept("edge-80", edge, "through", 80, control="through-80")
    replay("clear", "through-80", [(select, "edge-80"), ("undo", "through-80"), ("redo", "edge-80")])
    accept("through-100", apply("wide", "through-80", wide), "through", 100)
    accept("edge-100", apply("edge-100", "edge-80", wide), "through", 100, control="through-100")
    assert plans["edge-100"]["selections"] == plans["edge-80"]["selections"]
    face = pick("edge-100", dict(face="bc"), replace=True)
    accept("face-100", apply("face", "edge-100", face), "through", 100, control="through-100")
    for width in (80, 100):
        key = f"stock-{width}"
        accept(key, apply(key, f"through-{width}", stock), "new", width)
    side = pick("stock-80", dict(face="da"))
    accept("side-80", apply("side", "stock-80", side), "new", 80, control="stock-80")
    inactive = apply("inactive", "face-100", stock)
    accept("inactive-100", inactive, "new", 100, control="stock-100")
    assert "pocket" not in plans["inactive-100"]["active"]
    assert plans["inactive-100"]["selections"] == plans["face-100"]["selections"]
    retarget = pick("inactive-100", dict(edge="a"), replace=True)
    rebound = apply("rebound", "inactive-100", retarget)
    accept("rebound-100", rebound, "new", 100, control="stock-100")
    replayed = replay("history", "through-80", [
        (select, "edge-80"), (wide, "edge-100"), (face, "face-100"),
        ("undo", "edge-100"), ("redo", "face-100"), (stock, "inactive-100"),
        (retarget, "rebound-100"), ("undo", "inactive-100"), ("redo", "rebound-100")])

    # Same output and current revision; only the full pre-command source differs.
    refuse_edit("stale", "face-100", face)
    # A fresh digest cannot authorize picking a disconnected producer.
    off_root = dict(select=dict(select["select"], source=plans["stock-80"]["source"]))
    refuse_edit("off-root", "stock-80", off_root)
    refuse_edit("mixed", "through-80", select, wide)
    refuse_edit("generic", "through-80", dict(insert=dict(feature=history(edge)[-1])))
    refuse_edit("rewire", "inactive-100", dict(rewire=dict(id="pick", port="target", source=link("plate"))))
    bad = deepcopy(rebound)
    history(bad)[-1]["op"]["selection"]["reference"]["lineage"]["cut"] = None
    reject("null-cut", bad, "doc.encoding", "/history/4/op/selection/reference/lineage")
    bad = deepcopy(edge)
    history(bad)[-1]["op"]["selection"]["reference"]["member"] = dict(face="hole")
    reject("bore-face", bad)
    for i in (3, 4):
        bad = deepcopy(inactive)
        history(bad)[i]["suppressed"] = True
        reject(f"suppressed-{i}", bad, "feature.suppressed", f"/history/{i}/op")

    # Replace the bore circle, preserving its size, center, profile and output.
    bore = deepcopy(history(mount)[2]["op"]["sketch"])
    bore["circles"][0]["id"] = bore["constraints"][-1]["rule"]["diameter"]["circle"] = "drill"
    bore["profiles"][0]["edges"] = ["drill"]
    replace = dict(properties=dict(id="bore", op=dict(sketch=bore)))
    hidden = deepcopy(inactive)
    history(hidden)[2]["op"] = replace["properties"]["op"]
    reject("hidden-replacement", hidden)
    refuse_edit("blocked", "inactive-100", replace, code="selection.changed", path="/history/4/op/selection")
    assert refused["blocked"]["message"] == "Command 0: " + rejected["hidden-replacement"]["message"]
    # A rejected transcript must not publish the valid prefix either.
    commands = write("rollback", [batch(0, select), batch(1, replace)])
    d = run("solid", "replay", commands, "--source", inputs["through-80"],
            "--evaluate", out="rollback", reject=True)
    changed = rejected["hidden-replacement"]
    assert d == dict(changed, message="Command 1: " + changed["message"])
    refused["rollback"] = d
    accept("replacement-80", apply("replacement", "through-80", replace), "through", 80)
    fresh = pick("replacement-80", dict(edge="c"), id="fresh")
    assert fresh["select"]["reference"]["lineage"]["cut"]["circle"] == "drill"
    accept("recovered-80", apply("recovered", "replacement-80", fresh), "through", 80,
           control="replacement-80")
    repair = replay("repair", "edge-80", [(dict(delete=dict(id="pick")), "through-80"),
                    (replace, "replacement-80"), (fresh, "recovered-80")])

    # The same two shapes via a general Boolean and its typed bypass.
    alternative = deepcopy(mount)
    history(alternative)[3]["op"] = dict(difference=dict(target=link("plate"), cutters=[link("tool")]))
    history(alternative).append(dict(id="tool", label="Tool", suppressed=False, op=dict(extrude=dict(
        sketch=dict(id="bore", role="sketch"), profile="cutout", direction="positive", depth="depth"))))
    for suppressed, key, shape in [(False, "difference", "through"), (True, "bypass", "new")]:
        history(alternative)[3]["suppressed"] = suppressed
        accept(key, alternative, shape, 80, eligible=False)
        bad = deepcopy(alternative)
        history(bad).append(history(edge)[-1])
        reject(key+"-pick", bad, path="/history/5/op/selection")

    # Same active plate in one worker cache, different saved witnesses.
    for key in ("stock-100", "inactive-100", "rebound-100"):
        accept("assembly-"+key, snapshot(load(inputs[key])), "new", 100, eligible=False)
    reject("assembly-hidden", snapshot(hidden), path="/definitions/0/component/parameters/history/4/op/selection")
    write("cases", dict(accepted=accepted, rejected=rejected, refused=refused, replay=replayed, repair=repair))
    print(len(accepted), "builds,", len(rejected), "rejected designs,", len(refused), "rejected edits")


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 2 or not os.environ.get("CAD"):
        raise SystemExit(__doc__)
    root = Path(sys.argv[1])
    root.mkdir()
    inputs, plans, accepted, rejected, refused = {}, {}, {}, {}, {}
    exercise()
