"""Original keyed control. Run with the M5 independent reader environment."""
from io import BytesIO
from pathlib import Path
import sys
from zipfile import ZipFile, ZipInfo
import lib3mf
from verify1 import package, mesh_volume

TYPES = '''<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>'''
RELS = '''<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Target="/3D/3dmodel.model" Id="r1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>'''
IDENTITY = (1,0,0,0,1,0,0,0,1,0,0,0)
POSES = [IDENTITY[:9]+(25,35,2), IDENTITY[:9]+(66,41,2),
         (0,1,0,-1,0,0,0,0,1,110,62,2)]


def world(p, m):
    return tuple(sum(a*b for a,b in zip((*p,1),m[i::3])) for i in range(3))


def make(mode):
    resources, build = [], []
    for i, pose in enumerate(POSES):
        oid = min(i+1, 2) if mode == 'shared' else i+1
        mat = IDENTITY if mode == 'baked' else pose
        build.append(f'<item objectid="{oid}" transform="{" ".join(map(str,mat))}"/>')
        if oid <= len(resources):
            continue
        xy = [(-3,1),(15,1),(15,5),(3,5),(3,13),(-3,13)]
        vs = [(x,y,z) for z in (-2, 6 if i == 0 else 3) for x,y in xy]
        if mode == 'baked':
            vs = [world(p, pose) for p in vs]
        fs = []
        for a,b,c in [(0,1,3),(1,2,3),(0,3,5),(3,4,5)]:
            fs.extend([(c,b,a),(a+6,b+6,c+6)])
        for a in range(6):
            b = (a+1)%6
            fs.extend([(a,b,b+6),(a,b+6,a+6)])
        v = ''.join(f'<vertex x="{x}" y="{y}" z="{z}"/>' for x,y,z in vs)
        t = ''.join(f'<triangle v1="{a}" v2="{b}" v3="{c}"/>' for a,b,c in fs)
        resources.append(f'<object type="model" name="key-{oid}" id="{oid}"><mesh>'
                         f'<vertices>{v}</vertices><triangles>{t}</triangles></mesh></object>')
    xml = ('<model xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" '
           'unit="millimeter" xml:lang="en-US"><resources>'+''.join(resources)+
           '</resources><build>'+''.join(build)+'</build></model>')
    buf = BytesIO()
    with ZipFile(buf, 'w') as z:
        for path, text in [('[Content_Types].xml', TYPES), ('_rels/.rels', RELS),
                           ('3D/3dmodel.model', xml)]:
            z.writestr(ZipInfo(path), text)
    data = buf.getvalue()
    meshes, items, _ = package(data, lib3mf.get_wrapper())
    assert len(items) == 3 and len(meshes) == (2 if mode == 'shared' else 3)
    for i, (name, mat) in enumerate(items):
        vs, fs = meshes[name]
        points = [world(p, mat) for p in vs]
        assert points[3] == [(28,40,0),(69,46,0),(105,65,0)][i]
        assert points[7] == [(40,36,8),(81,42,5),(109,77,5)][i]
        assert mesh_volume(points, fs) == [960,600,600][i]
    return data


if __name__ == '__main__':
    dest = Path(sys.argv[1])
    dest.mkdir(parents=True, exist_ok=True)
    for mode in ('shared','distinct','baked'):
        (dest / f'{mode}.3mf').write_bytes(make(mode))
