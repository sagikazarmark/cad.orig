"""Reconcile private license evidence with the release demo's locked WASM graph.

Run offline. Supplementary texts and Git tree entries are inputs for human
review. A repository's root license alone does not establish a crate's rights.
"""
import collections
import hashlib
import json
from pathlib import Path
import re
import sys
import tarfile
import tomllib


def sha(data):
    return hashlib.sha256(data).hexdigest()


def graphs(read):
    def tree(kind):
        packages = set()
        for line in read(f"logs/r27-demo-{kind}.tree").decode().splitlines():
            name, version, *_ = line.split()
            assert re.fullmatch(r"v[0-9][a-zA-Z0-9.+-]*", version)
            packages.add((name, version[1:]))
        return packages

    runtime, normal, build = map(tree, ("runtime", "normal", "build"))
    assert runtime < normal < build
    assert (len(runtime), len(normal), len(build)) == (112, 149, 153)
    assert ("demo", "0.0.0") in runtime and ("wgpu", "26.0.1") in runtime
    assert not any(name in ("three-d", "reference-host") for name, _ in build)
    alerts = {tuple(line.split("\t")[1:3]) for line in read("logs/alerts.tsv").decode().splitlines()}
    assert not alerts & build
    return {"normal without procedural macros": runtime, "remaining normal": normal-runtime,
            "additional build": build-normal}


def locks(read):
    result = {}
    for path in ("project/Cargo.lock", "project/demo/Cargo.lock"):
        for p in tomllib.loads(read(path).decode())["package"]:
            key = p["name"], p["version"]
            assert result.setdefault(key, p.get("checksum")) == p.get("checksum")
    return result


def audit(read):
    inventory = json.loads(read("logs/r27-inventory.json"))
    locked = locks(read)
    groups = graphs(read)
    keys = {(p["package"], p["version"]) for p in inventory}
    assert len(keys) == len(inventory) == 392 and set.union(*groups.values()) <= keys
    report = json.loads(read("logs/r27-rights.json"))
    rows = report["gaps"]
    assert [(r["package"], r["version"]) for r in rows] == [
        (p["package"], p["version"]) for p in inventory if not p["texts"]]
    trees = report["trees"]
    assert len(trees) == 21
    for commit, tree in trees.items():
        assert re.fullmatch("[0-9a-f]{40}", commit)
        assert re.fullmatch(r"[\w.-]+/[\w.-]+", tree["repository"])
        for name, item in tree["files"].items():
            assert re.fullmatch(r"LICENSE([.-](MIT|APACHE))?", name)
            data = read("notices/supplement/"+item["sha256"])
            assert sha(data) == item["sha256"] and len(data) == item["size"] > 0
            header = f"blob {len(data)}\0".encode()
            assert hashlib.sha1(header+data).hexdigest() == item["blob"]
    counts = collections.Counter()
    for row in rows:
        key = row["package"], row["version"]
        group = next((name for name, members in groups.items() if key in members), "outside demo")
        assert row["group"] == group and row["crate"] == locked[key]
        commit = row["commit"]
        if commit is None:
            assert key[0] in ("demo", "reference-host", "malloc_buf")
        assert type(row["dirty"]) is bool
        if row["dirty"]:
            assert trees[commit]["repository"] == "DioxusLabs/dioxus"
        status = "root text" if commit and trees[commit]["files"] else "open"
        if row["dirty"]:
            status = "dirty base only"
        counts[group, status] += 1
        if status == "open":
            print(group, *key, "open")
    print("supplement", dict(counts))
    assert sum(counts.values()) == 54
    assert sum(row["dirty"] for row in rows) == 15
    return counts


def collect(run, cache, out):
    src = run/"license-fetch27"
    out.mkdir(mode=0o700)
    texts = out/"notices/supplement"
    texts.mkdir(parents=True)
    (out/"logs").mkdir()

    def read(name):
        for path in (out/name, run/name, run/"viewer27"/name.removeprefix("project/")):
            if path.is_file():
                return path.read_bytes()
        raise FileNotFoundError(name)

    trees = {}
    for repo, commit, code, names in json.loads((src/"resolved.json").read_bytes()):
        assert code == "200"
        path = src/(commit+"-resolved")
        listing = json.loads((path if path.exists() else src/commit).read_bytes())
        assert listing["truncated"] is False
        files = {}
        for item in listing["tree"]:
            name = item["path"]
            if re.search("licen|notice|copying|copyright|unlicense", name, re.I):
                data = (src/"text"/(commit+"-"+name)).read_bytes()
                files[name] = dict(blob=item["sha"], size=item["size"], sha256=sha(data))
                (texts/sha(data)).write_bytes(data)
        assert sorted(files) == sorted(names) and commit not in trees
        trees[commit] = dict(repository=repo, tree=listing["sha"], files=files)
    groups, locked = graphs(read), locks(read)
    gaps = []
    for p in json.loads(read("logs/r27-inventory.json")):
        if p["texts"]:
            continue
        key = p["package"], p["version"]
        group = next((name for name, members in groups.items() if key in members), "outside demo")
        commit, dirty = None, False
        if locked[key]:
            package = "-".join(key)
            archive = cache/(package+".crate")
            assert sha(archive.read_bytes()) == locked[key]
            with tarfile.open(archive) as tar:
                info = package+"/.cargo_vcs_info.json"
                if info in tar.getnames():
                    vcs = json.load(tar.extractfile(info))
                    dirty = vcs["git"].get("dirty", False)
                    commit = vcs["git"]["sha1"]
                    manifest = tomllib.loads(tar.extractfile(package+"/Cargo.toml").read().decode())
                    repository = manifest["package"]["repository"]
                    assert repository.rstrip("/").split("/")[3:5] == trees[commit]["repository"].split("/")
        gaps.append(dict(package=key[0], version=key[1], group=group, crate=locked[key],
                         commit=commit, dirty=dirty))
    (out/"logs/r27-rights.json").write_text(json.dumps(dict(gaps=gaps, trees=trees), indent=2)+"\n")
    audit(read)


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 4:
        sys.exit("python3 -B scripts/rights646.py RUN CRATES_IO_CACHE NEW_DIRECTORY")
    collect(*map(Path, sys.argv[1:]))
