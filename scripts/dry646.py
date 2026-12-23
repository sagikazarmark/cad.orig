"""Rehearse Cargo's --dry-run against a read-only sparse loopback registry.

Run inside the isolated viewport workspace after `just package`. Only GETs
for locked dependencies and the three generated packages are served.
"""
import http.server
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import tomllib

cache = Path(os.environ.get("CARGO_HOME",Path.home()/".cargo"))/"registry"
target = json.loads(subprocess.check_output(
    ["cargo","metadata","--locked","--format-version","1","--no-deps"]))["target_directory"]
registry = Path(target)/"package/tmp-registry"
routes = {}
for p in tomllib.loads(Path("Cargo.lock").read_text())["package"]:
    if "source" not in p:
        continue
    name,v = p["name"],p["version"]
    prefix = (str(len(name)) if len(name)<=2 else "3/"+name[0]
              if len(name)==3 else name[:2]+"/"+name[2:4])
    archive = next((cache/"cache").glob(f"index.crates.io-*/{name}-{v}.crate"))
    path = f"{prefix}/{name}"
    idx = cache/"index"/archive.parent.name/".cache"/path
    records = idx.read_bytes().split(b"\0")
    record = records[records.index(v.encode())+1]
    if json.loads(record)["cksum"]!=p["checksum"]:
        raise SystemExit(f"stale sparse cache: {name}-{v}")
    routes["/mirror/"+path]=routes.get("/mirror/"+path,b"")+record+b"\n"
    routes[f"/download/{name}/{v}/download"]=archive
for name in ("dioxus-viewport-core","dioxus-viewport-wgpu","dioxus-viewport"):
    path=f"di/ox/{name}"
    routes["/mirror/"+path]=routes["/"+path]=registry/"index"/path
    routes[f"/download/{name}/0.1.0/download"]=registry/f"{name}-0.1.0.crate"

class Registry(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body=routes.get(self.path)
        if body is None:
            self.send_error(404)
            return
        if isinstance(body,Path):
            body=body.read_bytes()
        self.send_response(200)
        self.send_header("Content-Length",str(len(body)))
        self.end_headers()
        self.wfile.write(body)

with tempfile.TemporaryDirectory() as work, http.server.ThreadingHTTPServer(("127.0.0.1",0),Registry) as server:
    url=f"http://127.0.0.1:{server.server_port}"
    routes["/config.json"]=routes["/mirror/config.json"]=json.dumps(
        dict(dl=url+"/download",api=url)).encode()
    threading.Thread(target=server.serve_forever,daemon=True).start()
    env={k:v for k,v in os.environ.items() if not k.startswith(("CARGO_","GH_","GITHUB_","NPM_"))}
    env.update(CARGO_REGISTRIES_REHEARSAL_INDEX=f"sparse+{url}/",CARGO_NET_RETRY="0",
               CARGO_HOME=work+"/cargo",CARGO_TARGET_DIR=work+"/build",CARGO_BUILD_JOBS="4",
               CARGO_PROFILE_DEV_DEBUG="0",CARGO_HTTP_PROXY="http://127.0.0.1:1",
               NO_PROXY="localhost,127.0.0.1",no_proxy="localhost,127.0.0.1")
    subprocess.run(["cargo","--config",'source.crates-io.replace-with="snapshot"',
                    "--config",f'source.snapshot.registry="sparse+{url}/mirror/"',
                    "publish","--dry-run","--registry","rehearsal","--locked","--workspace",
                    "--exclude","dioxus-viewport-three-d"],env=env,check=True)
