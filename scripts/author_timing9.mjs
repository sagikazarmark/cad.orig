// DIST=isolated-studio CAD=matched-cli node scripts/author_timing9.mjs AUTHOR_DIR NEW_DIR
// timing.json.steps groups every relative STEP path by author9.mjs checkpoint.
// Read each group together with finish_step9.py WIDTH or revolve_step9.py RADIUS 360.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync, mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {serve, session} from './browser05.mjs';

const [author,dir] = process.argv.slice(2), {DIST,CAD} = process.env;
assert(process.argv.length===4 && author && dir && DIST && CAD,
  'Supply DIST, CAD, the author9.mjs directory and a new output directory');
assert(!existsSync(join(DIST,'customizer')), 'Use isolated Studio');
const timeout = 15000;
const source = name => join(author,name,'design.json');
const file = path => join(dir,path);
const inputs = {}, drawings = {}, steps = {}, runs = [];
for (const [task,dimensions] of Object.entries({plate:[80,100],bushing:[7,8]})) {
  const plate = task==='plate', symbol = plate ? 'width' : 'radius';
  const names = dimensions.map(n=>`${plate ? 'plate' : 'bushing-full'}-${n}`);
  const pair = names.map((name,i)=>{
    const n = dimensions[i], text = inputs[name] = readFileSync(source(name),'utf8');
    const doc = JSON.parse(text);
    assert.deepEqual([doc.format_version,doc.model,doc.model_version],[1,'solid-part',2],name);
    const {parameters,history,root} = doc.parameters;
    const driver = parameters.find(p=>p.symbol===symbol);
    assert.deepEqual(driver.expr,{literal:{unit:'mm',value:n}},name);
    const output = history.find(f=>f.id===root.id).op;
    assert(root.role==='solid' && history.every(f=>!f.suppressed),name);
    const literal = id => parameters.find(p=>p.id===id).expr.literal;
    if (plate) {
      const {chamfer} = output;
      const {fillet} = history.find(f=>f.id===chamfer.target.id).op;
      assert.equal(history.find(f=>f.id===fillet.target.id).op.pocket.depth,'through_all');
      assert.deepEqual(literal(fillet.radius),{unit:'mm',value:3});
      assert.deepEqual(literal(chamfer.setback),{unit:'mm',value:2});
    } else {
      assert.equal(output.revolve.direction,'positive');
      assert.deepEqual(literal(output.revolve.angle),{unit:'deg',value:360});
    }
    drawings[name] = {source:source(name),sha256:createHash('sha256').update(text).digest('hex'),
      bounds:plate ? [[0,0,0],[n,50,6]] : [[-10,-10,0],[10,10,20]],
      volume_mm3:plate ? 6*(50*n-16*Math.PI-9*(1-Math.PI/4)-2) : Math.PI*(5*84+15*(n*n-16))};
    steps[name] = [];
    // Compare parsed copies only. Both targets receive the actual downloads.
    driver.expr.literal.value = dimensions[0];
    return doc;
  });
  assert.deepEqual(pair[0],pair[1],`Only ${symbol} may change`);
  for (let index=0; index<=11; index++) {
    const name = names[index%2];
    runs.push({task,index,name,warmup:index===0,id:`${name}-${String(index).padStart(2,'0')}`});
  }
}

function geometry(name,m) {
  assert.deepEqual(m.configuration,JSON.parse(inputs[name]),name);
  assert.deepEqual(m.diagnostics,[],name);
  assert.equal(m.units,'mm');
  assert.deepEqual(m.instances.map(i=>i.part),[0]);
  assert.deepEqual(m.parts.map(p=>[p.id,p.reference]),[['root',false]]);
  const [{bounds,volume_mm3,triangles}] = m.parts, expected = drawings[name];
  assert(triangles>0 && triangles===m.triangles,name);
  assert(Number.isFinite(volume_mm3) && Math.abs(volume_mm3-expected.volume_mm3)<=.001,name);
  assert.deepEqual(bounds.map(p=>p.length),[3,3]);
  for (const [i,p] of bounds.entries())
    assert(p.every((x,j)=>Number.isFinite(x) && Math.abs(x-expected.bounds[i][j])<=.0001),name);
  return {bounds,volume_mm3,triangles};
}

function step(name,path) {
  const data = readFileSync(file(path));
  assert(data.subarray(0,40).includes('ISO-10303-21;') && data.subarray(-64).includes('END-ISO-10303-21;'),path);
  steps[name].push(path);
  return path;
}

