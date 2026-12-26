// Release Customizer + CAD worker. See docs/m1/benchmark-method.md.
import {args, diagnostics, serve, session} from './browser05.mjs';
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import {gzipSync} from 'node:zlib';
import {PNG} from 'pngjs';

function count(key, fallback) {
  const n = Number(process.env[key] ?? fallback);
  assert(Number.isSafeInteger(n) && n > 0, `${key} must be a positive integer`);
  return n;
}
const settings = {
  rounds: count('ROUNDS', 3), edits: count('EDITS', 6), complex: count('COMPLEX_EDITS', 2),
  orbitMs: count('ORBIT_MS', 1500), picks: count('PICKS', 3), switches: count('SWITCHES', 2),
  downloads: count('DOWNLOADS', 1), headed: process.env.HEADED === '1',
  software: process.env.SOFTWARE === '1', noGpu: process.env.NO_GPU === '1',
};
const out = process.env.RESULTS || 'out/bench1';
fs.mkdirSync(out, {recursive:true});
const data = {
  date: new Date().toISOString(), settings, args, node: process.version,
  host: [os.platform(), os.release(), os.arch(), os.cpus()[0].model, os.totalmem()],
  payload: {}, runs: [],
};
if (fs.existsSync('.git')) {
  const git = (...args) => execFileSync('git', args, {encoding:'utf8'}).trim();
  data.commit = git('rev-parse', 'HEAD');
  data.dirty = !!git('status', '--porcelain');
}
for (const name of ['customizer', 'cad']) {
  const dir = `dist/${name}`;
  for (const f of fs.readdirSync(dir, {recursive:true}).sort()) {
    if (!/\.(html|css|js|wasm)$/.test(f)) continue;
    const b = fs.readFileSync(`${dir}/${f}`);
    data.payload[`${name}/${f}`] = [b.length, gzipSync(b, {level:9}).length];
  }
}
const save = () => fs.writeFileSync(`${out}/results.json`, JSON.stringify(data));

// Page clock for both input and submission. Keep the first upload even if a
// resize or another animation frame overtakes the Playwright wait.
function observe() {
  const bench = window.bench = {
    first: {}, events: {}, workers: 0,
    engine: () => JSON.parse(document.querySelector('main[data-engine]')?.dataset.engine || 'null'),
    frames: () => [...document.querySelectorAll('section[data-frame]')]
      .filter(el => el.dataset.frame).map(el => JSON.parse(el.dataset.frame)),
    memory: () => ({
      ui: window.testMemory?.buffer.byteLength, worker: bench.engine()?.capacity,
      heap: performance.memory?.usedJSHeapSize,
    }),
  };
  new MutationObserver(records => {
    for (const {target} of records) {
      if (!target.dataset.frame || !target.matches('section')) continue;
      const frame = JSON.parse(target.dataset.frame);
      bench.first[frame.revision] ??= frame;
      if (target === bench.primary && bench.orbit?.at(-1)?.draws !== frame.draws)
        bench.orbit.push(frame);
    }
  }).observe(document, {subtree:true, attributes:true, attributeFilter:['data-frame']});
  for (const type of ['input', 'change', 'click', 'pointerup']) {
    document.addEventListener(type, ev => {
      const el = ev.target.closest('button,input,select,canvas');
      if (el) bench.events[`${type}:${el.id || el.tagName}`] = performance.now();
    }, true);
  }
  window.Worker = class extends Worker {
    constructor(...args) { super(...args); bench.workers++; }
    postMessage(d, ...args) {
      if (bench.inject && d.kind === 'build') {
        bench.inject = false;
        queueMicrotask(() => this.dispatchEvent(new ErrorEvent('error',
          {message:'injected benchmark failure', cancelable:true})));
        return;
      }
      super.postMessage(d, ...args);
    }
  };
}

