// RESULTS=out/gestures3 NO_GPU=1 node scripts/gestures3.mjs [dist]
// Omit NO_GPU for adapter selection; SOFTWARE=1 requests SwiftShader. SMOKE=1: one pass.
import {args, diagnostics, serve, session} from './browser05.mjs';
import assert from 'node:assert/strict';
import {mkdir, readFile, writeFile} from 'node:fs/promises';
import os from 'node:os';

const smoke = process.env.SMOKE === '1';
const out = process.env.RESULTS || `out/gestures3${smoke ? '-smoke' : ''}`;
const fixture = 'examples/attached.json';
const design = JSON.parse(await readFile(fixture));
const single = process.env.SINGLE==='1';
const route = '/customizer/?model=assembly&debug'+(single?'':'&multi');
const log = {date:new Date().toISOString(), route, fixture, smoke, args, cpu:os.cpus()[0].model,
  headed:process.env.HEADED === '1', noGpu:process.env.NO_GPU === '1',
  traffic:[], downloads:[], checks:[], gestures:[], drift:[], retained:[]};

// Keep only the current gesture in the page heap. Both clocks are performance.now()
// in the page; MutationObserver delivery time is never used as submission time.
export function observe() {
  const b = window.probe = {
    traffic:[], violations:[],
    engine:() => JSON.parse(document.querySelector('main')?.dataset.engine || 'null'),
    views:() => [...document.querySelectorAll('section[data-frame]')],
    frames:() => b.views().map(el => JSON.parse(el.dataset.frame || 'null')),
    trial:() => document.querySelector('[data-trial]'),
    controls:() => ['bundle','export','save'].map(id => document.getElementById(id)),
    settle:() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))),
  };
  window.Worker = class extends Worker {
    postMessage(data, ...rest) {
      const {kind, revision, request, epoch, ext} = data;
      b.traffic.push({kind, revision, request, epoch, ext, at:performance.now(), held:!!b.held});
      return super.postMessage(data, ...rest);
    }
  };
  for (const type of ['pointerdown','pointermove','pointerup','pointercancel','gotpointercapture','lostpointercapture']) {
    window.addEventListener(type, ev => {
      const at = performance.now();
      if (type === 'pointerdown') {
        const handle = ev.target.closest('[data-handle]')?.dataset.handle;
        if (!handle) return;
        b.held = true;
        b.trace = {handle, id:ev.pointerId, x:ev.clientX, y:ev.clientY, inputs:[], views:b.views().map(()=>[]), raf:[]};
        requestAnimationFrame(function tick() {
          if (b.held && b.trace && b.trace.raf.length<500) {
            b.trace.raf.push(performance.now());
            requestAnimationFrame(tick);
          }
        });
      }
      const t = b.trace;
      if (!t || t.id !== ev.pointerId) return;
      if (type === 'gotpointercapture') b.owner = ev.target;
      if (type === 'pointermove') {
        if (b.held && !t.cancel) t.inputs.push({at, x:ev.clientX, y:ev.clientY});
      } else t[type] = at;
      if (type === 'pointerup') b.held = false;
    }, true);
  }
  new MutationObserver(records => {
    if (records.some(r => ['data-engine','disabled'].includes(r.attributeName))) {
      const e = b.engine();
      if (e && !e.can_export && b.controls().slice(0,2).some(el => el && !el.disabled))
        b.violations.push(`exportable while pending r${e.revision}`);
    }
    const t = b.trace;
    if (!t) return;
    const trial = b.trial();
    if (trial && b.controls().some(el => !el?.disabled)) b.violations.push('enabled during trial');
    if (!trial || !b.held || t.cancel || !t.inputs.length) return;
    for (const {target, attributeName} of records) {
      if (attributeName !== 'data-frame' || !target.dataset.frame) continue;
      const {draws, submitted, revision, bounds, total} = JSON.parse(target.dataset.frame);
      const view = t.views[b.views().indexOf(target)];
      if (view.at(-1)?.draws === draws) continue;
      const input = t.inputs.findLastIndex(m => m.at <= submitted);
      if (input >= 0) view.push({input, draws, submitted, revision, bounds,
        geometry:total.geometry.bytes, instances:total.instances.bytes});
    }
  }).observe(document, {subtree:true, attributes:true,
    attributeFilter:['data-frame','data-engine','data-trial','disabled']});
}

