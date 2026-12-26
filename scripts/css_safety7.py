"""Check concurrent CSS publication and replacement of linked destinations."""
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import stat
import subprocess
import sys
from tempfile import TemporaryDirectory

APPS = ("customizer", "cad-studio", "forms")


def stale_paths():
    # Inspect old shared paths without opening files or following links.
    target = Path("target")
    assert not target.is_symlink()
    entries = set(target.iterdir()) if target.exists() else set()
    legacy = ("css-components", "app.css", *(f"{app}.css" for app in APPS))
    pending = list(entries & {target / name for name in legacy})
    stamps = {}
    while pending:
        path = pending.pop()
        info = path.lstat()
        stamps[path] = (info.st_ino, info.st_size, info.st_mtime_ns, info.st_ctime_ns)
        if stat.S_ISDIR(info.st_mode):
            pending.extend(path.iterdir())
    return entries, stamps


def publish(root, link, app):
    directory = root / (app or "host")
    directory.mkdir()
    sentinel = root / f"{directory.name}.keep"
    sentinel.write_bytes(b"leave intact")
    output = directory / "app.css"
    link(output, sentinel)
    before = sentinel.stat()
    subprocess.run([sys.executable, "scripts/css.py", "--out", directory,
                    *([app] if app else [])], check=True)
    after = sentinel.lstat()
    assert stat.S_ISREG(after.st_mode) and before.st_ino == after.st_ino, sentinel
    assert before.st_mtime_ns == after.st_mtime_ns, sentinel
    assert sentinel.read_bytes() == b"leave intact", sentinel
    info = output.lstat()
    assert stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and info.st_size, output
    assert list(directory.iterdir()) == [output], directory
    return output.read_bytes()


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 1 or not os.environ.get("DIST"):
        raise SystemExit(f"DIST=matched/dist python3 {sys.argv[0]} (assertions required)")
    dist = Path(os.environ["DIST"])
    frozen = {app: dist / app / "app.css" for app in APPS}
    expected = {app: path.read_bytes() for app, path in frozen.items()}
    stale = stale_paths()
    out = Path.cwd() / "out"
    out.mkdir(exist_ok=True)
    assert not out.is_symlink()
    for link in (Path.symlink_to, Path.hardlink_to):
        with TemporaryDirectory(dir=out, prefix="css-") as tmp:
            with ThreadPoolExecutor(max_workers=len(APPS) + 1) as pool:
                jobs = {app: pool.submit(publish, Path(tmp), link, app) for app in (*APPS, None)}
            for app, job in jobs.items():
                css = job.result()
                # The shared host has no frozen asset; compare across rounds.
                if app is None and app not in expected:
                    expected[app] = css
                assert css == expected[app], (link.__name__, app)
        assert stale_paths() == stale, "target entries or legacy CSS paths changed"
        for app, path in frozen.items():
            assert path.read_bytes() == expected[app], path
        print(link.__name__, "passed for both apps, forms and host")
