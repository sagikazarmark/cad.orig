"""Opt-in Linux integration tests. Only pass known synthetic fixtures to the slicers."""
from hashlib import file_digest
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile

from profile import seed

RELEASES = {
    "bambu": (
        "BambuStudio-02.09.02.65", "bambu-studio",
        "https://github.com/bambulab/BambuStudio/releases/download/v02.09.02.65/"
        "BambuStudio_ubuntu24.04-v02.09.02.65-20261208142859.AppImage",
        "7a94fed5e851157dd6ec18877a7657dd6d6407284c592736d3144555ed5bc04c"),
    "orca": (
        "OrcaSlicer-2.5.4", "orca-slicer",
        "https://github.com/OrcaSlicer/OrcaSlicer/releases/download/v2.5.4/"
        "OrcaSlicer_Linux_AppImage_Ubuntu2404_V2.5.4.AppImage",
        "aea86c5739040cec064a9e39b60ed3ac2eaa9e8955d2f5a72a2dc021cb91f594"),
}
CASES = {"edited": "edited/plate-001.3mf", "a1": "a1/plate-001.3mf",
         "small1": "small/plate-001.3mf", "small2": "small/plate-002.3mf",
         "distinct": "distinct.3mf", "shared": "shared.3mf", "baked": "baked.3mf"}
HERE = Path(__file__).resolve().parent
CACHE = Path(os.environ.get("SLICER_CACHE", "out/slicers")).resolve()
INPUT = Path(os.environ.get("HANDOFF", "out/m55/private")).resolve()


def verify(path, expected):
    with path.open("rb") as f:
        if file_digest(f, "sha256").hexdigest() != expected:
            raise ValueError(f"Unexpected SHA-256: {path}")


def appimage(app, download=False):
    _, _, url, digest = RELEASES[app]
    path = CACHE / f"{app}.AppImage"
    if download and not path.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(dir=CACHE, delete_on_close=False) as t:
            sp.run(["curl", "-fsSL", "--proto", "=https", url], stdout=t, check=True)
            t.close()
            verify(Path(t.name), digest)
            os.chmod(t.name, 0o700)
            os.link(t.name, path)
    verify(path, digest)
    return path


def sandbox(app, root, home, gui=False):
    # No host home, bus, network, GPU, physical devices or project directory.
    cmd = ["bwrap", "--unshare-all", "--die-with-parent", "--new-session",
           "--clearenv", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp",
           "--dir", "/tmp/runtime", "--bind", home, "/work", "--chdir", "/work",
           "--ro-bind", root, "/app"]
    env = dict(HOME="/work", LC_ALL="C", APPDIR="/app", PATH="/usr/bin:/bin",
               XDG_RUNTIME_DIR="/tmp/runtime", GSETTINGS_BACKEND="memory",
               SSL_CERT_FILE="/etc/ssl/certs/ca-certificates.crt",
               LIBGL_ALWAYS_SOFTWARE="1", WEBKIT_DISABLE_DMABUF_RENDERER="1",
               LD_LIBRARY_PATH=":".join(filter(None, ["/app/bin", os.getenv("SLICER_LIBS"),
                                                      "/app/lib/orca-runtime"])))
    paths = ["/etc/fonts", env["SSL_CERT_FILE"]]
    if Path("/etc/NIXOS").exists() or Path("/run/current-system/sw/share/nix-ld").exists():
        paths += ["/nix/store", "/run/current-system/sw", "/run/opengl-driver", "/bin/sh"]
        cmd += ["--ro-bind", Path(os.environ["NIX_LD"]).resolve(), "/lib64/ld-linux-x86-64.so.2"]
        env["XDG_DATA_DIRS"] = os.environ["XDG_DATA_DIRS"]
        env["PATH"] = "/run/current-system/sw/bin:/bin"
    else:
        paths += ["/usr", "/lib", "/lib64", "/bin", "/etc/ld.so.cache"]
    if gui:
        display = os.environ["DISPLAY"]
        assert display.startswith(":") and display[1:].isdigit()
        paths.append("/tmp/.X11-unix/X" + display[1:])
        cmd += ["--ro-bind", os.environ["XAUTHORITY"], "/auth"]
        env.update(DISPLAY=display, XAUTHORITY="/auth")
    for path in paths:
        cmd += ["--ro-bind", path, path]
    for key, value in env.items():
        cmd += ["--setenv", key, value]
    return cmd + ["/app/bin/" + RELEASES[app][1]]


def exercise(app, tmp, result):
    version, _, url, digest = RELEASES[app]
    sp.run([appimage(app), "--appimage-extract"], cwd=tmp, stdout=sp.DEVNULL, check=True)
    root = tmp / "squashfs-root"
    cli = result / "cli"
    cli.mkdir(parents=True)
    cmd = sandbox(app, root, cli)
    help_text = sp.check_output(cmd + ["--help"], timeout=30, text=True)
    assert version + ":" in help_text
    print(version, flush=True)
    for case in CASES:
        target = cli / case
        target.mkdir()
        shutil.copyfile(tmp / f"{case}.3mf", target / "input.3mf")
        flags = ["--arrange", "0", "--orient", "0", "--info",
                 "--export-3mf", "output.3mf", "input.3mf"]
        with (target / "info.txt").open("w") as log:
            sp.run(sandbox(app, root, target) + flags, stdout=log, stderr=sp.STDOUT,
                   timeout=45, check=True)
    home = tmp / "gui"
    seed(home, app)
    for case in CASES:
        shutil.copyfile(tmp / f"{case}.3mf", home / f"{case}.3mf")
    gui = result / "gui"
    gui.mkdir()
    # Only the child of this private Xvfb session sends X events.
    sp.run(["xvfb-run", "-a", "-s", "-screen 0 1600x1000x24 -dpi 96 -nolisten tcp",
            sys.executable, HERE / "desktop.py", app, tmp, gui], check=True, timeout=480)
    (result / "release.json").write_text(json.dumps(dict(version=version, url=url, sha256=digest)))


def main():
    if not __debug__:
        raise SystemExit("Require Python assertions")
    if sys.argv[1:] == ["fetch"]:
        for app in RELEASES:
            print(appimage(app, download=True))
        return
    result = Path(os.environ["RESULTS"]).resolve()
    result.mkdir(parents=True, exist_ok=False)
    hashes = {f: h for h, f in (line.split() for line in
              Path("docs/m5.5/evidence/SHA256SUMS").read_text().splitlines())}
    for app in RELEASES:
        with tempfile.TemporaryDirectory(dir=os.getenv("SLICER_TMP")) as tmp:
            tmp = Path(tmp)
            for case, path in CASES.items():
                copy = tmp / f"{case}.3mf"
                shutil.copyfile(INPUT / path, copy)
                verify(copy, hashes[path])
            exercise(app, tmp, result / app)
    sp.run([sys.executable, HERE / "check.py", result], check=True)


if __name__ == "__main__":
    main()
