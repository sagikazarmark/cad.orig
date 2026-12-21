"""Time the release kernel in an instrumented, temporary source tree."""

import argparse
import hashlib
import io
import json
import math
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import tarfile
import tempfile

BASE = "78309fcdea99e786a17674e8d791828deab48ed8"


def instrument(root):
    """Insert probes around existing expressions, failing on source drift."""
    kit = root / "crates/cad-kit/src"
    generators = root / "crates/generators"
    shutil.copy("scripts/profile25.rs", generators / "examples/profile25.rs")
    shutil.copy("scripts/profile25-probes.rs", kit / "probe.rs")

    def replace(old, new):
        nonlocal text
        if text.count(old) != 1:
            raise ValueError(f"Expected one location for {old!r} in {path}")
        text = text.replace(old, new)

    def expression(name, expr):
        replace(expr, f'cad_kit::timed!("{name}", {expr})')

    def span(name, start, end):
        replace(start, f"let t_{name} = std::time::Instant::now();\n{start}")
        replace(end, f'cad_kit::probe::record("{name}", t_{name});\n{end}')

    path = generators / "src/rack.rs"
    text = path.read_text()
    span("flange", "let mut face = block(-half", "let left = side == Side::Left;")
    span("joint_stock", "let p = |y, z| V::new(0., y, z);", "let relief = Solid::")
    span("joint_cutters", "let relief = Solid::", "let mut part = &flange")
    replace("Ok(part.build()?.clean()?)",
            '''let raw = cad_kit::timed!("joint_boolean", part.build()?);
               Ok(cad_kit::timed!("joint_clean", raw.clean()?))''')
    expression("flange_boolean", "(&face + &flange - &opening - &slot(6.375)? - &slot(38.125)?).build()?")
    expression("flange_mirror", "panel.mirror(V::ZERO, V::X)")
    expression("deck", "block(-r - 4., 3., 0., 2. * r + 8., end - 3., DECK)")
    expression("rail", "rail(r, end, top)?")
    expression("front_stop", "stop(r, 0., 6.)?")
    expression("rear_stop", "stop(r, end - STOP, 12.)?")
    expression("brace", "prism(&[a, a + 28. * V::X, a + 41. * V::Y], 8.25 * V::Z)?")
    expression("stock_mirror", "stock.iter().map(|b| b.mirror(V::ZERO, V::X)).collect()")
    span("feet", "let (pitch, shift) = match", "if let Some(recess) = holder.hold_downs")
    span("screws", "if let Some(recess) = holder.hold_downs", "if holder.ventilation {")
    span("vents", "if holder.ventilation {", "Ok(cuts)")
    span("cut_plan", "for cut in &cuts {", "Ok(shape.build()?.clean()?)")
    replace("Ok(shape.build()?.clean()?)", '''let raw = cad_kit::timed!("holder_boolean", shape.build()?);
             Ok(cad_kit::timed!("holder_clean", raw.clean()?))''')
    path.write_text(text)

    path = kit / "cache.rs"
    text = path.read_text()
    # Job::generate alone would still deep-copy into a temporary cache.
    # Instead use the production direct-part branch (no key, no mesh insert).
    replace("pub struct BuildCache {", "pub struct BuildCache {\n pub bypass: bool,")
    replace("parts: self.parts.clone(),", "bypass: self.bypass, parts: self.parts.clone(),")
    replace("Result<Part>) -> Result<Part> {",
            "Result<Part>) -> Result<Part> {\n if self.bypass { return build(); }")
    replace("impl BuildCache {", "impl BuildCache {\n pub fn drop_meshes(&mut self) { self.meshes.clear(); }")
    expression("copy_out", "(*entry).clone()")
    expression("copy_in", "Rc::new(part.clone())")
    expression("tessellate", "Solid::mesh([&part.solid], quality.tessellation())?")
    path.write_text(text)

    path = kit / "lib.rs"
    text = path.read_text()
    replace("mod cache;", "extern crate self as cad_kit;\npub mod probe;\nmod cache;")
    expression("volume_check", "p.solid.volume() > 0.")
    span("packets", "let mut packets: HashMap", "let scene = Scene::new")
    expression("scene", "Scene::new(bodies)")
    span("manifest", "let parts=assembly.parts", "*cache = pending;")
    expression("bounds", "p.solid.bounding_box()")
    replace('"volume_mm3":p.solid.volume()', '"volume_mm3":cad_kit::timed!("volume_report", p.solid.volume())')
    expression("commit", "*cache = pending")
    path.write_text(text)