const frames = p => p.evaluate(() => bench.frames());
const memory = p => p.evaluate(() => bench.memory());
const canvas = p => p.locator('section[data-frame] canvas').first();
const field = name => `.parameter-form input[name="/${name}"]`;
async function preview(p, previous = 0, event = null) {
  await p.waitForFunction(prev => {
    const e = bench.engine();
    return (e?.revision > prev && e.failure) || (e?.can_export && e.accepted > prev && bench.first[e.accepted]);
  }, previous);
  const sample = await p.evaluate(key => {
    const engine = bench.engine();
    return {engine, frame:bench.first[engine.accepted], memory:bench.memory(),
      input:key ? bench.events[key] : 0, workers:bench.workers};
  }, event);
  const {engine:e, frame:f, input} = sample;
  assert(!e.failure, e.status);
  assert.equal(e.accepted, e.revision);
  assert.equal(f.revision, e.manifest.revision);
  const {validation, solid, mesh, packet, total} = e.timings;
  assert([validation, solid, mesh, packet, total, e.encoding, e.transfer, e.decode,
    f.submitMs, f.uploadMs].every(ms => Number.isFinite(ms) && ms>=0), 'Invalid phase timing');
  assert(Math.abs(validation+solid+mesh+packet-total) < 1e-6, 'Worker phases do not sum to total');
  assert(f.uploaded > 0 && f.triangles > 0 && e.bytes > 0, 'Missing preview geometry');
  assert(sample.memory.ui > 0 && e.capacity > 0, 'Missing WASM capacities');
  assert(input >= 0 && input <= e.start && e.start <= e.received && e.received <= f.submitted,
    `Bad timing for ${event}`);
  sample.ms = f.submitted - input;
  return sample;
}

// Estimate the background from the top strip. Search central solid patches
// without relying on a particular model colour, lighting or graphics backend.
async function surface(p) {
  const png = PNG.sync.read(await canvas(p).screenshot());
  const {width:w, height:h, data} = png;
  const rgb = (x,y) => data.readUIntBE(4*(y*w+x), 3);
  const counts = new Map();
  for (let x=10; x<w-10; x++) {
    const color = rgb(x, 8);
    counts.set(color, (counts.get(color) || 0) + 1);
  }
  const [background] = [...counts].sort((a,b) => b[1]-a[1])[0];
  const mask = new Uint8Array(w*h);
  let pixels = 0;
  for (let y=12; y<h-12; y++) for (let x=12; x<w-12; x++) {
    if (x<105 && y>h-105) continue;
    const c = rgb(x,y);
    if (Math.abs((c>>16)-(background>>16)) > 20 ||
        Math.abs(((c>>8)&255)-((background>>8)&255)) > 20 ||
        Math.abs((c&255)-(background&255)) > 20) {
      mask[y*w+x] = 1;
      pixels++;
    }
  }
  const points = [];
  for (const r of [4,2,1]) {
    for (let y=12; y<h-12; y+=r+1) next: for (let x=12; x<w-12; x+=r+1) {
      if (!mask[y*w+x]) continue;
      for (let j=-r; j<=r; j++) for (let k=-r; k<=r; k++)
        if (!mask[(y+j)*w+x+k]) continue next;
      if (points.some(([u,v]) => Math.hypot(u-x/w, v-y/h)<0.08)) continue;
      points.push([x/w,y/h]);
    }
    if (points.length >= 8) break;
  }
  assert(pixels > 100 && points.length, `No surface patch (${pixels} pixels)`);
  points.sort(([x,y],[u,v]) => Math.hypot(x-.5,y-.5)-Math.hypot(u-.5,v-.5));
  return {pixels, background, points:points.slice(0,12)};
}

async function startup(p, url) {
  const t = performance.now();
  await p.goto(url);
  const s = await preview(p);
  assert.equal(s.engine.manifest.configuration.model, 'nuc-gauge');
  s.surface = await surface(p);
  s.visibleCheckMs = performance.now()-t;
  s.adapter = await diagnostics(p);
  return s;
}

function noUpload(start, end) {
  assert.equal(end.length, start.length);
  end.forEach((f,i) => {
    assert.equal(f.revision, start[i].revision);
    assert.equal(f.totalBytes, start[i].totalBytes, 'Unexpected geometry upload');
    assert.equal(f.uploaded, 0);
  });
}

async function picks(p) {
  const patch = await surface(p);
  const start = await frames(p);
  const samples = [];
  const click = async point => {
    const before = await frames(p);
    const box = await canvas(p).boundingBox();
    await p.mouse.click(box.x+point[0]*box.width, box.y+point[1]*box.height);
    await p.waitForFunction(before => bench.frames().every((f,i) => f.draws > before[i].draws), before);
    const {end,input} = await p.evaluate(() => ({end:bench.frames(),input:bench.events['pointerup:CANVAS']}));
    noUpload(start, end);
    const {hit,pickMs} = end[0];
    assert(Number.isFinite(pickMs), 'Primary frame missing pick query');
    for (const f of end) assert.deepEqual(f.hit, hit, 'Linked selection diverged');
    const ms = end.map(f => f.submitted-input);
    assert(ms.every(t => t>=0));
    samples.push({point, hit, pickMs, ms});
    return hit;
  };
  let target;
  for (const point of patch.points) {
    if (await click(point)) { target = point; break; }
  }
  assert(target, `All ${patch.points.length} surface clicks missed`);
  for (let i=0; i<settings.picks; i++) {
    if (i) assert(await click(target), 'Repeat pick missed');
    assert.equal(await click([.025,.025]), null, 'Background did not clear selection');
  }
  return {start, end:await frames(p), patch, samples, memory:await memory(p)};
}

