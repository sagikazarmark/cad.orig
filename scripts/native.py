"""Vulkan smoke test. Run from the repository root; only drives a new Xvfb."""
import os
from pathlib import Path
import re
import subprocess as sp
import time


def smoke():
    scale = float(os.environ["WINIT_X11_SCALE_FACTOR"])

    def px(css):
        return round(css * scale)

    out = Path(os.environ.get("NATIVE_OUT", "out/native-test"))
    out.mkdir(parents=True, exist_ok=True)
    log = out / "native.log"

    def x(*args):
        return sp.check_output(["xdotool", *map(str, args)], text=True, timeout=15).strip()

    def expect(pattern, count=1):
        end = time.monotonic() + 10
        while time.monotonic() < end and proc.poll() is None:
            if len(re.findall(pattern, log.read_text())) >= count:
                return
            time.sleep(.05)
        raise RuntimeError(f"missing {pattern} x{count}\n{log.read_text()}")

    def capture(name):
        time.sleep(.25)  # allow Vello composition and X11 presentation after CAD draw
        path = out / f"native-{name}.png"
        sp.run(["import", "-window", win, "-strip", path], check=True, timeout=10)
        raw = sp.check_output(["magick", path, "-depth", "8", "rgb:-"])
        dimensions = sp.check_output(["magick", "identify", "-format", "%w %h", path])
        width, height = map(int, dimensions.split())
        assert len(raw) == width * height * 3
        # Compare canvas interiors, excluding text, margins and shared status.
        halves = [(px(32), width//2-px(10)), (width//2+px(10), width-px(32))]
        return tuple(
            b"".join(raw[(y*width+a)*3:(y*width+b)*3] for y in range(px(160), height-px(120)))
            for a, b in halves
        )

    def click(x0, y0, button=1):
        x("mousemove", "--window", win, px(x0), px(y0), "click", button)

    def drag(x0, y0, dx, dy):
        x("mousemove", "--window", win, px(x0), px(y0), "mousedown", 1,
          "mousemove", "--window", win, px(x0+dx), px(y0+dy), "mouseup", 1)

    def selected(views):
        counts = [v.count(highlight) for v in views]
        print("highlight pixels:", counts)
        assert min(counts) > 500, counts

    highlight = bytes((255, 150, 36))
    with log.open("w") as stream:
        proc = sp.Popen([os.environ.get("NATIVE_BIN", "target/release/native")],
                        stdout=stream, stderr=sp.STDOUT)
    try:
        expect(r"draw view=", 2)
        expect(r"backend: Vulkan", 2)
        win = x("search", "--onlyvisible", "--pid", proc.pid).splitlines()[0]
        x("windowfocus", win)
        x("key", "F2")
        expect(r"stats ms=")
        start = capture("start")
        x("key", "F2")
        expect(r"stats ms=", 2)
        time.sleep(2)
        x("key", "F2")
        expect(r"stats ms=", 3)
        _, a, b = re.findall(r"stats ms=(\d+) paints=(\d+) draws=(\d+)", log.read_text())
        assert int(b[0]) - int(a[0]) >= 1900 and a[1:] == b[1:], (a, b)

        click(710, 248)
        expect(r"pick view=1 .*hit=Some")
        picked = capture("picked")
        selected(picked)
        click(710, 350)
        expect(r"pick view=1 .*hit=None")
        assert capture("cleared") == start
        # Pick an interior pixel in the perspective image and verify that
        # the same face lights up on both views as in the orthographic pick.
        spans = list(re.finditer(re.escape(highlight * 20), picked[0]))
        index = spans[len(spans)//2].start() // 3 + 10
        y, x0 = divmod(index, px(480)-px(32)-px(10))
        click(32+x0/scale, 160+y/scale)
        expect(r"pick view=0 .*hit=Some")
        assert capture("perspective") == picked
        click(710, 350)
        expect(r"pick view=1 .*hit=None", 2)

        drag(240, 340, 48, 36)
        expect(r"drag view=0 pan=false")
        orbit = capture("orbit")
        assert orbit[0] != start[0] and orbit[1] == start[1]
        x("keydown", "Shift_L")
        drag(710, 340, 45, 28)
        x("keyup", "Shift_L")
        expect(r"drag view=1 pan=true")
        pan = capture("pan")
        assert pan[0] == orbit[0] and pan[1] != orbit[1]
        click(710, 345, 4)
        expect(r"wheel view=1 dy=-")
        zoom = capture("zoom")
        assert zoom[0] == pan[0] and zoom[1] != pan[1]
        click(332, 82)
        assert capture("fit") == orbit
        click(441, 82)
        assert capture("reset") == start
        click(561, 82)
        expect(r"edges=false", 2)
        assert all(a != b for a, b in zip(capture("solid"), start))
        click(561, 82)

        x("windowsize", win, px(1120), px(740))
        expect(r"texture view=", 4)
        capture("resized")
        click(835, 268)
        expect(r"pick view=1 .*hit=Some", 2)
        selected(capture("resized-pick"))
        click(85, 82)
        expect(r"generate rev=2 model=nuc8 gap_mm=0\.30")
        expect(r"draw view=. rev=2 face=None", 2)
        changed = capture("changed")
        click(218, 82)
        expect(r"generate rev=3 model=nuc8 gap_mm=0\.60")
        expect(r"draw view=. rev=3 face=None", 2)
        edited = capture("edited")
        assert all(a != b for a, b in zip(changed, edited))
        assert log.read_text().count("upload view=") == 6
        print(f"Native smoke passed: {out}")
    finally:
        proc.terminate()
        proc.wait(timeout=10)


if __name__ == "__main__":
    env = os.environ.copy()
    for key in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY"):
        env.pop(key, None)
    env.update(WGPU_BACKEND="vulkan", WINIT_X11_SCALE_FACTOR=env.get("NATIVE_SCALE", "1"))
    sp.run(["xvfb-run", "-a", "-n", str(100 + os.getpid() % 1000),
            "-s", "-screen 0 2400x1600x24 -nolisten tcp",
            "python3", "-c", "from scripts.native import smoke; smoke()"],
           env=env, check=True)
