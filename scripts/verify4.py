"""Read trusted local Studio downloads and regenerate in fresh native processes."""
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
import math
import os
import xml.etree.ElementTree as ET
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile
import lib3mf
from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common
from OCP.gp import gp_Trsf, gp_Vec
from OCP.TopAbs import TopAbs_SOLID
from verify1 import (apply, box, close, disjoint, glb, matrix, measure, mesh_volume, shapes,
                     package, plate, step, stl, surfaces)

if not __debug__:
    raise SystemExit("Enable Python assertions to check the M4 exports.")
root = Path(sys.argv[1])
cad = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "release/cad"
wrapper = lib3mf.get_wrapper()
sentinel = b"M4_PRIVATE_SENTINEL"


def section(name, solid, c, n, d):
    """Local planes include the complete swept length, including the open end."""
    planes, cylinders = surfaces(solid)
    holes = sorted(cylinders["y"])
    radius = d / 2
    if name in ("front-rail", "rail-gauge"):
        short = name == "rail-gauge"
        count, x, w, h = (11, 5, 60, 10) if short else (84, 2.5, 420, 8.5)
        assert len(holes) == count and len(planes) == 6
        for i, hole in enumerate(holes):
            close(hole, (x + 5*i, -4.5, radius, 0, 2))
        assert x > radius and 5 > d
        volume = 2*(w*h - count*math.pi*radius**2)
    elif name in ("guide", "head"):
        y = 2 if name == "guide" else 0
        assert len(holes) == 1
        close(holes[0], (0, -4.5, radius, y+2.1, y+3.7))
        a = n/2
        assert (-a, y+2.1, -4.5-a, a, y+2.1, round(-4.5+a, 6)) in planes
        assert (a, y, -4.5-a, a, y+2.1, round(-4.5+a, 6)) in planes
        volume = 10*8*3.7 - n*n*2.1 - math.pi*radius**2*1.6
        if y:
            assert (-1.2, 2, 1.5, 1.2, 150, 1.5) in planes
            volume += 148*2.4*1.5
    elif name == "key":
        assert (8.8, 0, 4.5, 11.2, 47, 4.5) in planes
        volume = 20*60*3 + 47*2.4*1.5 + 13*20*3
    else:
        slide = name == "slide"
        length = 32 if slide else 150
        assert (-c/2, 0, 1.8, c/2, length, 1.8) in planes, planes
        assert (c/2, 0, 0, c/2, length, 1.8) in planes
        assert c > 2.4 and 1.8 > 1.5
        if slide:
            volume = 20*32*5 - c*32*1.8
        else:
            w = int(name[5:-2])-1
            close(box(solid), (-7, -2, -8, w-7, 150, 5))
            close(holes[0], (0, -4.5, radius, -2, 0))
            volume = w*(150*5+2*13) - c*150*1.8 - 2*math.pi*radius**2
    assert abs(measure(solid)["volume_mm3"]-volume) < .001


def expected(case):
    if case == "coupon":
        return {"key": [0,0,0], "slide": [10,0,3], "gauge": [30,0,0], "head": [60,2,0]}
    origins = {"rail": [0]*3, "bearing": [0]*3, "upper": [0]*3}
    bays = [("a",0,25),("b",25,30)] if case == "default" else [
        ("b",0,30),("a",35 if case == "fork" else 30,25)]
    if case == "scale":
        bays = [(f"k{i}",25*i,25) for i in range(10)]
    for key, x, width in bays:
        origins[key+"-guide"] = origins[key+"-deck"] = [x+7.5,0,0]
        if key != "k9":
            origins[key+"-device"] = [x+width/2,5,5]
    return origins


