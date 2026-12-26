"""Stage a disposable registration exercise, keeping the ordinary catalog exact."""
import argparse
import json
from pathlib import Path
import shutil

from baseline7 import digest, source_inputs


def install(source):
    def replace(name, anchor, replacement):
        path = source / name
        text = path.read_text()
        if text.count(anchor) != 1:
            raise ValueError(f"Expected one {anchor!r} in {name}")
        path.write_text(text.replace(anchor, replacement))

    shutil.copyfile(source / "examples/third.rs", source / "crates/generators/src/third.rs")
    replace("crates/generators/src/lib.rs", "pub mod gauge;", "pub mod gauge;\npub mod third;")
    replace("crates/cad-documents/src/lib.rs", '            .ordered("bins", "bin_order"),',
            '            .ordered("bins", "bin_order"),\n'
            '        layout::<generators::third::Stand>().family("Lab"),')

    # Extend only this copy's expectations. Keep every original entry and assertion.
    tests = "crates/cad-documents/tests/"
    shutil.copyfile(source / "examples/third_fork.rs", source / tests / "third_fork.rs")
    replace(tests + "baseline7.rs", '"Gridfinity", "Parts"', '"Gridfinity", "Lab", "Parts"')
    replace(tests + "baseline7.rs", '| "gridfinity-layout"', '| "gridfinity-layout" | "test-stand"')
    catalog = source / tests / "baseline7/catalog.json"
    rows = json.loads(catalog.read_bytes())
    if len(rows) != 10:
        raise ValueError("Recheck the original catalog before extending it")
    rows.append(dict(id="test-stand", version=1, name="Test stand", family="Lab",
                     defaults={"lift": 0}, presets=[]))
    catalog.write_text(json.dumps(rows, indent=2) + "\n")


def snapshot(source):
    files = {}
    for path in sorted(source.iterdir()):
        if path.name in ("node_modules", "dist", "target", "out"):
            continue
        if path.is_symlink():
            raise ValueError(f"Unexpected staged link: {path}")
        for item in sorted(path.rglob("*")) if path.is_dir() else [path]:
            if item.is_symlink():
                raise ValueError(f"Unexpected staged link: {item}")
            if item.is_file():
                files[str(item.relative_to(source))] = digest(item)
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("Require Python assertions")
    root = args.directory
    source = root / "source"
    record = root / "sources.json"
    inputs = source_inputs()
    if args.verify:
        assert json.loads(record.read_text()) == dict(inputs=inputs, extended=snapshot(source))
        print("Verified original and extended sources:", len(inputs))
        return
    source.mkdir()
    for name, expected in inputs.items():
        path = Path(name)
        if path.is_absolute() or path.resolve() != Path.cwd() / path:
            raise ValueError(f"Unsafe input: {name}")
        dest = source / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, dest)
        assert digest(dest) == expected, name
    install(source)
    extended = snapshot(source)
    assert {k for k, v in extended.items() if inputs.get(k) != v} == {
        "crates/generators/src/lib.rs", "crates/generators/src/third.rs",
        "crates/cad-documents/src/lib.rs", "crates/cad-documents/tests/third_fork.rs",
        "crates/cad-documents/tests/baseline7.rs", "crates/cad-documents/tests/baseline7/catalog.json",
    }
    record.write_text(json.dumps(dict(inputs=inputs, extended=extended), indent=2) + "\n")


if __name__ == "__main__":
    main()