// Sample actual SVG geometry in CSS pixels. A group's child, the stroke of a
// path, or a small filled grip can all be the only reachable part of a handle.
export function hit(handle) {
  const panel = probe.views()[0];
  const selector = `[data-handle="${handle}"]`;
  for (const root of panel.querySelectorAll(selector)) {
    for (const el of [root, ...root.querySelectorAll('*')]) {
      if (!(el instanceof SVGGeometryElement)) continue;
      const matrix = el.getScreenCTM(), length = el.getTotalLength();
      if (!matrix || !length) continue;
      const point = t => el.getPointAtLength(length*t).matrixTransform(matrix);
      const a = point(0), b = point(.5);
      for (let i=-1; i<128; i++) {
        const q = i<0 ? {x:(a.x+b.x)/2, y:(a.y+b.y)/2} : point(i/128);
        const x = Math.round(q.x), y = Math.round(q.y);
        if (document.elementFromPoint(x,y)?.closest(selector) !== root) continue;
        const c = panel.querySelector('canvas');
        const {left, top, width, height} = c.getBoundingClientRect();
        return {x, y, left, top, width, height, aspect:c.width/c.height};
      }
    }
  }
  throw Error(`No reachable ${handle} in main view`);
}

const basis = [[1,0,0],[0,1,0],[0,0,1]];
const add = (a,b) => a.map((v,i) => v+b[i]);
const scale = (v,k) => v.map(x => x*k);
const sub = (a,b) => add(a,scale(b,-1));
const radians = d => d*Math.PI/180;
function turn(v, axis, degrees) {
  const a = (axis+1)%3, b = (axis+2)%3;
  const s = Math.sin(radians(degrees)), c = Math.cos(radians(degrees));
  const w = [...v];
  w[a] = c*v[a]-s*v[b];
  w[b] = s*v[a]+c*v[b];
  return w;
}
const rotate = (v,xyz) => xyz.reduce((w,d,i) => turn(w,i,d),v);

// Independent orthographic projection for the default fitted isometric camera.
// Recompute the scale after every commit: the fixed reference changes the bounds.
// Invert the projected ring plane once, then walk a circular arc in part space.
export function pathFor(box, bounds, pose, axis, local, rotation, delta, count=5) {
  const {x,y,left,top,width,height,aspect} = box;
  const size = 1.07*Math.hypot(...sub(bounds[1],bounds[0]))/Math.min(1,aspect);
  const project = ([x,y,z]) => [(x+y)/Math.sqrt(2)*width/(size*aspect),
    (x-y-2*z)/Math.sqrt(6)*height/size];
  const axes = basis.map(v => local ? rotate(v,pose.rotation) : v);
  const steps = Array.from({length:count},(_,i) => (i+1)*delta/count);
  if (!rotation) return steps.map(d => add([x,y],scale(project(axes[axis]),d)));
  const middle = scale(add(...bounds),.5);
  const center = add([left+width/2,top+height/2],project(sub(pose.translation,middle)));
  const a = project(axes[(axis+1)%3]), b = project(axes[(axis+2)%3]);
  const det = ([x,y],[u,v]) => x*v-y*u;
  const offset = sub([x,y],center);
  const u = det(offset,b)/det(a,b), v = det(a,offset)/det(a,b);
  return steps.map(d => {
    const [i,j] = turn([u,v,0],2,d);
    return add(center,add(scale(a,i),scale(b,j)));
  });
}

const distance = (a,b) => Math.hypot(...sub(a,b));
function poseError(actual,expected) {
  const mm = distance(actual.translation,expected.translation);
  const basisError = Math.max(...basis.map((v,i) => distance(rotate(v,actual.rotation),expected.axes[i])));
  assert(mm < 1e-8 && basisError < 1e-10, JSON.stringify({actual,expected,mm,basisError}));
  return {mm,basisError};
}