def inspect(case, z, nominal=False, root_shift=None):
    m = json.loads(z.read("manifest.json"))
    assert m["configuration"] == json.loads(z.read("config.json"))
    assert m["units"] == "mm"
    origins = expected(case)
    if root_shift is not None:
        assert case == "fork"
        origins = {k: [x+root_shift, y, z] for k, (x, y, z) in expected("default").items()}
    assert len(origins) == len(m["instances"])
    assert set(origins) == {i["id"] for i in m["instances"]}
    parts = {p["id"]:p for p in m["parts"] if not p["reference"]}
    copies = []
    counts = Counter()
    for i in m["instances"]:
        part = m["parts"][i["part"]]
        counts[part["id"]] += 1
        xyz = origins[i["id"]]
        close(i["pose"]["translation"], xyz)
        close(i["pose"]["rotation"], [0]*3)
        if i["id"].endswith("-device"):
            assert part["reference"]
            assert part["bounds"][1][2]+xyz[2] <= 119
        elif i["id"] in ("bearing", "upper"):
            assert part["reference"]
        else:
            assert not part["reference"]
            copies.append((part["id"], matrix({"rotation":[0]*3,"translation":xyz})))
    sizes = (2.9,6.1,3.8) if case in ("fit","fork","coupon") and not nominal else (2.8,5.9,3.6)
    if case != "fork":
        report = json.loads(z.read("bom.json"))
        assert report == m["subrack"] and z.read("bom.txt").decode() == m["bom_text"]
        assert {line["part"]:line["quantity"] for line in report["bom"] if line["role"]!="purchased"} == counts
        expected_qty = 1 if case == "coupon" else counts["guide"]
        assert {line["part"]:line["quantity"] for line in report["bom"] if line["role"]=="purchased"} == {
            "DIN 562 M3":expected_qty, "M3 screw":expected_qty}
        for line in report["bom"]:
            if line["part"] in counts:
                role = "printable" if case == "coupon" else "study"
                assert line["role"] == (role if line["part"] in parts else "reference")
        assert report["fit"] == m["configuration"]["parameters"]["fit"]
        close([report["side_clearance_mm"],report["roof_clearance_mm"],report["rail_ligament_mm"]],
              [(sizes[0]-2.4)/2,.3,5-sizes[2]])
        assert report["remaining_slots"] == (34 if case=="scale" else 73)
    if case != "coupon":
        tall = case in ("fit","fork") and root_shift is None
        x = root_shift or 0
        close(m["bounds"][0]+m["bounds"][1], (x,-2,-34 if tall else -8.5,x+420,150,143 if tall else 124))
    local, bodies = {}, {}
    for name in parts:
        solid, = step(z, f"parts/{name}.step", 1)
        section(name, solid, *sizes)
        local[name] = measure(solid)
        bodies[name] = solid
    def moved(name,x,y,z):
        t=gp_Trsf()
        t.SetTranslation(gp_Vec(x,y,z))
        return BRepBuilderAPI_Transform(bodies[name],t,True).Shape()
    if case=="coupon":
        for travel in range(16):
            disjoint(bodies["key"],moved("slide",10,travel,3))
    else:
        # Straight axial insertion only. The square head and flange must
        # remain clear too. Deliberately shift past the widest side gap.
        for y in range(-150,1,5):
            disjoint(bodies["guide"],moved("deck-25mm",0,y,0))
        common=BRepAlgoAPI_Common(bodies["guide"],moved("deck-25mm",.4,0,0))
        assert common.IsDone() and list(shapes(common.Shape(),TopAbs_SOLID))
    assert {s.split("/")[1].split(".")[0] for s in z.namelist() if s.startswith("parts/")} == set(parts)
    remaining = [measure(s) for s in step(z, "assembly.step", len(copies))]
    for name, pose in copies:
        feature = local[name]
        center = apply(pose, feature["centroid_mm"])
        world = min(remaining,key=lambda w:math.dist(center,w["centroid_mm"]))
        remaining.remove(world)
        close(world["centroid_mm"],center)
        close(world["bounds_mm"],apply(pose,feature["bounds_mm"][:3])+apply(pose,feature["bounds_mm"][3:]))
        assert abs(world["volume_mm3"]-feature["volume_mm3"]) < .001
    meshes,items,_ = package(z.read("assembly.3mf"),wrapper)
    assert set(meshes)==set(parts) and [i[0] for i in items]==[i[0] for i in copies]
    bed=list(plate(meshes,items,parts))
    if case=="coupon":
        for name,transform in items:
            angle = -90 if name in ("head","rail-gauge") else 0
            close(transform[:9],matrix({"rotation":[angle,0,0],"translation":[0]*3})[:9])
        for name,pts,b in bed:
            assert min(b[:3])>=0 and max(b[3:])<=256 and b[2]==0
            assert b[5] == {"key":6,"slide":5,"rail-gauge":2,"head":3.7}[name]
    for name,(pts,faces) in meshes.items():
        assert abs(mesh_volume(pts,faces)/local[name]["volume_mm3"]-1)<.002
        single,build,_=package(z.read(f"parts/{name}.3mf"),wrapper)
        assert single=={name:(pts,faces)}
        (key,points,_),=plate(single,build,parts)
        stl(z.read(f"parts/{key}.stl"),points,faces)
    glb(z.read("assembly.glb"),meshes,copies,parts,check_normals=True)
    return dict(solids=len(copies),units="mm",fit=sizes,volume_mm3={k:v["volume_mm3"] for k,v in local.items()},
                bed=[(key,b) for key,_,b in bed] if case=="coupon" else None)