async function orbit(p) {
  const box = await canvas(p).boundingBox();
  const start = await frames(p);
  const move = x => p.mouse.move(box.x + x*box.width, box.y + box.height/2);
  await move(.5);
  await p.mouse.down();
  await p.evaluate(() => {
    bench.orbit = [];
    bench.primary = document.querySelector('section[data-frame]');
  });
  let moves = 0;
  const t = performance.now();
  do {
    await move(.5 + .25*Math.sin((performance.now()-t)/300));
    moves++;
  } while (performance.now()-t < settings.orbitMs);
  const elapsed = performance.now()-t;
  await move(.5);
  await p.mouse.up();
  const trace = await p.evaluate(async () => {
    await new Promise(requestAnimationFrame);
    await new Promise(requestAnimationFrame);
    bench.primary = null;
    const recorded = bench.orbit;
    let queueDrainMs = null;
    if (window.testGPU) {
      const t = performance.now();
      await window.testGPU.queue.onSubmittedWorkDone();
      queueDrainMs = performance.now()-t;
    }
    return {recorded, queueDrainMs};
  });
  assert(trace.recorded.length >= 2, 'Too few orbit submissions; increase ORBIT_MS');
  const end = await frames(p);
  noUpload(start, end);
  await p.waitForTimeout(500);
  const idleDraws = (await frames(p))[0].draws-end[0].draws;
  assert.equal(idleDraws, 0, 'Unexpected idle submissions');
  return {start, end, moves, elapsed, idleDraws, ...trace};
}

async function download(p, scene, ext) {
  const button = ext === 'zip' ? '#bundle' : '#export';
  if (ext !== 'zip') await p.selectOption('#format', ext);
  const t = performance.now();
  const [file] = await Promise.all([p.waitForEvent('download'), p.click(button)]);
  const path = await file.path();
  const ms = performance.now()-t;
  const bytes = fs.statSync(path).size;
  const e = await p.evaluate(() => bench.engine());
  const a = e.artifact;
  assert.equal(a.ext, ext);
  assert.equal(a.revision, e.accepted);
  assert(bytes > 0 && bytes === a.bytes);
  assert.equal(a.part, null);
  const row = {scene, ...a, downloadMs:ms, name:file.suggestedFilename(), memory:await memory(p)};
  if (ext === 'manifest') {
    const manifest = JSON.parse(fs.readFileSync(path, 'utf8'));
    assert.deepEqual(manifest.configuration, e.manifest.configuration);
    row.manufacturingTriangles = manifest.export.build.reduce((n,i) => n+i.triangles, 0);
  }
  return row;
}

