"""Replay Studio commands, export native geometry and measure both runtimes."""
import json
import os
from pathlib import Path
import subprocess
import sys


def run(*args, reject=False):
    task = subprocess.run([os.environ["CAD"], "--json", *args], capture_output=True, timeout=40)
    assert task.returncode == int(reject), (args, task.stderr[:600])
    assert not (task.stdout if reject else task.stderr)
    return json.loads(task.stderr if reject else task.stdout)


def measure(kind, width, name, *files, options=()):
    script = Path(__file__).with_name(f"profile_{kind}9.py")
    data = subprocess.check_output([os.environ["PYTHON"], "-B", script, name, str(width),
                                    *files, *options], timeout=45)
    return json.loads(data)


def save(name, value):
    path = root / (name + ".json")
    with path.open("x") as f:
        json.dump(value, f, allow_nan=False, indent=2)
    return path


def load(file):
    return json.loads(file.read_bytes())


def batch(revision, *edits):
    return dict(expected_revision=revision, action=dict(batch=dict(edits=edits)))


def replay():
    source = ui / "through-80.json"
    original = source.read_bytes()
    link = lambda name: dict(id=name, role="solid")
    change = batch(0, dict(formula=dict(id="width", text="100mm")))
    commands = [change, dict(expected_revision=1, action="undo"),
                dict(expected_revision=2, action="redo")]
    results = {}
    for mode in ("plain", "evaluate", "repeat"):
        opts = () if mode == "plain" else ("--evaluate",)
        out = root / mode
        results[mode] = run("solid", "replay", save(mode, commands), "--source", source,
                            *opts, "--out", out)
        assert load(out/"design.json") == load(ui/"through-100.json")
        assert results[mode]["accepted"] == 3
    assert results["evaluate"] == results["repeat"]
    for width, row in zip((100, 80, 100), results["evaluate"]["changes"], strict=True):
        assert row["work"]["kernel_calls"] > 0
        assert abs(row["build"]["Ok"] - outputs[f"through-{width}"]["volume_mm3"]) <= .001
    disconnected = [batch(0, dict(root=dict(source=link("plate")))),
                    batch(1, dict(formula=dict(id="y", text="19mm")))]
    results["detached"] = run("solid", "replay", save("detached", disconnected),
                              "--source", source, "--evaluate", "--out", root/"detached")
    row = results["detached"]["changes"][1]
    assert not row["geometry_changed"] and row["work"]["kernel_calls"] > 0
    assert "pocket" in row["work"]["evaluated"]
    # A headless-valid subtraction that actually removes the complete result.
    op = dict(difference=dict(target=link("pocket"), cutters=[link("plate")]))
    erase = dict(id="erase", label="Remove material", suppressed=False, op=op)
    failing = batch(0, dict(insert=dict(feature=erase)), dict(root=dict(source=link("erase"))))
    for mode in ("single", "replay"):
        for evaluate in (False, True):
            name = f"refused-{mode}-{evaluate}"
            command = "apply" if mode == "single" and not evaluate else "replay"
            transcript = [failing] if mode == "single" else [change, dict(failing, expected_revision=1)]
            args = [source, save(name, failing)] if command == "apply" else [
                save(name, transcript), "--source", source]
            if evaluate:
                args.append("--evaluate")
            failure = run("solid", command, *args, "--out", root/name, reject=True)
            assert not (root/name).exists()
            issue = failure["diagnostics"][0]
            assert issue["code"] == "build.empty" and "erase:" in issue["message"]
            results[name] = issue
    assert original == source.read_bytes()
    return results


def parts():
    for width in (80, 100):
        for kind in ("plate", "through", "blind", "boss"):
            key = f"{kind}-{width}"
            row = outputs[key]
            path = ui/row["design"]
            build = root/key
            printed = kind in ("plate", "through")
            manifest = run("generate", path, "--format", "step,3mf" if printed else "step",
                           "--out", build)
            assert manifest["configuration"] == load(path)
            shape = "new" if kind == "plate" else kind
            options = ["--opening", "top", "--depth", "3"] if kind == "blind" else []
            report[key] = measure("step", width, shape, build/"parts/root.step",
                                  build/"assembly.step", ui/row["step"], options=options)
            if printed:
                repeat = root/(key+"-repeat")
                run("generate", path, "--format", "3mf", "--out", repeat)
                report[key+"-print"] = measure("print", width, shape, build/"assembly.3mf",
                    ui/row["print"], options=["--repeat", repeat/"assembly.3mf",
                                              "--repeat", ui/row["repeat"]])
        key = f"prepared-{width}"
        project = prepare/(key+".cadproject.json")
        a, b = root/key, root/(key+"-repeat")
        for dest in (a, b):
            check = run("prepare", "export", project, "--plate", "1", "--out", dest)
            assert check["valid"] and check["requested"] == 1
        report[key] = measure("print", width, "through", a/"plate-001.3mf",
            prepare/(key+".3mf"), options=["--prepare", "--repeat", b/"plate-001.3mf",
                                           "--repeat", prepare/(key+"-repeat.3mf")])


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Require assertions")
    ui, prepare, root = map(Path, sys.argv[1:])
    root.mkdir()
    browser = load(ui/"profiles9.json")
    assert browser["pass"]
    outputs = browser["outputs"]
    report = {"replay": replay()}
    parts()
    save("measurements", report)
    print("Verified profile commands, eight STEP groups and six 3MF groups")