mkdirSync(dir);
for (const row of runs) {
  const {name,id} = row, out = `native-${id}`;
  const args = ['--json','generate',source(name),'--format','step','--out',file(out)];
  const start = performance.now();
  const result = spawnSync(CAD,args,{timeout,killSignal:'SIGKILL',maxBuffer:4<<20});
  const ms = performance.now()-start;
  if (result.error) throw result.error;
  assert.equal(result.status,0,result.stderr.toString());
  assert.equal(result.stderr.length,0,result.stderr.toString());
  assert(ms>0 && ms<=timeout,`${id}: native ${ms} ms`);
  const m = JSON.parse(result.stdout);
  assert.deepEqual(m,JSON.parse(readFileSync(file(`${out}/manifest.json`))));
  assert.deepEqual(m.configuration,JSON.parse(readFileSync(file(`${out}/config.json`))));
  row.native = {ms,...geometry(name,m),root:step(name,`${out}/parts/root.step`),
    assembly:step(name,`${out}/assembly.step`)};
}

// Only the cancellation probes have an observer. The retained build handler
// runs synchronously. In cad-kit::Job::generate_cached the second WASM now()
// finishes validation; the third follows solid generation and validation.
// The lock is held for the synchronous task. Reacquiring it distinguishes
// shutdown from merely losing the connection to the worker in DevTools.
const observer = `
import './engine-worker.js';
const handle = self.onmessage;
self.onmessage = event => {
  const {probe,lock,count} = event.data;
  if (!probe) return handle(event);
  const now = performance.now.bind(performance);
  const post = self.postMessage.bind(self);
  self.postMessage = (...args) => {
    if (JSON.parse(args[0].meta).kind!=='preview' || !args[0].bytes?.length) Atomics.add(probe,4,1);
    Atomics.add(probe,2,1);
    return post(...args);
  };
  let calls = 0;
  const mark = n => { Atomics.store(probe,0,n); Atomics.notify(probe,0); };
  performance.now = () => {
    const time = now();
    Atomics.store(probe,1,++calls);
    if (calls>=2) mark(calls);
    return time;
  };
  return navigator.locks.request(lock,()=>{
    try {
      for (let i=0;i<count;i++) handle(event);
    } finally { Atomics.store(probe,3,1); mark(-1); }
  });
};`;

async function exercise({inputs,names,timeout}) {
  const check = (ok,why) => { if (!ok) throw Error(why); };
  const now = () => performance.now();
  let worker, epoch=0, revision=0, request=0;
  const ticket = kind => ({kind,protocol:1,epoch,revision,request:++request});
  const send = (kind,fields={},deadline=now()+timeout) => new Promise((resolve,reject)=>{
    const t = ticket(kind);
    const expire = () => {
      worker.terminate();
      reject(Error(`Timeout ${kind} r${revision}`));
    };
    const remaining = deadline-now();
    if (remaining<=0) return expire();
    const timer = setTimeout(expire,remaining);
    worker.onerror = e => { clearTimeout(timer); reject(Error(e.message)); };
    worker.onmessage = ({data})=>{
      const received = now();
      clearTimeout(timer);
      if (received>deadline) return expire();
      try {
        check(!data.trap,data.trap);
        for (const k of ['epoch','revision','request']) check(data[k]===t[k],`Stale ${k}`);
        const m = JSON.parse(data.meta);
        check(m.protocol===t.protocol && m.capacity>0 && m.capacity%65536===0,'Protocol or WASM capacity');
        check(!['modeling','error'].includes(m.kind),m.message || JSON.stringify(m.diagnostics));
        resolve({...m,bytes:data.bytes,received});
      } catch (e) { reject(e); }
    };
    worker.postMessage({...t,...fields});
  });
  async function boot(script) {
    ++epoch;
    const start = now();
    worker = new Worker(`/cad-studio/${script}`,{type:'module'});
    const ready = await send('start',{},start+timeout);
    const ms = ready.received-start;
    check(ready.kind==='ready' && ready.coupon>0 && ms>0 && ms<=timeout,'Startup');
    return {epoch,ms,capacity:ready.capacity,received:ready.received};
  }
  async function interrupt(count) {
    const lock='timing-probe-'+count;
    const initial = await boot(lock+'.js');
    const probe = new Int32Array(new SharedArrayBuffer(20));
    const unexpected = [];
    worker.onmessage = e => unexpected.push(e.data.trap || e.data.meta);
    worker.onerror = e => unexpected.push(e.message);
    ++revision;
    const interrupted = ticket('build'), name = names[0];
    const start = now();
    worker.postMessage({...interrupted,design:inputs[name],fine:false,probe,lock,count});
    const wait = Atomics.waitAsync(probe,0,0,timeout);
    await wait.value;
    const busy = now();
    check(Atomics.load(probe,0)===2,`Missed solid build: ${unexpected}`);
    await new Promise(resolve=>setTimeout(resolve,1));
    const before = Atomics.load(probe,0), stop = now();
    worker.terminate();
    const after = Atomics.load(probe,0);
    check(before===2 && after===2 && stop>busy && stop-start<=timeout,'Build left solid phase before cancellation');
    const released = navigator.locks.request(lock,{signal:AbortSignal.timeout(timeout)},()=>{
      const final=Array.from(probe);
      const elapsed=now()-stop;
      check(elapsed<=timeout && !unexpected.length && !final[4],`Worker shutdown: ${JSON.stringify({elapsed,final,unexpected})}`);
      if (count===1) {
        // Chromium permits the running task to finish during shutdown.
        // Reproduce the original failed assumption about instant preemption.
        check(final.join(',')==='-1,8,1,1,0',`Expected a completed but discarded preview: ${final}`);
      } else {
        check(!final[3] && final[2]>0 && final[2]<count && final[1]>=8*final[2] && final[1]<=8*(final[2]+1),
          `Sustained build workload was not interrupted: ${final}`);
      }
      return {final,release_ms:elapsed};
    });
    return {released,stop,info:{count,name,interrupted,initial,dispatch_to_busy_ms:busy-start,
      busy_to_terminate_ms:stop-busy,clock_calls_before:before,clock_calls_after:after,unexpected}};
  }
  try {
    const stress=await interrupt(256);
    const sustained={...stress.info,...await stress.released};
    const single=await interrupt(1);
    const replacement = await boot('engine-worker.js');
    const cancellation={...single.info,...await single.released,sustained,replacement};
    const builds = [];
    for (const name of names) {
      ++revision;
      const fields = {design:inputs[name],fine:false};
      const begin = now();
      const deadline = begin+timeout;
      const p = await send('build',fields,deadline);
      check(p.kind==='preview' && p.bytes?.length,`${name}: preview`);
      const a = await send('export',{ext:'step',part:'root'},deadline);
      const ms = a.received-begin;
      check(a.kind==='artifact' && a.ext==='step' && a.part==='root' && a.bytes?.length,`${name}: STEP`);
      check(ms>0 && ms<=timeout,`${name}: worker ${ms} ms`);
      builds.push({name,epoch,revision,ms,preview_ms:p.received-begin,preview_capacity:p.capacity,
        export_capacity:a.capacity,manifest:p.manifest,bytes:a.bytes,received:a.received});
    }
    check(!sustained.unexpected.length && !cancellation.unexpected.length,'Cancelled worker delivered a reply');
    Object.assign(cancellation,{terminate_to_ready_ms:replacement.received-single.stop,
      terminate_to_step_ms:builds[0].received-single.stop,recovery_revision:builds[0].revision});
    for (const b of builds) b.bytes = b.bytes.toBase64();
    return {builds,cancellation};
  } finally { worker?.terminate(); }
}

