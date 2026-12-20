"""Independent OCCT reader and binary artifact checks. Run after generating both CLI outputs."""
from collections import Counter
import json, math, struct, sys
from pathlib import Path
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_SOLID, TopAbs_FACE
from OCP.TopoDS import TopoDS
from OCP.TopExp import TopExp_Explorer
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.Bnd import Bnd_Box
from OCP.BRepBndLib import BRepBndLib
from OCP.GeomAbs import GeomAbs_Cylinder, GeomAbs_Plane

def close(a,b,t=.01):
    assert len(a)==len(b) and all(abs(x-y)<=t for x,y in zip(a,b)),(a,b)

def step(path):
    r=STEPControl_Reader()
    r.ReadFile(str(path))
    assert r.TransferRoots()
    s=r.OneShape()
    assert BRepCheck_Analyzer(s).IsValid()
    it=TopExp_Explorer(s,TopAbs_SOLID)
    assert it.More()
    it.Next()
    assert not it.More()
    box=Bnd_Box()
    BRepBndLib.AddOptimal_s(s,box)
    coords=box.CornerMin().Coord()+box.CornerMax().Coord()
    close(coords,bound)
    g=GProp_GProps()
    BRepGProp.VolumeProperties_s(s,g)
    assert abs(g.Mass()/expected-1)<.001
    planes,holes=[],[]
    it=TopExp_Explorer(s,TopAbs_FACE)
    while it.More():
        a=BRepAdaptor_Surface(TopoDS.Face(it.Current()))
        if a.GetType()==GeomAbs_Cylinder:
            c=a.Cylinder()
            assert abs(c.Axis().Direction().Z())>.999999
            holes.append([c.Location().X(),c.Location().Y(),2*c.Radius()])
        elif a.GetType()==GeomAbs_Plane and abs(a.Plane().Axis().Direction().X())>.999999:
            planes.append(a.Plane().Location().X())
        it.Next()
    close(sorted(planes),[-width/2,4-width/2,width/2-4,width/2])
    assert len(holes)==4
    for x in [-47.5,47.5]:
        for y in [(depth-pitch)/2,(depth+pitch)/2]:
            close(min(holes,key=lambda h: math.dist(h[:2],[x,y])),[x,y,13.7])
    return dict(solids=1,volume=g.Mass(),holes=holes,planes=planes,bounds=coords)

def limits(points):
    return [f(axis) for f in (min,max) for axis in zip(*points)]

def stl(path, packed=False):
    data=path.read_bytes()
    n,=struct.unpack_from('<I',data,80)
    assert len(data)==84+50*n
    edges=Counter()
    vol=0
    pts=[]
    for tri in struct.iter_unpack('<12fH',data[84:]):
        a,b,c=tri[3:6],tri[6:9],tri[9:12]
        pts.extend([a,b,c])
        u,v=([x-y for x,y in zip(p,a)] for p in (b,c))
        cross=[u[i-2]*v[i-1]-u[i-1]*v[i-2] for i in range(3)]
        assert math.hypot(*cross)>1e-10
        vol+=sum(x*y for x,y in zip(a,cross))/6
        x,y,z=[tuple(round(k,5) for k in p) for p in (a,b,c)]
        edges.update([(x,y),(y,z),(z,x)])
    assert all(x!=y and edges[y,x]==cnt==1 for (x,y),cnt in edges.items())
    assert abs(vol/expected-1)<.001
    close(limits(pts),[0,0,0,width,depth,10] if packed else bound,.05)
    return dict(volume=vol,triangles=n)

def glb(path):
    b=path.read_bytes()
    magic,v,size,j,kind=struct.unpack_from('<4sIII4s',b)
    assert (magic,v,size,kind)==(b'glTF',2,len(b),b'JSON')
    doc=json.loads(b[20:20+j])
    assert doc['nodes']==[{'mesh':0}]
    pts=[]
    for prim in doc['meshes'][0]['primitives']:
        if prim.get('mode',4)!=4: continue
        a=doc['accessors'][prim['attributes']['POSITION']]
        buf=doc['bufferViews'][a['bufferView']]
        assert (a['type'],a['componentType'])==('VEC3',5126)
        start=j+28+buf.get('byteOffset',0)+a.get('byteOffset',0)
        for i in range(a['count']):
            x,y,z=struct.unpack_from('<fff',b,start+i*buf.get('byteStride',12))
            pts.append([1000*x,-1000*z,1000*y])
    close(limits(pts),bound,.05)
    return limits(pts)

results={}
packed = sys.argv[1:2] == ['--packed']
extra = sys.argv[2:] if packed else sys.argv[1:]
for m,width,depth,pitch in [('nuc7',123.6,117,90.8),('nuc8',125.6,118,90.85)]:
    expected=230*width+8*(10*depth-230)-20*math.pi*6.85**2
    bound=[-width/2,0,0,width/2,depth,10]
    ref=Path('M0-rust-cad-dioxus/fixtures/nuc-v2')/(m.upper()+'-v2-gauge')
    paths=[ref,Path('out')/m/'gauge']+[Path('out')/x/m/'gauge' for x in extra]
    for i,p in enumerate(paths):
        results[str(p)]=dict(step=step(p.with_suffix('.step')),stl=stl(p.with_suffix('.stl'), packed and i>=2),
                             glb_mm=None if p==ref else glb(p.with_suffix('.glb')))
print(json.dumps(results,indent=2))
