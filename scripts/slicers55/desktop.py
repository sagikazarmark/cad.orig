"""Drive the pinned GTK layouts at 1600x1000, without a window manager."""
from pathlib import Path
import shutil
import subprocess as sp
import sys
import time
from zipfile import is_zipfile

from run import CASES, sandbox


def x(*args):
    return sp.check_output(["xdotool", *map(str, args)], text=True, timeout=5).strip()


def wait(test, seconds=10):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        value = test()
        if value:
            return value
        time.sleep(.15)
    raise TimeoutError(x("search", "--onlyvisible", "--name", ".", "getwindowname", "%@"))


def window(title):
    def find():
        try:
            return x("search", "--onlyvisible", "--name", title)
        except sp.CalledProcessError:
            return None
    return wait(find, 45 if title.startswith("^edited") else 8)


def click(xpos, ypos):
    x("mousemove", xpos, ypos, "click", 1, "sleep", .3)


def dialog(title, name, save=False):
    win = window(title)
    x("windowfocus", win, "sleep", .3, "key", "ctrl+a" if save else "ctrl+l", "sleep", .2)
    x("type", "--delay", 20, f"/work/{name}.3mf")
    x("sleep", .35, "key", "Return")


def shot(name):
    sp.run(["magick", "import", "-window", "root", "-crop", "1200x800+200+100",
            "+repage", out / f"{name}.png"], timeout=10, check=True)


def menu(y):
    x("windowfocus", main)
    click(240, 114)
    click(278, y + (0 if bambu else 6))


def save(name):
    menu(242)
    dialog("^Save file as", name, True)
    file = home / f"{name}.3mf"
    wait(lambda: file.exists() and is_zipfile(file), 15)
    time.sleep(.5)
    shutil.copyfile(file, out / file.name)
    print(app, name, flush=True)


def scale(case, route):
    # Clear the import selection. Open targets the second identical key
    # (rotated third item); Add targets the unrotated middle control.
    x("windowfocus", main)
    click(1110, 665)
    if not bambu:
        click(270,590 if case=="edited" else 562 if route=="open" else 534)
    elif case == "edited":
        click(1145, 421)
    else:
        click(270,690 if route=="open" else 671)
    time.sleep(.5)
    shot("target-" + route + case)
    click(1215 if bambu else 1060, 200 if bambu else 192)
    time.sleep(.5)
    shot("panel-" + route + case)
    x("mousemove",1140,283 if bambu else 259,"sleep",.45,"mousedown",1,
      "sleep",.2,"mouseup",1,"sleep",.4)
    shot("field-" + route + case)
    x("key", "ctrl+a","sleep",.3)
    x("type", "--delay",100, "110")
    shot("input-" + route + case)
    x("key", "Return", "sleep", .8, "mousemove", 30, 30)
    name = "scale-" + route + case
    shot(name)
    click(1110,665)
    save(name)


def tour():
    global main
    main = window("^edited( - OrcaSlicer)?$")
    assert "1200x800" in x("getwindowgeometry", main)
    time.sleep(2)
    x("windowfocus", main)
    click(375, 548 if bambu else 419)  # Objects
    shot("startup")
    save("startup")
    x("windowfocus", main)
    click(1110, 665)  # clear initial select-all
    pos = 1145 if bambu else 1130
    click(pos, 421)  # part-004, left of its identical sibling
    shot("selected")
    x("mousedown", 1, "sleep", .2, "mousemove", pos-15, 421, "sleep", .2,
      "mousemove", pos-40, 421, "sleep", .2, "mouseup", 1, "sleep", .6)
    shot("moved")
    save("moved")
    for case in CASES:
        for route in ("open", "add"):
            menu(143)  # File > New Project
            window("^Untitled( - OrcaSlicer)?$")
            time.sleep(.6)
            x("windowfocus", main)
            if route == "add":
                add_button = (819, 198) if bambu else (748, 191)
                click(*add_button)
                dialog("^Choose one or more files", case)
            else:
                menu(167)
                dialog("^Choose one file", case)
            time.sleep(1.5)
            x("mousemove", 30, 30)
            shot(route + case)
            save(route + case)
            if case in ("shared", "distinct", "baked") or (case=="edited" and route=="open"):
                scale(case, route)


if __name__ == "__main__":
    app, tmp, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
    bambu = app == "bambu"
    home = tmp / "gui"
    cmd = sandbox(app, tmp / "squashfs-root", home, gui=True)
    with (out / "app.log").open("w") as log:
        proc = sp.Popen(cmd + ["/work/edited.3mf"], stdout=log, stderr=sp.STDOUT)
        try:
            tour()
        except Exception:
            shot("failure")
            raise
        finally:
            proc.kill()
            proc.wait()
