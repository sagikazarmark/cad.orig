"""Drive the compiled public validator at numerical and work boundaries."""
import json, math, os, subprocess
from pathlib import Path

cad=Path(os.environ.get("CARGO_TARGET_DIR","target"))/"release/cad"
base=Path("examples/solid")
results={}
def validate(doc):
    p=subprocess.run([cad,"--json","validate","/dev/stdin"],input=json.dumps(doc).encode(),
                     capture_output=True,timeout=10)
    if p.returncode==0: return "ok"
    assert p.returncode==1,p.stderr
    return json.loads(p.stderr)["diagnostics"][0]["code"]

def sweep(file,id,values,want):
    d=json.loads((base/(file+".json")).read_text())
    p=next(p for p in d["parameters"]["parameters"] if p["id"]==id)
    got=[]
    for v in values:
        p["expr"]={"literal":{"value":v,"unit":{"angle":"deg","two":"scalar"}.get(id,"mm")}}
        got.append(validate(d))
    assert got==want,(id,values,got,want)
    results[f"{file}/{id}/{values[1]}"]=dict(values=values,actual=got)

def around(n):return [math.nextafter(n,-math.inf),n,math.nextafter(n,math.inf)]

assert __debug__
sweep("plate","diameter",around(.1),["shape.span","ok","ok"])
sweep("plate","radius",around(.05),["shape.radius","ok","ok"])
sweep("plate","radius",[29.99499,29.995,29.99501],["ok","shape.radius","shape.radius"])
sweep("plate","width",around(1000.),["ok","ok","shape.span"])
sweep("plate","two",[0,1,2],["pattern.range","ok","ok"])
sweep("plate","two",[4,5,6],["ok","ok","budget.work"])
sweep("plate","two",[15,16,17],["budget.pattern","budget.pattern","pattern.range"])
sweep("plate","px",around(.1),["pattern.range","ok","ok"])
sweep("key","angle",around(3600.),["ok","ok","shape.angle"])
sweep("key","angle",around(-3600.),["shape.angle","ok","ok"])
sweep("common","shift",[1979.9999,1980.,1980.0001],["ok","ok","budget.work"])
sweep("key","angle",around(10000.),["shape.angle","shape.angle","param.range"])
for name,text in [
    ("duplicate","{\"model\":\"solid-part\",\"model\":\"solid-part\"}"),
    ("deep","["*5000+"]"*5000),("array","[0"+",0"*4096+"]"),
    ("size"," "*(2**20+1))]:
    p=subprocess.run([cad,"--json","validate","/dev/stdin"],input=text.encode(),capture_output=True,timeout=10)
    assert p.returncode==1
    results[name]=json.loads(p.stderr)["diagnostics"][0]["code"]
    assert results[name]==dict(duplicate="doc.duplicate",deep="invalid_json",array="budget.array",size="read_config")[name]
print(json.dumps(results,indent=2))
