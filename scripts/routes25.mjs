// Actual cold requests for both applications, including dedicated worker traffic.
import {createServer} from 'node:http';
import {readFileSync,readdirSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {extname} from 'node:path';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
import {session,diagnostics} from './browser05.mjs';

const mime = {'.wasm':'application/wasm','.js':'text/javascript','.css':'text/css','.html':'text/html'};
function app(root, editor) {
  const assets = {}, responses = new Map(), routes = {};
  for (const dir of [editor,'cad','forms']) {
    for (const file of readdirSync(`${root}/${dir}`,{recursive:true}).sort()) {
      if (!mime[extname(file)]) continue;
      const path = `${dir}/${file}`;
      const raw = readFileSync(`${root}/${path}`);
      const data = gzipSync(raw,{level:9});
      assets[path] = {bytes:raw.length,gzip9:data.length,sha256:createHash('sha256').update(raw).digest('hex')};
      responses.set(path,data);
    }
  }
  let requests;
  const server = createServer((req,res)=>{
    const url = new URL(req.url,'http://localhost');
    const key = url.pathname.slice(1)+(url.pathname.endsWith('/')?'index.html':'');
    if (!responses.has(key)) return res.writeHead(404).end();
    requests.push(key);
    res.writeHead(200,{'Content-Type':mime[extname(key)],'Content-Encoding':'gzip',
      'Cache-Control':'no-store','Content-Length':assets[key].gzip9}).end(responses.get(key));
  });
  const samples = [];
  async function measure(page,preview,round) {
    const name = preview ? editor : 'forms';
    requests = [];
    await page.addInitScript(()=>{
      const stream = WebAssembly.instantiateStreaming;
      WebAssembly.instantiateStreaming = async (...args)=>{
        const start = performance.now();
        const result = await stream(...args);
        window.streamMs = performance.now()-start;
        return result;
      };
      new MutationObserver(()=>{
        if (document.querySelector('input[name="/bore"]')) window.mountMs ??= performance.now();
      }).observe(document,{subtree:true,childList:true});
    });
    await page.goto(`http://127.0.0.1:${server.address().port}/${name}/?${preview?'model=washer&debug':'washer'}`);
    await page.waitForFunction(preview=>{
      if (!window.mountMs) return false;
      if (!preview) return !!document.querySelector('output[data-valid=true]');
      const e = JSON.parse(document.querySelector('main')?.dataset.engine||'null');
      return e?.can_export && JSON.parse(document.querySelector('section')?.dataset.frame||'null')?.revision===e.accepted;
    },preview);
    assert.equal(page.workers().length,Number(preview));
    assert(requests.includes(`${name}/${name}.js`) && requests.includes(`${name}/${name}_bg.wasm`));
    if (preview) assert(requests.includes(`${name}/engine-worker.js`));
    const timings = await page.evaluate(preview=>({
      mountMs,streamMs,readyMs:preview?JSON.parse(document.querySelector('section').dataset.frame).submitted:mountMs
    }),preview);
    samples.push({round,name,...timings});
    const row = {requests:requests.sort()};
    if (preview) row.device = await diagnostics(page);
    for (const field of ['bytes','gzip9']) row[field] = requests.reduce((n,k)=>n+assets[k][field],0);
    if (round) assert.deepEqual(row,routes[name]);
    else routes[name] = row;
  }
  return {server,measure,data:{assets,routes,samples}};
}
const [a,b] = process.argv.slice(2);
assert(a && b,'Usage: node scripts/routes25.mjs M2_DIST NEW_DIST');
// Keep the original route and asset keys for the frozen M2 control.
const apps = [app(a,'studio'),app(b,'customizer')];
const {browser,page} = await session({noGpu:true});
await page.close();
try {
  for (const {server} of apps) await new Promise(ok=>server.listen(0,'127.0.0.1',ok));
  for (let r=0;r<(process.env.SMOKE==='1'?1:20);r++) {
    for (const preview of [true,false]) for (const {measure} of r%2 ? apps.toReversed() : apps) {
      const p = await browser.newPage({viewport:{width:1280,height:800}});
      const errors = [];
      p.on('pageerror',e=>errors.push(String(e)));
      p.on('console',m=>{ if (m.type()==='error') errors.push(m.text()); });
      await p.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
      await measure(p,preview,r);
      assert.deepEqual(errors,[]);
      await p.close();
    }
  }
  assert.deepEqual(apps[0].data.routes.studio.device,apps[1].data.routes.customizer.device);
  console.log(JSON.stringify({browser:browser.version(),m2:apps[0].data,'m2.5':apps[1].data},null,2));
} finally {
  for (const {server} of apps) server.close();
  await browser.close();
}
