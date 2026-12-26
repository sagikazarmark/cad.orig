"""Rebuild the corpus only through the public CLI. Synthetic inputs only."""
from pathlib import Path
import json, os, subprocess, sys

root = Path(sys.argv[1])
samples = Path("examples/solid")
cad = Path(os.environ.get("CARGO_TARGET_DIR","target"))/"release/cad"
edits_by_design={
    "plate":["wide","diameter","suppressed","restored","swapped","renamed","undo","redo"],
    "case":["wider","walls"],"bracket":["larger","moved"],"ring":["bigger"],
}

def save(path, data):
    with path.open("x") as f:
        json.dump(data, f, indent=2)

def read(path):
    return json.loads(path.read_text())

def run(*args, fail=False, binary=cad):
    p = subprocess.run([binary, "--json", *args], capture_output=True, timeout=30)
    assert p.returncode == int(fail), (args,p.returncode,p.stdout[-400:],p.stderr[-400:])
    return (p.stderr if fail else p.stdout).decode()

def variants():
    root.mkdir(parents=True,exist_ok=True)
    docs=root/"designs"
    docs.mkdir()
    solid,=[m for m in json.loads(run("list")) if m["id"]=="solid-part"]
    assert solid["version"]==2
    schema=json.loads(run("schema","solid-part"))
    assert schema==read(Path("docs/roadmap/solid-v2.schema.json"))
    # Account for the exact v2 additions, then check every historical
    # operation contract. This compares schemas only, never user data.
    cases=schema['properties']['history']['items']['properties']['op']['oneOf']
    assert cases.pop(0)['required']==['sketch']
    def roles(value):
        if isinstance(value,list):
            return sum(map(roles,value))
        if isinstance(value,dict):
            if value.get('enum')==['solid','pattern','sketch','selection']:
                value['enum'].pop()
                value['enum'].pop()
                return 1
            return sum(map(roles,value.values()))
        return 0
    for tag in ("extrude","additive","pocket"):
        case=cases.pop(0)
        assert case['required']==[tag]
        op=case['properties'][tag]
        ports=['sketch'] if tag=='extrude' else ['target','sketch']
        assert op['required']==ports+['profile','direction','depth']
        assert not op['additionalProperties']
        fields=op['properties']
        assert fields['direction']['enum']==['positive','negative']
        assert fields['profile']=={'type':'string'}
        if tag=='pocket':
            assert fields['depth']=={'oneOf':[
                {'type':'string','enum':['through_all']},
                {'type':'object','properties':{'blind':{'type':'string'}},
                 'required':['blind'],'additionalProperties':False}]}
        else:
            assert fields['depth']=={'type':'string'}
        for port in ports:
            assert fields[port]==schema['properties']['root']
            assert roles(fields[port])==1
    case=cases.pop(0)
    assert case['required']==['revolve']
    op=case['properties']['revolve']
    assert op['required']==['sketch','profile','axis','angle','direction']
    assert not op['additionalProperties']
    fields=op['properties']
    assert fields['direction']['enum']==['positive','negative']
    for key in ('profile','axis','angle'):
        assert fields[key]=={'type':'string'}
    assert fields['sketch']==schema['properties']['root']
    assert roles(fields['sketch'])==1
    case=cases.pop(0)
    assert case['required']==['selection'] and not case['additionalProperties']
    op=case['properties']['selection']
    assert op['required']==['target','reference'] and not op['additionalProperties']
    target=op['properties']['target']
    assert target==schema['properties']['root'] and roles(target)==1
    reference=op['properties']['reference']
    assert reference['required']==['lineage','member'] and not reference['additionalProperties']
    member=reference['properties']['member']['oneOf']
    assert member==[{'type':'object','properties':{tag:{'type':'string'}},'required':[tag],
                     'additionalProperties':False} for tag in ('edge','face')]
    lineage=reference['properties']['lineage']
    assert lineage['required']==['extrusion','sketch','profile','corners','sides']
    assert not lineage['additionalProperties']
    for key in ('corners','sides'):
        assert lineage['properties'][key]=={'type':'array','items':{'type':'string'},'minItems':4,'maxItems':4}
    cut=lineage['properties']['cut']
    assert cut['required']==['feature','sketch','profile','circle','center','direction']
    assert not cut['additionalProperties']
    assert cut['properties']['direction']['enum']==['positive','negative']
    for obj in [cut,lineage]:
        for key in obj['required'][:-1 if obj==cut else -2]:
            assert obj['properties'][key]=={'type':'string'}
    for tag,size in [('fillet','radius'),('chamfer','setback')]:
        case=cases.pop(0)
        assert case['required']==[tag] and not case['additionalProperties']
        op=case['properties'][tag]
        assert op['required']==['target','selection','expected',size] and not op['additionalProperties']
        fields=op['properties']
        assert fields['expected']==reference and fields[size]=={'type':'string'}
        for port in ['target','selection']:
            assert fields[port]==schema['properties']['root']
            assert roles(fields[port])==1
    assert roles(schema)==11
    assert schema==read(Path("docs/m6.45/schema.json"))
    hole,=[c for c in cases if c['required']==['surface_hole']]
    cases.remove(hole)
    assert schema==read(Path("docs/m6.4/schema.json"))
    added={'obround','stepped','tapered','mirror'}
    assert {case['required'][0] for case in cases[3:7]}==added
    del cases[3:7]
    assert schema==read(Path("docs/m6.1/schema.json"))
    traces={}
    for path in sorted(samples.glob("*.replay.json")):
        name=path.name.split(".")[0]
        result=json.loads(run("solid","replay",path,"--evaluate","--out",root/name))
        d=read(root/name/"design.json")
        assert d["model_version"]==2 and d==read(samples/(name+".json"))
        save(docs/(name+".json"),d)
        traces[name]=result["changes"]
        assert "Ok" in traces[name][0]["build"]
    for name,names in edits_by_design.items():
        edits=read(samples/(name+".edits.json"))
        for i,key in enumerate(names,1):
            transcript=root/(key+".edits")
            save(transcript,edits[:i])
            rows=json.loads(run("solid","replay",transcript,"--source",docs/(name+".json"),
                                "--evaluate","--out",root/key))["changes"]
            assert rows[:-1]==traces.get(name+".edits",[])
            traces[name+".edits"]=rows
            d=read(root/key/"design.json")
            save(docs/(key+".json"),d)
            plan=json.loads(run("solid","explain",root/key/"design.json"))["plan"]
            assert plan["signature"]==rows[-1]["signature"]
    assert [r["work"]["kernel_calls"] for r in traces["plate.edits"]][4:]==[0]*4
    save(root/"replay.json",traces)
    for name,base in [("row","plate"),("nested","row"),("turn","common")]:
        run("solid","apply",docs/(base+".json"),samples/(name+".apply.json"),"--out",root/name)
        save(docs/(name+".json"),read(root/name/"design.json"))
    run("solid","apply",docs/"common.json",samples/"disjoint.apply.json","--out",root/"bad")
    run("solid","apply",root/"bad/design.json",samples/"repair.apply.json","--out",root/"repair")
    assert read(root/"repair/design.json")==read(docs/"common.json")
    errors={}
    def control(name,source,changes,code):
        d=read(docs/(source+".json"))
        payload=d["parameters"]
        for p in payload["parameters"]:
            if p["id"] in changes:
                p["expr"]=dict(literal=dict(value=changes[p["id"]],unit="scalar" if p["id"]=="two" else "deg" if p["id"]=="angle" else "mm"))
        if name.startswith("union"):
            payload["history"][-1]["op"]={"union":payload["history"][-1]["op"]["intersection"]}
        if name=="split":
            payload["history"][1]["op"]["box"]["width"]="wall"
        file=root/(name+".invalid")
        save(file,d)
        errors[name]=code
    for key,source,changes,code in [
        ("flat","common",{"side":0},"shape.span"),("radius","plate",{"radius":30},"shape.radius"),
        ("small-radius","plate",{"radius":.0499999},"shape.radius"),
        ("huge","plate",{"two":1e300},"param.range"),
        ("diam","ring",{"outer":0.09},"shape.span"),("collapsed","case",{"wall":25},"shape.span"),
        ("far","key",{"x":2000},"budget.work"),("angle","key",{"angle":3601},"shape.angle"),
        ("count","plate",{"two":9999},"pattern.range"),("fraction","plate",{"two":1.5},"pattern.range"),
        ("disjoint","common",{"shift":20},"build.empty"),("tangent","common",{"shift":10},"build.empty"),
        ("union-disjoint","common",{"shift":20},"build.multiple"),("union-tangent","common",{"shift":10},"build.overlap"),
        ("ineffective","key",{"x":50},"build.cut"),("gone","ring",{"inner":22},"build.empty"),
        ("split","case",{"floor":-1,"inner_d":54},"build.multiple")]:
        control(key,source,changes,code)
    for key,code in [
        ("positional-design","doc.object"),("positional-port","doc.encoding"),
        ("tagged-unit","doc.encoding"),("tagged-role","doc.encoding"),
        ("wrong-role","port.type"),("wrong-units","param.units"),
        ("unsupported-bypass","feature.suppressed"),("missing-root","root.invalid"),
        ("inactive-cycle","graph.cycle")]:
        d=read(docs/"plate.json")
        p=d["parameters"]
        cut=p["history"][-1]
        if key=="positional-design":d=[1,"solid-part",2,p]
        if key=="positional-port":cut["op"]["difference"]["target"]=["blank","solid"]
        if key=="tagged-unit":p["parameters"][0]["expr"]["literal"]["unit"]={"mm":None}
        if key=="tagged-role":p["root"]["role"]={"solid":None}
        if key=="wrong-role":cut["op"]["difference"]["cutters"][0]["role"]="solid"
        if key=="wrong-units":p["parameters"][0]["expr"]["literal"]["unit"]="deg"
        if key=="unsupported-bypass":p["history"][0]["suppressed"]=True
        if key=="missing-root":p["root"]["id"]="missing"
        if key=="inactive-cycle":
            p["root"]["id"]="blank"
            cut["op"]["difference"]["target"]["id"]="holes"
        save(root/(key+".invalid"),d)
        errors[key]=code
    save(root/"errors.json",errors)
    invalid={"cycle":("graph.cycle","/parameters/0"),"duplicate":("doc.duplicate","/parameters/history"),
             "future":("model.version","/model_version")}
    assert {file.stem for file in samples.glob("invalid/*.json")}==invalid.keys()
    for name,expected in invalid.items():
        diagnostic,=json.loads(run("validate",samples/"invalid"/(name+".json"),fail=True))["diagnostics"]
        assert not diagnostic["warning"] and (diagnostic["code"],diagnostic["path"])==expected
    run("validate","experiments/m6/fixtures/plate.json",fail=True)
    # Bounded longer active history, not a feature-cache benchmark.
    d=read(docs/"common.json")
    for i in range(29):
        f=dict(id=f"extra_{i}",label="Placement",suppressed=False,
               op=dict(translate=dict(input=d["parameters"]["root"],x="shift",y="zero",z="zero")))
        d["parameters"]["history"].append(f)
        d["parameters"]["root"]=dict(id=f["id"],role="solid")
    save(docs/"long.json",d)
    # Legitimate unchanged common.
    d=read(docs/"common.json")
    d["parameters"]["parameters"][-1]["expr"]["literal"]["value"]=0
    save(docs/"same.json",d)
    print("Replayed",len(list(docs.glob("*.json"))),"states;",len(errors),"negative controls")

