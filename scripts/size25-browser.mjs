// Loopback gzip-9 server and Chromium measurements; run after size25-assets.mjs.
import {chromium} from 'playwright';
import {createServer} from 'node:http';
import {readFileSync, writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {extname} from 'node:path';
import assert from 'node:assert/strict';
import {cpus} from 'node:os';

const out='docs/m2.5/evidence/size';
const assets=JSON.parse(readFileSync(`${out}/assets.json`));
const wasm=Object.keys(assets).filter(s=>s.endsWith('.wasm')).map(s=>s.split('/')[0]);
const names=wasm.filter(name=>!['m1','migration'].includes(name));
const queries={auto:'?mesh', studio:'?model=washer&debug', forms:'?washer'};
const quick=process.env.SMOKE==='1';
const args=['--enable-unsafe-swiftshader','--use-angle=swiftshader'];
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const report={browser:browser.version(), cpu:cpus()[0].model, node:process.version, args,
  zlib:process.versions.zlib, routes:{}, samples:[], summary:{}};
const cache=new Map();
for (const [path,meta] of Object.entries(assets)) {
  const data=gzipSync(readFileSync(`out/size25/dist/${path}`),{level:9});
  assert.equal(data.length,meta.gzip9);
  cache.set(path,data);
}
let requests=[];
const server=createServer((req,res)=>{
  const {pathname}=new URL(req.url,'http://localhost');
  if (pathname==='/') return res.writeHead(200,{'Content-Type':'text/html'}).end('<link rel=icon href="data:,">');
  const path=pathname.slice(1)+(pathname.endsWith('/')?'index.html':'');
  if (!Object.hasOwn(assets,path)) return res.writeHead(404).end();
  requests.push(path);
  const mime={'.html':'text/html','.js':'text/javascript','.wasm':'application/wasm','.css':'text/css'};
  res.writeHead(200,{'Content-Type':mime[extname(path)],'Cache-Control':'no-store',
    'Content-Encoding':'gzip','Content-Length':cache.get(path).length}).end(cache.get(path));
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
const url=`http://127.0.0.1:${server.address().port}/`;

function observe(name) {
  Object.defineProperty(navigator,'gpu',{value:undefined});
  const m=window.measure={};
  const stream=WebAssembly.instantiateStreaming;
  WebAssembly.instantiateStreaming=async function(...args) {
    const start=performance.now();
    const value=await stream.apply(this,args);
    m.streamMs=performance.now()-start;
    return value;
  };
  const selector={auto:'section canvas',studio:'input[name="/bore"]',
    forms:'aside input[name=x]'}[name] || '#result';
  const watch=new MutationObserver(()=>{
    if (document.querySelector(selector)) m.domMs??=performance.now();
    if (name==='auto' || name==='studio') {
      const frame=document.querySelector('section')?.dataset.frame;
      if (!frame) return;
      const parsed=JSON.parse(frame);
      if (!(parsed.triangles>0)) return;
      if (name==='studio') {
        const engine=JSON.parse(document.querySelector('main').dataset.engine);
        if (!engine.can_export || parsed.revision!==engine.accepted) return;
      }
      m.readyMs=parsed.submitted;
    } else m.readyMs=m.domMs;
    if (m.readyMs && m.domMs) watch.disconnect();
  });
  watch.observe(document,{subtree:true,childList:true,attributes:true,attributeFilter:['data-frame','data-engine']});
}

async function exercise(p,name) {
  if (name==='studio' || name==='auto') {
    const adapter=await p.evaluate(()=>{
      const gl=document.querySelector('canvas').getContext('webgl2');
      return gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info').UNMASKED_RENDERER_WEBGL);
    });
    assert(adapter.includes('SwiftShader'));
    return adapter;
  }
  if (name==='forms') {
    const bore=p.locator('input[name="/bore"]');
    await bore.fill('11');
    await p.waitForSelector('output[data-valid=false]');
    await bore.fill('4.10');
    await p.waitForSelector('output[data-valid=true]');
    await p.locator('aside input[name=x]').fill('8.25');
    await p.getByRole('button',{name:'Apply',exact:true}).click();
    await p.waitForFunction(()=>document.querySelector('aside').innerText.includes('8.25'));
    return 'washer invalid → valid, placement applied';
  }
  const output=()=>p.locator('#result').textContent();
  if (['kit','render','held-render','held-kit'].includes(name)) {
    const code=p.locator('input[name="/code"]');
    const submit=p.locator('button[type=submit]');
    await code.fill('bad');
    await submit.click();
    await p.locator('input[aria-invalid=true]').first().waitFor();
    assert.equal(await output(),'');
    await code.fill('CD34');
    await p.locator('input[name="/length"]').fill('4.25');
    await submit.click();
    await p.waitForFunction(()=>document.querySelector('#result').innerText.includes('CD34'));
    assert.deepEqual(JSON.parse(await output()),{code:'CD34',length:4.25});
    return 'blocked → '+await output();
  }
  async function check(field,value) {
    const before=await output();
    await p.locator(`input[name="${field}"]`).fill(value);
    await p.getByRole('button',{name:'Check',exact:true}).click();
    await p.waitForFunction(old=>document.querySelector('#result').textContent!==old,before);
    return output();
  }
  if (['typed','fields','held-typed'].includes(name)) {
    await p.locator('input[name=name]').fill('Q');
    assert.equal(await check('x','-'),'blocked');
    assert.equal(await check('x','4.25'),'Q:4.25');
    return 'blocked → Q:4.25';
  }
  const values=name==='resolve'?['code','length']:['bad','CD34'];
  const pair=[await check('code',values[0]),await check('code',values[1])];
  if (name==='resolve') assert.deepEqual(pair,['Code','Length']);
  else if (['shell','document','defaults','router','button','unused','held-shell'].includes(name)) assert.deepEqual(pair,values);
  else if (['small','regular','fancy','both','perf','unicode'].includes(name)) assert.deepEqual(pair,['false','true']);
  else {
    if (['json','ordered','decimal'].includes(name)) assert.equal(JSON.parse(pair[0]).code,'bad');
    else assert.match(pair[0],/^blocked/);
    assert.deepEqual(JSON.parse(pair[1]),{code:'CD34',length:2.5});
  }
  return pair;
}

async function sample(name,round) {
  const page=()=>browser.newPage({viewport:{width:1280,height:800}});
  const path=Object.keys(assets).find(s=>s.startsWith(name+'/') && s.endsWith('.wasm'));
  // Independent fresh renderer; exclude fetch and decompression from this compile measurement.
  const c=await page();
  await c.goto(url);
  const compileMs=await c.evaluate(async path=>{
    const bytes=await (await fetch(path)).arrayBuffer();
    const t=performance.now();
    await WebAssembly.compile(bytes);
    return performance.now()-t;
  },path);
  await c.close();
  const p=await page();
  p.setDefaultTimeout(15000);
  const errors=[];
  p.on('pageerror',e=>errors.push(String(e)));
  p.on('console',m=>{ if(m.type()==='error') errors.push(m.text()); });
  requests=[];
  let times,check;
  const route=report.routes[name]??={};
  if (name==='cad') {
    await p.goto(url);
    times=await p.evaluate(()=>new Promise((resolve,reject)=>{
      const t=performance.now();
      const w=new Worker('studio/engine-worker.js',{type:'module'});
      const timer=setTimeout(()=>reject(Error('worker timeout')),15000);
      w.onerror=e=>reject(Error(e.message));
      w.onmessage=({data})=>{
        const readyMs=performance.now()-t;
        clearTimeout(timer);
        w.terminate();
        const {kind,coupon}=JSON.parse(data.meta);
        if (kind!=='ready' || !coupon) reject(Error(data.meta));
        resolve({readyMs});
      };
      w.postMessage({kind:'start',protocol:1,epoch:1,revision:1,request:1});
    }));
    check='OCCT coupon returned';
  } else {
    try {
      await p.addInitScript(observe,name);
      route.url=`/${name}/${queries[name]||''}`;
      await p.goto(url+route.url.slice(1));
      await p.waitForFunction(()=>measure.readyMs && measure.domMs);
      times=await p.evaluate(()=>measure);
      assert(times.streamMs>0);
      if (!round || name==='auto' || name==='studio') check=await exercise(p,name);
      assert.equal(p.workers().length,name==='studio'?1:0);
    } catch (e) {
      console.error(name,errors,await p.locator('body').innerText(),await p.evaluate(()=>window.measure));
      throw e;
    }
  }
  assert.deepEqual(errors,[]);
  await p.close();
  if (!round) {
    route.check=check;
    route.requests=requests.toSorted();
    assert(route.requests.includes(path));
    for (const key of ['bytes','gzip9']) route[key]=requests.reduce((n,k)=>n+assets[k][key],0);
  } else assert.deepEqual(requests.sort(),route.requests);
  report.samples.push({round,name,compileMs,...times});
  if (quick) console.log(name,check,times);
}

let seed=78309;
const random=()=>((seed=Math.imul(seed,1664525)+1013904223>>>0)/2**32);
try {
  for (let r=0;r<(quick?1:20);r++) {
    const order=(quick && process.argv.length>2 ? process.argv.slice(2) : names).map(name=>[random(),name]).sort(([a],[b])=>a-b);
    for (const [,name] of order) await sample(name,r);
    console.log(`round ${r+1} passed`);
  }
  if (!quick) {
    for (const name of names) {
      const data=report.samples.filter(s=>s.name===name);
      const summary=report.summary[name]={};
      for (const key of Object.keys(data[0]).filter(k=>k.endsWith('Ms'))) {
        const sorted=data.map(s=>s[key]).sort((a,b)=>a-b);
        assert(sorted.length===20 && sorted.every(n=>n>0));
        summary[key]={median:(sorted[9]+sorted[10])/2,p95:sorted[18]};
      }
    }
    const json=JSON.stringify(report,(_,v)=>typeof v==='number'?Math.round(v*1000)/1000:v,2);
    writeFileSync(`${out}/browser.json`,json+'\n');
    const table=['name,wasmBytes,wasmGzip9,routeBytes,routeGzip9,compileMedianMs,compileP95Ms,domMedianMs,domP95Ms,readyMedianMs,readyP95Ms'];
    for (const name of names) {
      const {bytes,gzip9}=report.routes[name];
      const m=Object.entries(assets).find(([s])=>s.startsWith(name+'/') && s.endsWith('.wasm'))[1];
      const row=[name,m.bytes,m.gzip9,bytes,gzip9];
      for (const key of ['compileMs','domMs','readyMs']) {
        const t=report.summary[name][key];
        row.push(t?.median.toFixed(2),t?.p95.toFixed(2));
      }
      table.push(row.join(','));
    }
    writeFileSync(`${out}/matrix.csv`,table.join('\n')+'\n');
  }
} finally {
  server.close();
  await browser.close();
}