def audit(path, private, marked=True):
    def unpack(z):
        assert not z.comment and z.testzip() is None
        for info in z.infolist():
            assert not info.extra and not info.comment
            data=z.read(info)
            for token in [sentinel,b"M35_HEADER_",b"ISO-10303",b"modular-subrack",b"provenance",b"configuration"]:
                assert token not in data and token not in info.filename.encode()
    with ZipFile(path) as z, ZipFile(private) as source:
        for entry in ("config.json","manifest.json","bom.txt","bom.json"):
            assert (sentinel in source.read(entry)) == marked
        expected=["plate.3mf","key.stl","slide.stl","rail-gauge.stl","head.stl"]
        assert z.namelist()==expected
        unpack(z)
        for name in expected[1:]:
            stl_data=z.read(name)
            assert stl_data==source.read("parts/"+name)
            assert stl_data[:80]==bytes(80) and not any(stl_data[132::50]) and not any(stl_data[133::50])
        data=z.read("plate.3mf")
        assert data==source.read("assembly.3mf")
        with ZipFile(BytesIO(data)) as plate_zip:
            unpack(plate_zip)
            fields = {
                "model":{"unit","{http://www.w3.org/XML/1998/namespace}lang"},
                "object":{"id","name","type"}, "item":{"objectid","transform"},
                "vertex":{"x","y","z"}, "triangle":{"v1","v2","v3"},
                "Default":{"Extension","ContentType"}, "Relationship":{"Target","Id","Type"},
                **{tag:set() for tag in ("Types","Relationships","resources","build","mesh","vertices","triangles")}
            }
            for entry in plate_zip.namelist():
                raw=plate_zip.read(entry)
                assert b"<!" not in raw and raw.count(b"<?")==1
                for el in ET.fromstring(raw).iter():
                    assert not (el.text or "").strip() and not (el.tail or "").strip()
                    assert set(el.attrib)==fields[el.tag.split("}")[-1]]
        meshes,_,_=package(data,wrapper)
        assert set(meshes)=={name[:-4] for name in expected[1:]}
        return {name:len(z.read(name)) for name in expected}


