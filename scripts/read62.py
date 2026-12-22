"""Read actual downloads. Expected geometry comes from plan.md, never the Design."""
from pathlib import Path
import sys, json, math
from itertools import product
from zipfile import ZipFile
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.TopAbs import TopAbs_IN, TopAbs_OUT, TopAbs_SHELL
import lib3mf
import verify1 as v

assert __debug__
wrapper = lib3mf.get_wrapper()

class Directory:
    def __init__(self, path): self.path = path
    def read(self, name): return (self.path/name).read_bytes()

def check(folder, name, bounds, volume, axes=(), probes=()):
    files = Directory(folder)
    solid, = v.step(files, name+'.step', 1)
    assert len(list(v.shapes(solid, TopAbs_SHELL))) == 1
    result = v.measure(solid)
    v.close(result['bounds_mm'], bounds, .0001)
    assert abs(result['volume_mm3']-volume)<.001, (name,result,volume)
    actual = sorted((k,*a) for k,items in v.surfaces(solid)[1].items() for a in items)
    for a,b in zip(actual,sorted(axes),strict=True):
        assert a[0]==b[0]
        v.close(a[1:],b[1:],.0001)
    classify = BRepClass3d_SolidClassifier(solid)
    for point,inside in probes:
        classify.Perform(v.gp_Pnt(*point),1e-7)
        assert classify.State()==(TopAbs_IN if inside else TopAbs_OUT),(name,point)
    meshes,items,_=v.package(files.read(name+'.3mf'),wrapper)
    (part,pose),=items
    assert part=='root' and len(meshes)==1
    v.close(pose,(*v.IDENTITY[:9],max(0,-bounds[0]),max(0,-bounds[1]),-bounds[2]),.05)
    points,faces=meshes[part]
    v.close(v.bounds(points),bounds,.05)
    core=v.mesh_volume(points,faces)
    stl=v.stl(files.read(name+'.stl'),[v.apply(pose,p) for p in points],faces)
    for value in (core,stl): assert abs(value/volume-1)<.002
    for token in [b'solid-part',b'history',b'parameters',b'configuration',b'private.cadproject']:
        for data in (files.read(name+'.step'),files.read(name+'.stl')[:80],
                     ZipFile(folder/(name+'.3mf')).read('3D/3dmodel.model')):
            assert token not in data
    result.update(core=core,stl=stl,pose=pose,axes=actual,probes=len(probes),expected=volume)
    return result

if __name__=='__main__':
    print(json.dumps(check(Path(sys.argv[1]),'box',(-24,-16,0,24,16,6),9216)))
