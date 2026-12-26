"""Build the frozen stepped bushings through the CLI; check worker and editor results."""
import json
import math
import os
from pathlib import Path
import subprocess
import sys

if not __debug__:
    raise SystemExit("Require Python assertions")
root = Path(sys.argv[1])
source = Path(__file__).resolve().parents[1] / "examples/sketch/bushing.json"


def load(path):
    return json.loads(path.read_bytes())


def write(name, value):
    path = root / (name + ".json")
    with path.open("x") as f:
        json.dump(value, f, indent=2, allow_nan=False)
    return path


def run(*args, reject=False):
    inputs = {p: p.read_bytes() for p in args if isinstance(p, Path) and p.is_file()}
    proc = subprocess.run([os.environ["CAD"], "--json", *args], capture_output=True, timeout=25)
    assert all(path.read_bytes() == data for path, data in inputs.items())
    assert proc.returncode == int(reject), (args, proc.stderr[:800])
    assert not (proc.stdout if reject else proc.stderr)
    if reject:
        diagnostic = json.loads(proc.stderr)["diagnostics"][0]
        assert not diagnostic["warning"]
        return diagnostic
    return json.loads(proc.stdout)


def volume(radius, degrees):
    return math.pi * (5 * 84 + 15 * (radius**2 - 16)) * abs(degrees) / 360