// Check the worker's resolved poses independently of its scene bounds. The two
// child frames coincide with the top holes; the free reference must stay put.
function checkPose(manifest, parent) {
  const {instances, configuration} = manifest;
  const [base,...others] = configuration.parameters.instances;
  assert.deepEqual(others,design.parameters.instances.slice(1));
  assert.deepEqual(configuration.parameters.definitions,design.parameters.definitions);
  assert.deepEqual(instances.map(i => i.id),design.parameters.instances.map(i => i.id));
  poseError(base,parent);
  const errors = [[0,0,0],[-24,0,4],[24,0,4]].map((offset,i) => {
    const translation = offset.reduce((p,n,j) => add(p,scale(parent.axes[j],n)),parent.translation);
    return poseError(instances[i].pose,{translation,axes:parent.axes});
  });
  errors.push(poseError(instances[3].pose,{translation:[0,0,4],axes:basis}));
  return {mm:Math.max(...errors.map(e => e.mm)),basisError:Math.max(...errors.map(e => e.basisError))};
}
const identity = {translation:[0,0,0],axes:basis};
function closeBounds(a,b) {
  assert(a.flat().every((n,i) => Math.abs(n-b.flat()[i]) < 1e-4), `${a} vs ${b}`);
}

const intervals = times => times.slice(1).map((t,i) => t-times[i]);
function stats(values) {
  assert(values.length && values.every(v => Number.isFinite(v) && v>=0));
  const a = values.toSorted((x,y) => x-y), n = a.length;
  return {n, median:(a[(n-1)>>1]+a[n>>1])/2, p95:a[Math.ceil(.95*n)-1], max:a.at(-1)};
}
function summary() {
  const result = {smoke, device:log.device, browser:log.browser, gestures:log.gestures.length,
    retained:log.retained, cancellations:log.checks.filter(t => t.cancel).map(t => t.cancel),
    timing:'ms, pointer event capture to CPU submission; no GPU completion or display measurement',
    maxDriftMm:Math.max(...log.drift.map(d => d.mm)),
    maxDriftBasisError:Math.max(...log.drift.map(d => d.basisError)),
    buildsDuringDrag:log.traffic.filter(m => m.held && m.kind==='build').length,
    solidBuilds:log.gestures.reduce((n,t) => n+t.cache.solid_builds,0),
    geometryUploads:log.final.map((f,i) => f.total.geometry.uploads-log.initial[i].total.geometry.uploads),
    geometryBytes:log.final.map((f,i) => f.total.geometry.bytes-log.initial[i].total.geometry.bytes)};
  for (const [name,prefix] of [['translation','t'],['rotation','r']]) {
    const rows = log.gestures.filter(g => g.handle.startsWith(prefix));
    const frameMs = log.initial.map((_,i) => stats(rows.flatMap(g => intervals(g.views[i].map(f => f.submitted)))));
    result[name] = {gestures:rows.length, builds:rows.filter(g => g.build).length,
      inputMs:stats(rows.flatMap(g=>intervals(g.inputs.map(m=>m.at)))),
      rafMs:stats(rows.flatMap(g=>intervals(g.raf))),
      mainFrameMs:frameMs[0], topFrameMs:frameMs[1], frontFrameMs:frameMs[2],
      below33msP95:frameMs.every(f => f.p95<=33),
      moveToAllViewsMs:stats(rows.flatMap(g => g.latencies)),
      releaseToAcceptedViewsMs:stats(rows.map(g => g.commitMs))};
  }
  return result;
}

