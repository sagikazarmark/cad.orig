"""Use geckodriver on port 4485, with a display and a static server."""
import base64
import json
import os
from pathlib import Path
import time
import urllib.request


def req(path, data=None, method='POST'):
    request = urllib.request.Request(
        'http://127.0.0.1:4485/session'+path,
        json.dumps(data).encode() if data else None,
        {'Content-Type': 'application/json'}, method=method)
    with urllib.request.urlopen(request) as r:
        return json.load(r)['value']


out = Path(os.environ.get('RESULTS', 'out/test05'))
out.mkdir(parents=True, exist_ok=True)
s = req('', {'capabilities': {'alwaysMatch': {
    'browserName': 'firefox', 'moz:firefoxOptions': {'binary': os.environ['FIREFOX']}}}})
path = '/'+s['sessionId']
results = {'version':s['capabilities']['browserVersion']}
try:
    for build in ['webgpu', 'webgl', 'auto']:
        url = os.environ.get('URL', 'http://127.0.0.1:8785')
        req(path+'/url', {'url': f'{url}/{build}/?cad'})
        time.sleep(4)
        results[build] = req(path+'/execute/sync', {'script': '''
            const c=document.querySelector('canvas'),s=document.querySelector('section');
            return {text:document.body.innerText, frame:s?.dataset.frame,
                gpu:!!navigator.gpu, pixels:c&&[c.width,c.height],dpr:devicePixelRatio}
        ''', 'args': []})
        if build == 'auto':
            png = req(path+'/screenshot', method='GET')
            (out/'firefox.png').write_bytes(base64.b64decode(png))
finally:
    req(path, method='DELETE')
    (out/'firefox.json').write_text(json.dumps(results,indent=2))
print(results)