def native():
    target=root/"native"
    target.mkdir()
    docs=root/"designs"
    traces=read(root/"replay.json")
    evaluated={name:rows[-1] for name,rows in traces.items() if not name.endswith(".edits")}
    for name,names in edits_by_design.items():
        evaluated.update(zip(names,traces[name+".edits"],strict=True))
    for file in sorted(docs.glob("*.json")):
        name=file.stem
        out=root/("job-"+name)
        run("validate",file)
        run("generate",file,"--out",out,"--format","step,stl,3mf")
        manifest=read(out/"manifest.json")
        assert [p["id"] for p in manifest["parts"]]==["root"]
        assert len(manifest["instances"])==1
        if name in evaluated:
            assert abs(evaluated[name]["build"]["Ok"]-manifest["parts"][0]["volume_mm3"])<.000001,name
        for ext in ["step","stl","3mf"]:
            (target/(name+"."+ext)).write_bytes((out/"parts"/("root."+ext)).read_bytes())
        run("inspect",target/(name+".step"))
    diagnostics={}
    for name,code in read(root/"errors.json").items():
        result=run("generate",root/(name+".invalid"),"--out",root/("no-"+name),fail=True)
        diagnostic=json.loads(result)["diagnostics"][0]
        assert diagnostic["code"]==code and not diagnostic["warning"],(name,result)
        diagnostics[name]=diagnostic
        assert not list((root/("no-"+name)).glob("**/*"))
    save(root/"diagnostics.json",diagnostics)
    run("project","pack",docs/"plate.json",root/"bad/design.json","--out",root/"v1")
    v1=root/"v1/project.cadproject.json"
    p=read(v1)
    assert p["project_version"]==1
    run("project","extract",v1,p["documents"][1]["id"],"--out",root/"extracted")
    assert read(root/"extracted/design.json")==read(root/"bad/design.json")
    for trash in [False,True]:
        p["documents"][1]["trashed"]=trash
        for version in [1,3]:
            p["documents"][1]["design"]["model_version"]=version
            path=root/f"version-{version}-{trash}.json"
            save(path,p)
            before=path.read_bytes()
            diagnostic,=json.loads(run("project","validate",path,fail=True))["diagnostics"]
            assert diagnostic==dict(code="project",path="",warning=False,
                                    message="/documents/1/design/model_version: model.version")
            assert path.read_bytes()==before
    plan=root/"plan/project.cadproject.json"
    report=json.loads(run("prepare","arrange",docs/"plate.json","--out",plan.parent))
    assert report["valid"] and read(plan)["project_version"]==2
    run("prepare","export",plan,"--plate","1","--out",root/"planned")
    (target/"planned.3mf").write_bytes((root/"planned/plate-001.3mf").read_bytes())
    save(root/"placement.json",report)
    for name in ("wide","plate"):
        p=read(plan)
        p["documents"][0].update(design=read(docs/(name+".json")),revision=2 if name=="wide" else 3)
        stale=root/("stale-"+name)
        save(stale,p)
        run("prepare","export",stale,"--plate","1","--accept-recentering","--out",root/"blocked",fail=True)
    if "PRE_CAD" in os.environ:
        for f in [plan,v1]:
            before=f.read_bytes()
            run("project","validate",f,fail=True,binary=os.environ["PRE_CAD"])
            assert f.read_bytes()==before
    print("Native builds, controls, v1/v2, extraction and stale plan rejection passed")

if __name__=="__main__":
    assert __debug__
    {"replay":variants,"native":native}[sys.argv[2]]()