async function details(p, run) {
  run.previews = [];
  run.scenes = [];
  run.exports = [];
  let current = run.warm;
  const change = async (scene, kind, event, action) => {
    await action();
    current = await preview(p, current.frame.revision, event);
    run.previews.push({scene, kind, ...current});
    return current.engine.manifest.configuration;
  };
  const edit = async (scene, key, value, kind='edit') => {
    const id = await p.locator(field(key)).getAttribute('id');
    const config = await change(scene, kind, `input:${id}`, () => p.fill(field(key), String(value)));
    assert.equal(config.parameters[key], value);
  };
  const select = async (scene, model) => {
    const config = await change(scene, 'switch', 'input:model', () => p.selectOption('#model', model));
    assert.equal(config.model, model);
  };
  const load = async (scene, params) => {
    const design = structuredClone(current.engine.manifest.configuration);
    Object.assign(design.parameters, params);
    const config = await change(scene, 'import', 'change:import', () => p.setInputFiles('#import', {
      name:`${scene}.json`, mimeType:'application/json', buffer:Buffer.from(JSON.stringify(design)),
    }));
    assert.deepEqual(config, design);
  };
  const exercise = async (name, key, values, n) => {
    console.log(`Measuring ${name}`);
    for (let i=0; i<n; i++) await edit(name, key, values[i%2]);
    const {manifest} = current.engine;
    const ids = manifest.instances.map(i => manifest.parts[i.part].id);
    if (name === 'tray') assert.deepEqual(ids, ['tray']);
    if (name === 'spacers') assert.equal(ids.filter(id => id === 'spacer').length, 4);
    if (name === 'enclosure') assert.deepEqual(ids.sort(), ['base','lid']);
    const scene = {name, revision:current.frame.revision, adapter:await diagnostics(p)};
    run.scenes.push(scene);
    scene.picks = await picks(p);
    scene.orbit = await orbit(p);
    const before = await frames(p);
    for (let i=0; i<settings.downloads; i++)
      for (const ext of ['step','stl','glb','3mf','manifest','zip'])
        run.exports.push(await download(p, name, ext));
    noUpload(before, await frames(p));
    save();
  };
  await edit('gauge', 'clearance', .4, 'warmup');
  await exercise('gauge', 'clearance', [.15,.6], settings.edits);
  await select('rack', 'nuc-rackmount');
  await load('tray', {layout:'tray', device:'nuc7', spacers:false});
  await exercise('tray', 'side_clearance', [.25,.2], settings.complex);
  await load('spacers', {layout:'paired', device:'nuc8', right_device:'nuc8', spacers:true});
  await exercise('spacers', 'side_clearance', [.3,.2], settings.complex);
  await select('enclosure', 'enclosure');
  await exercise('enclosure', 'width', [104,96], settings.complex);

  await p.click('#multi');
  await p.waitForFunction(() => bench.frames().length === 3);
  const mount = await p.evaluate(() => ({
    frames:bench.frames(), input:bench.events['click:multi'], memory:bench.memory(),
  }));
  run.linked = await picks(p);
  run.linked.mount = mount;
  for (const id of ['base','lid']) {
    const before = await frames(p);
    await p.click(`[data-part="${id}"]`);
    await p.waitForFunction(prev => bench.frames().every((f,i) => f.draws > prev[i].draws), before);
    const end = await frames(p);
    noUpload(before, end);
    assert.equal(current.engine.manifest.parts[end[0].hit?.part]?.id, id);
    for (const f of end) assert.deepEqual(f.hit, end[0].hit);
    run.linked[id] = end;
  }
  await p.click('#multi');
  await p.waitForFunction(() => bench.frames().length === 1);
  const before = await frames(p);
  await p.click('#edges');
  await p.waitForFunction(n => bench.frames()[0].draws > n, before[0].draws);
  run.edges = await frames(p);
  noUpload(before, run.edges);
  save();

  for (let i=0; i<settings.switches; i++) {
    await select('gauge','nuc-gauge');
    await select('washer','washer');
    await select('enclosure','enclosure');
  }
  const rejected = async (value, failure) => {
    await p.fill(field('width'), String(value));
    await p.waitForFunction(kind => bench.engine().failure === kind, failure);
    const state = await p.evaluate(() => ({engine:bench.engine(), frame:bench.frames()[0], workers:bench.workers}));
    assert.equal(state.engine.accepted, current.frame.revision);
    assert.equal(state.frame.revision, current.frame.revision);
    assert(!state.engine.can_export && await p.isDisabled('#export') && await p.isDisabled('#bundle'));
    return state;
  };
  run.invalid = await rejected(1, 'InvalidParameters');
  await edit('enclosure', 'width', 102, 'correct');
  assert.equal(current.workers, run.invalid.workers);
  await p.evaluate(() => { bench.inject = true; });
  run.fault = await rejected(108, 'Worker');
  const config = await change('enclosure', 'restart', 'click:restart', () => p.click('#restart'));
  assert.equal(config.parameters.width, 108);
  assert.equal(current.workers, run.fault.workers + 1);
  assert(current.engine.epoch > run.fault.engine.epoch);
  run.recovered = await picks(p);
}

const server = await serve();
try {
  for (let i=0; i<settings.rounds; i++) {
    const {browser,page:p,errors} = await session({noGpu:settings.noGpu,replaceDesign:true});
    const run = {trial:i+1, browser:browser.version(), errors};
    data.runs.push(run);
    try {
      await p.addInitScript(observe);
      const cdp = await p.context().newCDPSession(p);
      const url = `${server.root}/customizer/?model=nuc-gauge&debug`;
      await cdp.send('Network.setCacheDisabled', {cacheDisabled:true});
      run.cold = await startup(p, url);
      await cdp.send('Network.setCacheDisabled', {cacheDisabled:false});
      await p.goto(url);
      await preview(p); // prime the cache
      run.warm = await startup(p, url);
      console.log(run.trial, run.warm.adapter);
      save();
      if (i === settings.rounds-1) await details(p, run);
      assert.deepEqual(errors, []);
      run.pass = true;
    } catch (e) {
      run.failure = String(e);
      run.last = await p.evaluate(() => ({engine:bench.engine(), frames:bench.frames(),
        alerts:[...document.querySelectorAll('[role=alert]')].map(e => e.textContent)})).catch(() => null);
      console.error(e, errors, run.last?.engine?.status, run.last?.alerts);
      process.exitCode = 1;
    } finally {
      save();
      await browser.close();
    }
  }
} finally {
  server.close();
}