def run(output, count):
    libc, version = platform.libc_ver()
    if (platform.system() != "Linux" or libc != "glibc"
            or tuple(map(int, version.split(".")[:2])) < (2, 33)):
        raise SystemExit("The live heap sampler requires Linux with glibc >= 2.33")
    hashes = {str(p): hashlib.sha256(p.read_bytes()).hexdigest()
              for p in sorted(Path("scripts").glob("profile25*")) if p.is_file()}
    target = Path("target").resolve()
    with tempfile.TemporaryDirectory(dir=output) as temp:
        root = Path(temp)
        source = subprocess.check_output(["git", "archive", BASE, "crates", "Cargo.toml",
                                          "Cargo.lock", "examples/mount.json"])
        with tarfile.open(fileobj=io.BytesIO(source)) as archive:
            archive.extractall(root, filter="data")
        instrument(root)
        # Isolate all fingerprints from live workspace builds in target/release.
        with (root / "Cargo.toml").open("a") as manifest:
            manifest.write('\n[profile.profile25]\ninherits = "release"\n')
        cmd = ["scripts/verified.sh", "cargo", "build", "--manifest-path", str(root / "Cargo.toml"),
               "--locked", "--profile", "profile25", "-j2", "-p", "generators", "--features",
               "kernel,serde_json/float_roundtrip", "--example", "profile25", "--target-dir", str(target)]
        subprocess.run(cmd, check=True)
        binary = target / "profile25/examples/profile25"
        for case in ["pairs", "memory"]:
            env = dict(os.environ)
            if case == "memory":
                env["GLIBC_TUNABLES"] = "glibc.malloc.tcache_count=0:glibc.malloc.arena_max=1"
            with (output / f"{case}.jsonl").open("w") as stream:
                subprocess.run([binary, case, str(count)], stdout=stream, check=True, env=env)
        metadata = {
            "rustc": subprocess.check_output(["rustc", "-V"], text=True).strip(),
            "os": platform.system(), "arch": platform.machine(), "libc": platform.libc_ver(),
            "cpu": next(s.split(":")[1].strip() for s in Path("/proc/cpuinfo").read_text().splitlines()
                        if s.startswith("model name")),
            "base": BASE,
            "sha256": hashes,
        }
        (output / "host.json").write_text(json.dumps(metadata, indent=2) + "\n")


def summarize(output):
    rows = [json.loads(line) for line in (output / "pairs.jsonl").read_text().splitlines()]
    memory = [json.loads(line) for line in (output / "memory.jsonl").read_text().splitlines()]
    n = sum(r["path"] == "placement" for r in rows)
    if n < 1 or [r["path"] for r in rows] != ["shared", "one", "return"] * (2*n) + ["placement"] * n:
        raise ValueError("Incomplete paired run")
    for r in rows:
        assert r["equal_scene_bytes"] > 0 and r["equal_manifest_except_cache_and_time"]
        for side in ["cached", "bypass"]:
            spans = r[side]["us"]
            assert all(math.isfinite(x) and x >= 0 for x in spans.values())
            assert sum(spans[name] for name in ("validation", "solid", "mesh", "packet")) <= spans["generate"]
            assert sum(spans[name] for name in ("parse", "generate", "encode_manifest", "encode_scene")) <= spans["request"]
            assert all(math.isclose(sum(v), spans[k] * 1000) for k, v in r[side]["events_ns"].items())
    mixed = [s for s in memory if s["path"] in ("edit", "switch")]
    assert len(mixed) == 160 and sum(s["path"] == "edit" for s in mixed) == 100
    assert sum(s["cache"]["solid_builds"] for s in mixed) == 220
    assert all(s["cache"]["entries"] == 16 and s["cache"]["evictions"] == 0 for s in mixed)

    def stats(values):
        v = sorted(values)
        return f"{statistics.median(v):.3f} / {v[math.ceil(0.95 * len(v))-1]:.3f}"

    print("# Native release: median / nearest-rank p95 (ms)")
    print("\nNested spans overlap. Zero includes skipped work. See [method](../../cache.md).")
    for path in ("shared", "one", "return", "placement"):
        samples = [r for r in rows if r["path"] == path]
        print(f"\n## {path} (n = {len(samples)} pairs)\n")
        print("Phase | Cached | Bypass | Bypass − cached, paired")
        print("---|---:|---:|---:")
        keys = sorted({k for r in samples for side in ["cached", "bypass"] for k in r[side]["us"]})
        for k in keys:
            def value(r, side):
                return r[side]["us"].get(k, 0) / 1000
            a = [value(r, "cached") for r in samples]
            b = [value(r, "bypass") for r in samples]
            print(f"{k} | {stats(a)} | {stats(b)} | {stats(y-x for x,y in zip(a,b,strict=True))}")
        if path != "placement":
            print("\nHolder Boolean / request (%) | Median / p95")
            print("---|---:")
            for side in ["cached", "bypass"]:
                spans = [r[side]["us"] for r in samples]
                print(f"{side} | {stats(100 * s.get('holder_boolean', 0) / s['request'] for s in spans)}")

    print("\n## Native memory (bytes)\n")
    print("Phase | n | Median / p95 after job drop | Peak after drop | Peak with job and wire | Peak mesh capacity")
    print("---|---:|---:|---:|---:|---:")
    for path in ("rack", "after_invalid", "evicted_return", "warm", "switch", "edit", "after_mixed", "fresh"):
        samples = [r for r in memory if r["path"] == path]
        retained = [r["retained"] for r in samples]
        print(f"{path} | {len(samples)} | {stats(retained)} | {max(retained)} | "
              f"{max(s['encoded'] for s in samples)} | {max(s['cache']['mesh_bytes'] for s in samples)}")
    release, = [r for r in memory if r["path"] == "release"]
    print(f"\nCache drop: {release['full']-release['empty']:,} bytes "
          f"({release['full']-release['parts']:,} meshes, {release['parts']-release['empty']:,} remainder).")
    print(f"Process RSS high-water mark through cache drop: {release['peak_rss_kib']:,} KiB.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--summary", action="store_true", help="only summarize existing pairs.jsonl")
    parser.add_argument("--count", type=int, default=20, help="cycles per rack direction")
    args = parser.parse_args()
    if not 1 <= args.count <= 20:
        parser.error("--count must be 1..20")
    if not args.summary:
        args.output.mkdir(parents=True, exist_ok=True)
        run(args.output, args.count)
    summarize(args.output)