def prepare():
    root.mkdir()
    accepted, rejected = {}, {}
    for radius in (7, 8):
        for degrees in (360, 90, 180, 270, -90, -180, -270, -360):
            name = f"{radius}-{degrees}"
            design = load(source)
            d = design["parameters"]
            d["parameters"][0]["expr"]["literal"]["value"] = radius
            d["parameters"][2]["expr"]["literal"]["value"] = abs(degrees)
            if degrees < 0:
                d["history"][1]["op"]["revolve"]["direction"] = "negative"
            path = write(name, design)
            plan = run("solid", "explain", path)["plan"]
            section = plan["solutions"]["section"]
            assert section["freedom"] == 0 and section["residual_mm"] <= 1e-7
            assert plan["sketches"]["section"]["points"][5]["u"] == 7
            assert section["sketch"]["points"][5]["u"] == radius
            sweep = plan["revolves"]["bushing"]
            assert sweep["angle"] == degrees and sweep["upper"] == radius
            expected = volume(radius, degrees)
            assert abs(sweep["volume_mm3"] - expected) < .001
            m = run("generate", path, "--format", "step", "--out", root/name)
            assert m["configuration"] == design
            part, = m["parts"]
            assert abs(part["volume_mm3"] - expected) < .001
            box = [[0 if abs(degrees) == 90 else -10, 0 if 0 < degrees <= 180 else -10, 0],
                   [10, 0 if -180 <= degrees < 0 else 10, 20]]
            assert all(abs(a-b) < .0001 for row, want in zip(part["bounds"], box, strict=True)
                       for a, b in zip(row, want, strict=True))
            accepted[name] = dict(radius=radius, degrees=degrees, volume=expected, bounds=box)

    def refuse(name, code, edit):
        design = load(source)
        p = design["parameters"]
        s = p["history"][0]["op"]["sketch"]
        op = p["history"][1]["op"]["revolve"]
        edit(p["parameters"], s, op)
        path = write(name, design)
        error = run("validate", path, reject=True)
        assert error["code"] == code, (name, error)
        assert run("generate", path, "--format", "step", "--out", root/name, reject=True) == error
        assert not (root/name).exists()
        rejected[name] = error

    for i, n in enumerate((0, -90, 45, 89.999999, 360.000001, 720)):
        refuse(f"angle{i}", "revolve.angle", lambda p,s,o: p[2]["expr"]["literal"].update(value=n))
    refuse("units", "param.units", lambda p,s,o: o.update(angle="radius"))
    refuse("plane", "revolve.plane", lambda p,s,o: s.update(plane="xy"))
    refuse("wrong-profile", "revolve.profile", lambda p,s,o: o.update(profile="spindle"))
    refuse("missing", "revolve.axis", lambda p,s,o: s["lines"].pop(0))
    refuse("boundary", "revolve.axis", lambda p,s,o: o.update(axis="ab"))
    refuse("point", "revolve.axis", lambda p,s,o: o.update(axis="origin"))
    refuse("tilt", "revolve.orientation", lambda p,s,o: s["points"][1].update(u=.001))
    refuse("reverse", "revolve.orientation", lambda p,s,o: s["lines"][0].update(start="north",end="origin"))
    refuse("collapse", "revolve.collapsed", lambda p,s,o: s["points"][1].update(v=0))
    for name, u in [("contact", 0), ("crossing", -1)]:
        refuse(name, "revolve.crossing", lambda p,s,o: s["points"][2].update(u=u))
    refuse("wall", "revolve.profile", lambda p,s,o: p[0]["expr"]["literal"].update(value=4.05))
    assert "contour.degenerate: ef:" in rejected["wall"]["message"]
    refuse("bore", "revolve.span", lambda p,s,o: s["points"][2].update(u=.099999))
    refuse("crossed", "revolve.profile", lambda p,s,o: p[0]["expr"]["literal"].update(value=3))
    assert "section.spindle" in rejected["missing"]["message"]

    def batch(rev, edit):
        return dict(expected_revision=rev, action=dict(batch=dict(edits=[edit])))

    commands = [batch(0, dict(formula=dict(id="radius", text="8mm"))),
                batch(1, dict(formula=dict(id="sweep", text="90deg"))),
                dict(expected_revision=2, action="undo"), dict(expected_revision=3, action="redo")]
    transcript = write("commands", commands)
    for key in ("first", "repeat", "plain"):
        opts = [] if key == "plain" else ["--evaluate"]
        result = run("solid", "replay", transcript, "--source", source, *opts, "--out", root/key)
        assert result["accepted"] == 4 and load(root/key/"design.json") == load(root/"8-90.json")
        if key == "first":
            replay = result
            for row, degrees in zip(result["changes"], (360, 90, 360, 90), strict=True):
                assert row["geometry_changed"] and row["work"]["kernel_calls"]
                assert abs(row["build"]["Ok"] - volume(8, degrees)) < .001
        if key == "repeat":
            assert result == replay
    edit = dict(properties=dict(id="section", op=load(root/"missing.json")["parameters"]["history"][0]["op"]))
    error = run("solid", "apply", source, write("remove", batch(0, edit)), "--out", root/"remove", reject=True)
    assert error["code"] == "revolve.axis" and "section.spindle" in error["message"]
    assert not (root/"remove").exists()
    write("cases", dict(accepted=accepted, rejected=rejected, replay=replay))
    print(len(accepted), "sweeps,", len(rejected), "refusals, command replay and missing-axis recovery")


def measure(editor):
    cases = load(root/"cases.json")
    report = load(editor/"revolve9.json")
    assert report["pass"] and not report["errors"]
    assert set(report["outputs"]) >= {"7-90", "8-90", "7-360", "8-360"}
    measurements = {}
    for key, case in cases["accepted"].items():
        files = [root/key/"parts/root.step", root/key/"assembly.step",
                 root/f"customizer-{key}.step", root/f"cad-studio-{key}.step"]
        if key in report["outputs"]:
            row = report["outputs"][key]
            assert load(editor/row["design"]) == load(root/(key+".json"))
            files.append(editor/row["step"])
        measurements[key] = json.loads(subprocess.check_output([
            os.environ["PYTHON"], "-B", Path(__file__).with_name("revolve_step9.py"),
            str(case["radius"]), str(case["degrees"]), *files], timeout=40))
    write("measurements", measurements)
    print("Independently checked", len(measurements), "STEP groups")


if len(sys.argv) == 2:
    prepare()
else:
    measure(Path(sys.argv[2]))
