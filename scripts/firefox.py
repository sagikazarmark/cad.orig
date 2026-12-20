"""Run against geckodriver on port 4444, on an isolated display."""
import json, time, urllib.request, os
def req(path, data=None, method='POST'):
    request=urllib.request.Request('http://127.0.0.1:4444/session'+path,
        json.dumps(data).encode() if data else None,{'Content-Type':'application/json'},method=method)
    with urllib.request.urlopen(request) as r:
        return json.load(r)['value']
s=req('',{'capabilities':{'alwaysMatch':{'browserName':'firefox','moz:firefoxOptions':{'binary':os.environ['FIREFOX']}}}})
print(s['capabilities']['browserVersion'])
path='/'+s['sessionId']
try:
    for build in 'ab':
        req(path+'/url',{'url':'http://127.0.0.1:8765/'+build+'/'})
        time.sleep(4)
        print(build,req(path+'/execute/sync',{'script':'''return [document.body.innerText,window.metrics,!!navigator.gpu]''','args':[]}))
finally:
    req(path,method='DELETE')
