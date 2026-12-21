"""Synthetic drilled bracket for reference tests. Requires the geometry interpreter."""
from pathlib import Path
import re
import sys
from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut
from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCylinder
from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt
from OCP.STEPControl import STEPControl_Writer, STEPControl_AsIs

root = Path(sys.argv[1])
root.mkdir(exist_ok=True, parents=True)
part = BRepPrimAPI_MakeBox(gp_Pnt(-30, -12, 0), 60, 24, 6).Shape()
for x in range(-24, 25, 8):
    for y in [-7, 7]:
        axis = gp_Ax2(gp_Pnt(x, y, -1), gp_Dir(0, 0, 1))
        part = BRepAlgoAPI_Cut(part, BRepPrimAPI_MakeCylinder(axis, 2, 8).Shape()).Shape()
part = BRepAlgoAPI_Cut(part, BRepPrimAPI_MakeBox(gp_Pnt(24, 9, -1), 8, 6, 8).Shape()).Shape()
writer = STEPControl_Writer()
writer.Transfer(part, STEPControl_AsIs)
path = root / "drilled.step"
writer.Write(str(path))
text = path.read_text()
# Fixed synthetic metadata, independent of the generating machine.
text = re.sub(r"FILE_NAME\(.*?;", "FILE_NAME('M35_HEADER_9fa6bc','2026-01-01T00:00:00',('test'),('test'),'OCCT','test','');",
              text, flags=re.S)
path.write_text(text)
print(len(text), len(re.findall(r"#\d+\s*=", text)))
