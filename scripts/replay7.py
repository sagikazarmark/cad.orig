"""M7.3 solid CLI probes. Supply --cad PATH and a fresh --out DIRECTORY."""
import argparse
import json
from pathlib import Path
import subprocess


repo = Path(__file__).resolve().parents[1]
samples = repo / "examples/solid"


def load(path):
    return json.loads(path.read_bytes())


def save(path, data):
    with path.open("x", encoding="utf-8") as f:
        json.dump(data, f, indent=2, allow_nan=False)
        f.write("\n")
    return path


def probes(cad, root):
    root.mkdir()
    results = {}

    def run(*args, fail=False):
        p = subprocess.run([cad, "--json", *args], cwd=root, capture_output=True, timeout=30)
        assert p.returncode == int(fail), (args, p.returncode, p.stdout[-400:], p.stderr[-400:])
        if fail:
            error = json.loads(p.stderr)
            diagnostic, = error["diagnostics"]
            assert error["valid"] is False and diagnostic["warning"] is False, error
            return p.stdout, diagnostic
        assert not p.stderr, (args, p.stderr[:400])
        return json.loads(p.stdout)

    def replay(name, source, commands, *, fail=False):
        transcript = save(root / f"{name}.json", commands)
        return run("solid", "replay", transcript, "--source", source,
                   "--evaluate", "--out", root / name, fail=fail)

    def rejected(name, doc, code, path, message):
        source = save(root / f"{name}.json", doc)
        before = source.read_bytes()
        stdout, d = run("solid", "explain", source, fail=True)
        assert not stdout and source.read_bytes() == before, name
        assert d == dict(code=code, path=path, message=message, warning=False), (name, d)
        results[name] = d

    # Give the binary only disposable inputs, including the two replay sources.
    plate = save(root / "plate.json", load(samples / "plate.json"))
    common = save(root / "common.json", load(samples / "common.json"))
    originals = {p: p.read_bytes() for p in (plate, common)}
    width = load(samples / "width.apply.json")
    stdout, stale = replay("stale", plate, [width, width], fail=True)
    assert not stdout and not (root / "stale").exists()
    assert stale == dict(code="edit.revision", path="/expected_revision", warning=False,
                         message="Command 1: session: got 0; refresh and use current revision 1"), stale
    results["stale"] = stale

    # The intersection is empty, but the edit itself is valid and must be persisted.
    disjoint = load(samples / "disjoint.apply.json")
    stdout, error = replay("disjoint", common, [disjoint], fail=True)
    assert (error["code"], error["path"]) == ("build.empty", "/history/2/op"), error
    failed = json.loads(stdout)
    assert failed["accepted"] == 1 and failed["saved"] == "design.json"
    first, = failed["changes"]
    assert first["revision"] == 1 and first["build"] == {"Err": error}
    assert first["work"]["kernel_calls"] > 0
    intent = load(samples / "common.json")
    shift, = [p for p in intent["parameters"]["parameters"] if p["id"] == "shift"]
    shift["expr"] = {"literal": {"value": 20, "unit": "mm"}}
    saved = root / "disjoint/design.json"
    assert load(saved) == intent
    assert run("solid", "explain", saved)["plan"]["signature"] == first["signature"]
    results["disjoint"] = failed

    # Undo belongs to the same session: replay the failed build as the prefix.
    undo = replay("undo", common, [disjoint, {"expected_revision": 1, "action": "undo"}])
    assert undo["accepted"] == 2 and undo["saved"] == "design.json"
    prefix, last = undo["changes"]
    assert prefix == first and last["revision"] == 2
    assert last["work"]["kernel_calls"] > 0 and last["signature"] != first["signature"]
    assert last["signature"] == run("solid", "explain", common)["plan"]["signature"]
    assert abs(last["build"]["Ok"] - 500) < 1e-6  # 5 × 10 × 10 mm overlap
    assert load(root / "undo/design.json") == load(samples / "common.json")
    assert load(saved) == intent
    results["undo"] = undo

    washer = dict(format_version=1, model="washer", model_version=1,
                  parameters=dict(outside_diameter=12, bore=10, thickness=2))
    rejected("washer", washer, "model.unknown", "/model",
             "design: got washer; open solid-part v2")
    rejected("thin", {**washer, "parameters": {**washer["parameters"], "bore": 11}},
             "washer.wall", "/bore", "Leave at least 1 mm of radial wall.")
    rejected("unknown", {**washer, "model": "unregistered"}, "model.unknown", "/model",
             "Unknown model: unregistered")

    schema = "docs/roadmap/solid-v2.schema.json"
    assert run("schema", "solid-part") == load(repo / schema)
    results["schema"] = f"matches {schema}"
    rejected("legacy", {**load(plate), "model_version": 1}, "model.version", "/model_version",
             "Solid part requires version 2")
    missing = load(samples / "common.json")
    del missing["parameters"]["root"]
    rejected("required", missing, "value.required", "/root", "Required field is missing")
    future = {**missing, "model_version": 3}
    rejected("version", future, "model.version", "/model_version", "Solid part requires version 2")
    rejected("format", {**future, "format_version": 2}, "format.version", "/format_version",
             "Only design format 1 is supported")
    for path, data in originals.items():
        assert path.read_bytes() == data, path
    report = save(root / "cases.json", results)
    print(f"Passed: {', '.join(results)}. Results: {report}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cad", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if not __debug__:
        parser.error("Assertions must be enabled")
    probes(args.cad.resolve(strict=True), args.out.absolute())