async function exercise(p,cdp) {
  let current;
  const button = name => p.getByRole('button',{name,exact:true});
  const drain = async () => {
    const {traffic,violations} = await p.evaluate(() => ({
      traffic:probe.traffic.splice(0),violations:probe.violations.splice(0)}));
    log.traffic.push(...traffic);
    assert.deepEqual(violations,[]);
    return traffic;
  };
  async function ready(after=0) {
    await p.waitForFunction(({after,count}) => {
      const e = probe.engine(), frames = probe.frames();
      return e?.failure || (e?.can_export && e.accepted>after && e.accepted===e.revision &&
        !probe.trial() && probe.controls().every(el => el && !el.disabled) &&
        frames.length===count && frames.every(f => f?.revision===e.accepted));
    },{after,count:single?1:3});
    const {engine,frames} = await p.evaluate(() => ({engine:probe.engine(),frames:probe.frames()}));
    assert(!engine.failure,engine.status);
    assert.equal(engine.accepted,engine.manifest.revision);
    for (const [i,f] of frames.entries()) {
      closeBounds(f.bounds,engine.manifest.bounds);
      if (log.initial) assert.deepEqual(f.total.geometry,log.initial[i].total.geometry);
    }
    return {revision:engine.accepted,manifest:engine.manifest,frames};
  }
  async function accepted() {
    const next = await ready(current.revision);
    const traffic = await drain();
    assert.equal(next.revision,current.revision+1);
    assert.deepEqual(traffic.map(m => [m.kind,m.revision,m.held]),[['build',next.revision,false]]);
    const c = next.manifest.cache;
    assert.equal(c.solid_builds,0);
    assert.equal(c.solid_hits,3);
    assert.equal(c.mesh_hits,3);
    assert.equal(c.mesh_misses,0);
    current = next;
    return traffic[0];
  }
  async function history(name,expected) {
    await button(name).click();
    await accepted();
    assert.deepEqual(current.manifest.configuration,expected);
    log.checks.push({name,revision:current.revision});
  }
  async function retained() {
    // Collect only between complete inverse cycles. WASM reports linear
    // memory capacity. CDP heap is page-only.
    await cdp.send('HeapProfiler.collectGarbage');
    const heap = await cdp.send('Runtime.getHeapUsage');
    const dom = await cdp.send('Memory.getDOMCounters');
    const memory = await p.evaluate(() => ({ui:window.testMemory?.buffer.byteLength,
      worker:probe.engine().capacity, resident:probe.frames().map(f => f.residentBytes)}));
    assert(memory.ui>0 && memory.worker>0);
    log.retained.push({gestures:log.gestures.length,...memory,heap,dom});
  }
  async function resize(width,height,deviceScaleFactor) {
    await cdp.send('Emulation.setDeviceMetricsOverride',{width,height,deviceScaleFactor,mobile:false});
    // Headed Chromium on Xvfb can report 1.499999996 for a 1.5 override.
    await p.waitForFunction(dpr => Math.abs(devicePixelRatio-dpr)<1e-6 && probe.views().every(panel => {
      const canvas = panel.querySelector('canvas'), rect = canvas.getBoundingClientRect();
      return canvas.width===Math.round(rect.width*devicePixelRatio) &&
        canvas.height===Math.round(rect.height*devicePixelRatio);
    }),deviceScaleFactor);
    await p.evaluate(() => probe.settle());
    log.checks.push({name:'Resize',width,height,deviceScaleFactor});
  }
  async function drag(handle,sign,{cancel,local=false,warm=false}={}) {
    const axis = 'xyz'.indexOf(handle[1]), rotation = handle[0]==='r';
    const delta = sign*(rotation ? 75 : 10);
    const before = current.manifest, pose = before.instances[0].pose;
    const selector = `section[aria-label="Main view"] [data-handle="${handle}"]`;
    await p.locator(selector).first().waitFor({state:'attached'});
    const box = await p.evaluate(hit,handle);
    const path = pathFor(box,current.frames[0].bounds,pose,axis,local,rotation,delta);
    await p.mouse.move(box.x,box.y);
    await p.mouse.down();
    // The readout is destroyed on release. Avoid retaining an ElementHandle
    // for every removed subtree in the Playwright session.
    await p.locator('[data-trial=true]').waitFor({state:'attached'});
    await p.evaluate(() => probe.settle());
    for (const [x,y] of path) await p.mouse.move(x,y);
    const trial = await p.evaluate(async tryClicks => {
      await probe.settle();
      const controls = probe.controls();
      if (tryClicks) controls.forEach(el => el.click());
      const e = probe.engine();
      return {text:probe.trial()?.textContent,disabled:controls.map(el => el.disabled),
        accepted:e.accepted, revision:e.revision, canExport:e.can_export,
        captured:probe.owner?.hasPointerCapture(probe.trace.id),frames:probe.frames()};
    },!!cancel);
    assert.equal(trial.captured,true);
    assert.deepEqual(trial.disabled,[true,true,true]);
    assert.equal(trial.canExport,false);
    assert.equal(trial.revision,before.revision);
    assert.equal(trial.accepted,before.revision);
    assert.equal(trial.text,`${handle[1].toUpperCase()} ${delta.toFixed(2)} ${rotation ? '°' : 'mm'}`);
    assert.deepEqual(await drain(),[],'worker traffic before release');
    for (const [i,f] of trial.frames.entries()) {
      assert.equal(f.revision,before.revision);
      assert.deepEqual(f.total.geometry,log.initial[i].total.geometry);
      assert(f.total.instances.bytes > current.frames[i].total.instances.bytes);
      assert.notDeepEqual(f.bounds,current.frames[i].bounds);
      closeBounds(f.bounds,trial.frames[0].bounds);
    }
    if (cancel) {
      await p.evaluate(reason => {
        const {owner,trace:t} = probe;
        t.cancel = reason;
        if (reason==='lostpointercapture') owner.releasePointerCapture(t.id);
        if (reason==='pointercancel') owner.dispatchEvent(new PointerEvent(reason,
          {bubbles:true,pointerId:t.id,pointerType:'mouse',isPrimary:true}));
      },cancel);
      if (cancel==='Escape') await p.keyboard.press('Escape');
      // Chromium processes a pending capture change at the next pointer event.
      if (cancel==='lostpointercapture') await p.mouse.move(box.x,box.y);
      await p.locator('[data-trial]').waitFor({state:'detached'});
      await p.evaluate(() => probe.settle());
    }
    await p.mouse.up();
    const t = log.pending = await p.evaluate(() => {
      const trace = probe.trace;
      probe.trace = probe.owner = null;
      return trace;
    });
    assert.equal(t.handle,handle);
    assert(t.gotpointercapture && t.pointerup && t.lostpointercapture);
    assert.equal(t.inputs.length,path.length);
    t.local = local;
    t.delta = delta;
    t.start = before.revision;
    t.trial = {text:trial.text,disabled:trial.disabled,canExport:trial.canExport};
    for (const [i,view] of t.views.entries()) {
      assert(view.length>=2,`too few trial frames in view ${i}`);
      for (const f of view) {
        assert.equal(f.revision,before.revision);
        assert.equal(f.geometry,log.initial[i].total.geometry.bytes);
      }
    }
    // Match the newest pointermove preceding each submit. Coalesced inputs
    // without a corresponding frame in all three views have no latency sample.
    t.latencies = t.inputs.flatMap(({at},i) => {
      const batch = t.views.map(view => view.find(f => f.input===i));
      if (!batch.every(Boolean)) return [];
      for (const f of batch) closeBounds(f.bounds,batch[0].bounds);
      return [Math.max(...batch.map(f => f.submitted))-at];
    });
    assert(t.latencies.length);
    if (cancel) {
      if (cancel!=='Escape') assert(t[cancel]<t.pointerup);
      current = await ready();
      assert.deepEqual(await drain(),[]);
      assert.deepEqual(current.manifest,before);
      assert(await button('Undo').isDisabled() && await button('Redo').isDisabled());
      log.checks.push(t);
      delete log.pending;
      return;
    }
    t.build = await accepted();
    assert(t.build.at>=t.pointerup);
    t.commitMs = Math.max(...current.frames.map(f => f.submitted))-t.pointerup;
    t.cache = current.manifest.cache;
    t.poses = current.manifest.instances.map(i => i.pose);
    t.totals = current.frames.map(f => f.total);
    const axes = basis.map(v => rotate(v,pose.rotation));
    const expected = rotation
      ? {translation:pose.translation,axes:local
        ? basis.map(v => rotate(turn(v,axis,delta),pose.rotation))
        : axes.map(v => turn(v,axis,delta))}
      : {translation:add(pose.translation,scale((local ? axes : basis)[axis],delta)),axes};
    checkPose(current.manifest,expected);
    for (const [i,f] of current.frames.entries()) closeBounds(trial.frames[i].bounds,f.bounds);
    (warm ? log.checks : log.gestures).push(t);
    delete log.pending;
  }

  await p.addInitScript(observe);
  p.on('download',d => log.downloads.push(d.suggestedFilename()));
  await p.goto(server.root+route);
  current = await ready();
  await p.setInputFiles('#import',fixture);
  current = await ready(current.revision);
  assert.deepEqual(current.manifest.configuration,design);
  checkPose(current.manifest,identity);
  log.initial = current.frames;
  assert.deepEqual((await drain()).map(m => m.kind),['start','build','build']);
  await p.click('#handles');
  await p.click('#snap');
  await p.locator('#snap[aria-pressed=true]').waitFor();
  assert.match(await p.innerText('#space'),/World/);
  await p.selectOption('#orientation','Top');
  await p.waitForFunction(() => {
    const view = probe.views()[0];
    return view.querySelector('[data-handle=rz]') &&
      !view.querySelector('[data-handle=tz],[data-handle=rx],[data-handle=ry]');
  });
  await p.selectOption('#orientation','Isometric');
  await p.locator('section[aria-label="Main view"] [data-handle=tz]').first().waitFor();
  await drag('tx',1,{cancel:'Escape'});
  const {width,height} = p.viewportSize(), dpr = await p.evaluate(() => devicePixelRatio);
  await resize(1180,740,1.5);
  await drag('ry',1,{cancel:'pointercancel'});
  await drag('tz',-1,{cancel:'lostpointercapture'});
  await resize(width,height,dpr);
  await drag('rz',1,{warm:true});
  const rotated = current.manifest.configuration;
  await history('Undo',design);
  assert(await button('Undo').isDisabled(),'drag added more than one undo item');
  await history('Redo',rotated);
  assert(await button('Redo').isDisabled());
  assert.deepEqual(log.downloads,[]);
  await p.selectOption('#format','manifest');
  for (const id of ['#save','#export']) {
    const [file] = await Promise.all([p.waitForEvent('download'),p.click(id)]);
    const json = JSON.parse(await readFile(await file.path()));
    assert.deepEqual(id==='#save' ? json : json.configuration,rotated);
    if (id==='#export') assert.equal(json.revision,current.revision);
    await file.delete();
  }
  await ready();
  assert.deepEqual((await drain()).map(m => [m.kind,m.revision]),[['export',current.revision]]);
  // Rotation about the plate's tilted X differs from rotation about world X.
  await p.click('#space');
  await drag('rx',1,{local:true,warm:true});
  await p.click('#space');
  await history('Undo',rotated);
  await history('Undo',design);
  log.device = await diagnostics(p);
  log.canvases = await p.evaluate(()=>Array.from(document.querySelectorAll('canvas'),c=>[c.width,c.height]));
  log.idle = await p.evaluate(async ()=>{
    const times=[];
    for(let i=0;i<121;i++) await new Promise(resolve=>requestAnimationFrame(()=>{
      times.push(performance.now());resolve();
    }));
    return times;
  });
  await retained();
  // Every four gestures return to the start without using history. Alternate
  // world and local translations of a rotated plate, exercising all six handles.
  const rounds = smoke ? 3 : 30;
  for (let i=0; i<rounds; i++) {
    const r = 'r'+'xyz'[i%3], t = 't'+'yzx'[i%3], local = i%2===1;
    await drag(r,1);
    if (local) {
      await p.click('#space');
      assert.match(await p.innerText('#space'),/Local/);
    }
    await drag(t,1,{local});
    await drag(t,-1,{local});
    if (local) {
      await p.click('#space');
      assert.match(await p.innerText('#space'),/World/);
    }
    await drag(r,-1);
    log.drift.push({gestures:log.gestures.length,...checkPose(current.manifest,identity)});
    if ((i+1)%5===0 || i+1===rounds) await retained();
  }
  log.final = current.frames;
  // Optional throughput diagnostic. The timed 120 real pointer gestures
  // above remain unchanged. Drive a separate unsnapped gesture once per
  // animation frame without Playwright round trips; cancel it afterwards.
  if (process.env.PACED==='1') {
    log.paced=[];
    await p.click('#snap');
    await p.locator('#snap[aria-pressed=false]').waitFor();
    for (const [handle,axis,rotation,delta] of [['tx',0,false,32],['rz',2,true,270]]) {
      const box=await p.evaluate(hit,handle);
      const path=pathFor(box,current.frames[0].bounds,current.manifest.instances[0].pose,
        axis,false,rotation,delta,96);
      await p.mouse.move(box.x,box.y);
      await p.mouse.down();
      await p.locator('[data-trial=true]').waitFor({state:'attached'});
      await p.mouse.move(box.x+1,box.y);
      const trace=await p.evaluate(async path=>{
        await probe.settle();
        const {owner,trace:t}=probe;
        if(!owner.hasPointerCapture(t.id)) throw Error('missing capture');
        t.inputs.length=0;
        t.views.forEach(v=>v.length=0);
        for(const [clientX,clientY] of path) {
          await new Promise(resolve=>requestAnimationFrame(()=>{
            owner.dispatchEvent(new PointerEvent('pointermove',{pointerId:t.id,clientX,clientY,
              pointerType:'mouse',buttons:1,isPrimary:true,bubbles:true}));
            resolve();
          }));
        }
        await probe.settle();
        t.cancel='Escape';
        return t;
      },path);
      assert.equal(trace.inputs.length,path.length);
      trace.views.forEach((v,i)=>{
        assert(v.length>1);
        assert(v.every(f=>f.geometry===log.initial[i].total.geometry.bytes));
      });
      trace.inputIntervals=stats(intervals(trace.inputs.map(m=>m.at)));
      trace.frameIntervals=trace.views.map(v=>stats(intervals(v.map(f=>f.submitted))));
      log.paced.push(trace);
      await p.keyboard.press('Escape');
      await p.mouse.up();
      // Cancellation restores the same revision. Wait for the new submissions
      // before asserting their bounds; export gating clears before the next RAF.
      await p.waitForFunction(draws=>!probe.trial() &&
        probe.frames().every((f,i)=>f.draws>draws[i]),trace.views.map(v=>v.at(-1).draws));
      assert.deepEqual((await ready()).manifest,current.manifest);
    }
  }
  assert.deepEqual(await drain(),[]);
  assert.equal(log.downloads.length,2);
  assert.deepEqual(log.errors,[]);
}