def nominal_coupon(tmp):
    """Regenerate the unmarked public example, then vary private fields alone."""
    doc=json.loads(Path("examples/subrack-coupon.json").read_text())
    source=Path(tmp)/"nominal.json"
    result={}
    for marked in (False,True):
        if marked:
            doc["parameters"]["fit"]["provenance"]=sentinel.decode()
            doc["parameters"]["bays"][0]["label"]=sentinel.decode()
        source.write_text(json.dumps(doc))
        out=Path(tmp)/("marked" if marked else "nominal")
        subprocess.run([cad,"generate",source,"--out",out,"--format","zip"],check=True)
        private=out/"bundle.zip"
        plate_zip=out/"prototype.zip"
        sizes=audit(plate_zip,private,marked)
        with ZipFile(private) as z:
            for entry in ("bom.txt","bom.json"):
                assert (out/entry).read_bytes()==z.read(entry)
            if not marked:
                result=inspect("coupon",z,nominal=True)
                result["members_bytes"]=sizes
                result["sha256"]=sha256(plate_zip.read_bytes()).hexdigest()
            else:
                assert sha256(plate_zip.read_bytes()).hexdigest()==result["sha256"]
                result["private_fields_independent"]=True
    return result


def limits(tmp):
    """Challenge the shortest guided bay at both boundaries, and a seam crossing."""
    doc=json.loads(Path("examples/subrack.json").read_text())
    p=doc["parameters"]
    p["bays"]=[dict(p["bays"][0],id=str(x),slot=x,slots=3,device="Slim12") for x in (0,41,81)]
    p["fit"].update(channel_dmm=27,nut_dmm=57,bore_dmm=32)
    test=Path(tmp)/"limit.json"
    test.write_text(json.dumps(doc))
    out=Path(tmp)/"limit"
    subprocess.run([cad,"generate",test,"--out",out,"--format","zip"],check=True)
    with ZipFile(out/"bundle.zip") as z:
        rail,=step(z,"parts/front-rail.step",1)
        section("front-rail",rail,2.7,5.7,3.2)
        deck,=step(z,"parts/deck-15mm.step",1)
        section("deck-15mm",deck,2.7,5.7,3.2)
        assembly=step(z,"assembly.step",7)
        decks=sorted(box(s) for s in assembly if box(s)[1]==-2)
        assert [(d[0],d[3]) for d in decks]==[(.5,14.5),(205.5,219.5),(405.5,419.5)]
    # Check every P1 bore value including D34 through real solids.
    p["coupon"]=True
    p["fit"]["bore_dmm"]=34
    test.write_text(json.dumps(doc))
    out=Path(tmp)/"gauge"
    subprocess.run([cad,"generate",test,"--out",out,"--format","zip"],check=True)
    with ZipFile(out/"bundle.zip") as z:
        for name in ["rail-gauge","head","slide","key"]:
            solid,=step(z,f"parts/{name}.step",1)
            section(name,solid,2.7,5.7,3.4)
    return decks


def main():
    results={}
    with TemporaryDirectory(dir=root) as tmp:
        results["boundary_decks_mm"]=limits(tmp)
        results["nominal_coupon"]=nominal_coupon(tmp)
        for case in ["default","swapped","fit","coupon","fork","scale"]:
            native=Path(tmp)/case
            path=Path(tmp)/"source.json"
            with ZipFile(root/f"{case}.zip") as z:
                path.write_bytes(z.read("config.json"))
                browser=inspect(case,z)
            subprocess.run([cad,"generate",path,"--format","zip","--out",native],check=True)
            with ZipFile(native/"bundle.zip") as z:
                assert inspect(case,z)==browser
            results[case]=browser
            if case=="coupon":
                audit(root/"prototype.zip",root/"coupon.zip")
                audit(native/"prototype.zip",native/"bundle.zip")
                with ZipFile(root/"coupon.zip") as z:
                    assert (root/"coupon.3mf").read_bytes()==z.read("assembly.3mf")
                    assert (root/"slide.3mf").read_bytes()==z.read("parts/slide.3mf")
                info=subprocess.check_output(["prusa-slicer","--datadir",tmp,"--info",root/"coupon.3mf"],text=True)
                assert info.count("manifold = yes")==4
                results["slicer_manifold"]=4
    (root/"geometry.json").write_text(json.dumps(results,indent=2)+"\n")
    print("OCP + lib3mf native/worker parity; prototype audit and slicer import passed")


if __name__=="__main__":
    main()