const headers = {'Cross-Origin-Opener-Policy':'same-origin','Cross-Origin-Embedder-Policy':'require-corp'};
const server = await serve(DIST,headers);
async function measure() {
  const {page,browser,errors} = await session({noGpu:true});
  try {
    const probes = [256,1].map(n=>server.root+`/cad-studio/timing-probe-${n}.js`), workers = [], closed = [];
    page.on('worker',w=>{
      workers.push(w.url());
      w.once('close',()=>closed.push(w.url()));
    });
    await page.route(server.root+'/',r=>r.fulfill({headers,contentType:'text/html',
      body:'<!doctype html><link rel="icon" href="data:,">'}));
    for (const probe of probes) await page.route(probe,r=>r.fulfill({
      headers,contentType:'text/javascript',body:observer}));
    await page.goto(server.root+'/');
    const result = await page.evaluate(exercise,{inputs,names:runs.map(r=>r.name),timeout});
    assert.deepEqual(workers,[...probes,server.root+'/cad-studio/engine-worker.js']);
    for (const probe of probes) assert(closed.includes(probe),'No browser close event for the interrupted worker');
    result.cancellation.closed = probes.map(url=>new URL(url).pathname);
    assert.deepEqual(errors,[]);
    return {...result,chromium:browser.version()};
  } finally { await browser.close(); }
}
// Use the rendered editor for the separate M9.0 input-to-acceptance budget.
// As in profiles9/revolve9, time from the actual input event through Apply.
async function editor(task) {
  const {page:p,browser,errors}=await session({noGpu:true});
  const series=runs.filter(r=>r.task===task);
  const samples=[];
  try {
    await p.setViewportSize({width:1440,height:960});
    await p.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');
    const accepted=async after=>{
      await p.waitForFunction(after=>{
        const e=JSON.parse(document.querySelector('main')?.dataset.engine||'{}');
        return e.can_export && e.accepted>after && e.revision===e.accepted && e.manifest?.revision===e.accepted &&
          JSON.parse(document.querySelector('.stage section')?.dataset.frame||'{}').revision===e.accepted;
      },after);
      return p.locator('main').evaluate(el=>JSON.parse(el.dataset.engine).manifest);
    };
    const initial=await accepted(0);
    await p.setInputFiles('#import',source(series[1].name));
    let m=await accepted(initial.revision);
    geometry(series[1].name,m);
    for (const {name} of series) {
      const {id,expr}=JSON.parse(inputs[name]).parameters.parameters.find(row=>row.symbol===(task==='plate'?'width':'radius'));
      const value=expr.literal.value, revision=m.revision+1;
      await p.click('#row-'+id);
      const field=p.locator('#part-text');
      await field.evaluate((input,{id,value,revision})=>{
        const main=document.querySelector('main');
        window.sample=null;
        input.addEventListener('input',()=>{
          const start=performance.now();
          const observer=new MutationObserver(()=>{
            const e=JSON.parse(main.dataset.engine);
            if (!e.can_export || e.accepted!==revision || e.revision!==revision || e.manifest?.revision!==revision) return;
            const driver=e.manifest.configuration.parameters.parameters.find(row=>row.id===id);
            if (driver.expr.literal.value!==value) return;
            window.sample={revision,value,ms:performance.now()-start,capacity:window.testMemory.buffer.byteLength};
            observer.disconnect();
          });
          observer.observe(main,{attributes:true,attributeFilter:['data-engine']});
        },{once:true,capture:true});
      },{id,value,revision});
      await field.fill(value+'mm');
      await p.click('#part-apply');
      m=await accepted(m.revision);
      geometry(name,m);
      const sample=await p.evaluate(()=>window.sample);
      assert(sample?.ms>0 && sample.capacity>0 && sample.revision===revision);
      samples.push(sample);
    }
    assert.deepEqual(errors,[]);
    const warmup=samples.shift();
    const median_ms=samples.map(s=>s.ms).sort((a,b)=>a-b)[5];
    return {warmup,samples,median_ms,budget_ms:250};
  } finally { await browser.close(); }
}
let measured;
const ui={};
try {
  measured=await measure();
  for (const task of ['plate','bushing']) ui[task]=await editor(task);
} finally { server.close(); }
const {builds,cancellation,chromium} = measured;
assert.equal(builds.length,runs.length);
for (const [i,row] of runs.entries()) {
  const {name,bytes,manifest,received,...sample} = builds[i];
  const m = JSON.parse(manifest), path = `worker-${row.id}.step`;
  assert.equal(name,row.name);
  assert.equal(m.revision,sample.revision);
  assert.equal(sample.epoch,cancellation.replacement.epoch);
  writeFileSync(file(path),Buffer.from(bytes,'base64'),{flag:'wx'});
  row.worker = {...sample,...geometry(name,m),root:step(name,path)};
}
for (const [name,text] of Object.entries(inputs)) {
  assert.equal(readFileSync(source(name),'utf8'),text);
  assert.equal(steps[name].length,18);
}
assert.equal(new Set(Object.values(steps).flat()).size,72);
const summary = {};
for (const task of ['plate','bushing']) {
  const rows = runs.filter(r=>r.task===task);
  const stats = target => {
    const ms = rows.filter(r=>!r.warmup).map(r=>r[target].ms).sort((a,b)=>a-b);
    assert.equal(ms.length,11);
    return {median_ms:ms[5],max_ms:ms.at(-1)};
  };
  summary[task] = {native:stats('native'),worker:stats('worker'),editor_median_ms:ui[task].median_ms,
    max_capacity_bytes:Math.max(...rows.flatMap(({worker:w})=>[w.preview_capacity,w.export_capacity]))};
}
const method = {
  reference:{source:'docs/roadmap/receipts/M9.0.md:171-178',scope:'Kernel experiment; plate timings only',
    native_median_ms:10.79,worker_median_ms:12.0,restart_ms:142.2,max_capacity_bytes:4718592},
  native:'Fresh CLI process through exit, including assembly and root STEP, config and manifest writes',
  worker:'Warm Studio worker: build dispatch through root STEP receipt, including preview and messages; excludes saving, UI and rendering',
  editor:'Input event through Apply and accepted exportable preview; frame verified separately, no display latency claim',
  memory:'Observed WASM linear memory capacity at successful preview and export replies, including warm-ups',
  cancellation:'Request termination between WASM clock calls 2 and 3. Observe one discarded short build and interruption of a 256-build synchronous workload. Retry the same download in a fresh worker.',
};
const report = {method,CAD,DIST,chromium,timeout_ms:timeout,drawings,summary,cancellation,runs,steps,ui};
writeFileSync(file('timing.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
console.log({summary,cancellation});
for (const [task,series] of Object.entries(ui))
  assert(series.samples.length===11 && series.median_ms<=series.budget_ms,`${task} preview median ${series.median_ms} ms exceeds budget`);