let server;
if (import.meta.main) {
await mkdir(out,{recursive:true});
server = await serve(process.argv[2]);
try {
  const {page,browser,errors} = await session({noGpu:log.noGpu});
  log.browser = browser.version();
  log.errors = errors;
  const trace = process.env.COMPOSITOR==='1' ? await browser.newBrowserCDPSession() : null;
  if(trace) {
    // Separate diagnostic run. Retain relative timings, no frame contents or URLs.
    log.compositor={};
    log.presentationUs=[];
    trace.on('Tracing.dataCollected',({value})=>{
      for(const {name,ts} of value) if(/FramePresented|Display::DrawAndSwap|SubmitCompositorFrame|PresentationFeedback|DroppedFrame/.test(name)) {
        log.compositor[name]=(log.compositor[name]||0)+1;
        if(name==='FramePresented') log.presentationUs.push(ts);
      }
    });
    await trace.send('Tracing.start',{categories:'viz,cc,benchmark',transferMode:'ReportEvents'});
  }
  try {
    await exercise(page,await page.context().newCDPSession(page));
    log.summary = summary();
    await writeFile(`${out}/summary.json`,JSON.stringify(log.summary,null,2)+'\n');
    console.log(JSON.stringify(log.summary,null,2));
    log.pass = true;
  } catch (e) {
    log.failure = e.stack;
      log.last = await page.evaluate(() => ({engine:probe.engine(),frames:probe.frames(),
        dpr:devicePixelRatio,viewport:[innerWidth,innerHeight],
        canvases:probe.views().map(panel=>{
          const c=panel.querySelector('canvas'),rect=c.getBoundingClientRect();
          return {pixels:[c.width,c.height],css:[rect.width,rect.height]};
        }),
      trace:probe.trace,traffic:probe.traffic,violations:probe.violations,
      trial:probe.trial()?.textContent,alerts:[...document.querySelectorAll('[role=alert]')].map(e => e.textContent)}))
      .catch(() => null);
    console.error(errors,log.last?.engine?.status,log.last?.trial,log.last?.alerts);
    throw e;
  } finally {
    if(trace) {
      const done=new Promise(resolve=>trace.once('Tracing.tracingComplete',resolve));
      await trace.send('Tracing.end');
      await done;
      log.presentationUs.sort((a,b)=>a-b);
      log.presentationUs=log.presentationUs.map(t=>t-log.presentationUs[0]);
    }
    await browser.close();
  }
} finally {
  server.close();
  await writeFile(`${out}/gestures.json`,JSON.stringify(log)+'\n');
}
}
