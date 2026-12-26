// Paired release measurements. Run from the repository root; see docs/m2/benchmarks.md.
import {args, diagnostics, serve, session} from './browser05.mjs';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import {resolve} from 'node:path';
import {gzipSync} from 'node:zlib';

const [command, source, after] = process.argv.slice(2);
const smoke = process.env.SMOKE === '1';
const n = smoke ? 1 : 20;
const read = file => JSON.parse(fs.readFileSync(file, 'utf8'));

function payload(dist, app) {
  const files = {};
  for (const dir of [app, 'cad']) {
    for (const file of fs.readdirSync(`${dist}/${dir}`, {recursive:true}).sort()) {
      if (!/\.(css|js|html|wasm)$/.test(file)) continue;
      const path = `${dir}/${file}`;
      const b = fs.readFileSync(`${dist}/${path}`);
      files[path] = {bytes:b.length, gzip9:gzipSync(b, {level:9}).length,
        sha256:createHash('sha256').update(b).digest('hex')};
    }
  }
  return files;
}

// Keep browser performance.now() as the clock on both sides of each action.
// Retain the first submitted frame even if another redraw precedes Playwright.
function observe() {
  const b = window.bench = {
    workers:0, builds:0, exports:0, first:{}, events:{},
    engine:() => JSON.parse(document.querySelector('main[data-engine]')?.dataset.engine || 'null'),
    frames:() => [...document.querySelectorAll('section[data-frame]')]
      .filter(el => el.dataset.frame).map(el => JSON.parse(el.dataset.frame)),
    memory:() => ({ui:window.testMemory?.buffer.byteLength, worker:b.engine()?.capacity,
      heap:performance.memory?.usedJSHeapSize}),
  };
  new MutationObserver(records => {
    for (const {target} of records) {
      if (!target.matches('section') || !target.dataset.frame) continue;
      const frame = JSON.parse(target.dataset.frame);
      b.first[frame.revision] ??= frame;
    }
  }).observe(document, {subtree:true, attributes:true, attributeFilter:['data-frame']});
  for (const type of ['input','change','click']) {
    document.addEventListener(type, ev => {
      const el = ev.target.closest('button,input,select');
      if (el) b.events[`${type}:${el.dataset.part || el.name || el.id}`] = performance.now();
    }, true);
  }
  window.Worker = class extends Worker {
    constructor(...args) { super(...args); b.workers++; }
    postMessage(d, ...args) {
      if (d.kind === 'build') b.builds++;
      if (d.kind === 'export') b.exports++;
      super.postMessage(d, ...args);
    }
  };
  // The app clicks a detached anchor, so a document listener cannot see it.
  const click = HTMLAnchorElement.prototype.click;
  HTMLAnchorElement.prototype.click = function() {
    if (this.download) b.anchor = performance.now();
    return click.call(this);
  };
}

function nonnegative(...values) {
  assert(values.every(x => Number.isFinite(x) && x >= 0), `Invalid measurement: ${values}`);
}

async function preview(p, path, prev, event) {
  await p.waitForFunction(last => {
    const e = bench.engine();
    return e?.revision > last && (e.failure || (e.can_export && e.accepted > last && bench.first[e.accepted]));
  }, prev?.revision ?? 0);
  const {e, f, input, memory, workers, builds} = await p.evaluate(key => {
    const e = bench.engine();
    return {e, f:bench.first[e.accepted], input:key ? bench.events[key] : 0,
      memory:bench.memory(), workers:bench.workers, builds:bench.builds};
  }, event);
  assert(!e.failure, e.status);
  assert.equal(e.accepted, e.revision);
  assert.equal(f.revision, e.accepted);
  assert.equal(e.manifest.revision, f.revision);
  assert.equal(workers, 1);
  assert.equal(builds, (prev?.builds ?? 0) + 1);
  const {validation, solid, mesh, packet, total} = e.timings;
  nonnegative(validation, solid, mesh, packet, total, e.encoding, e.transfer, e.decode,
    e.ready, e.build, f.submitMs, f.uploadMs, input, e.start-input, e.received-e.start, f.submitted-e.received);
  assert(Math.abs(validation + solid + mesh + packet - total) < 1e-6, 'Inconsistent worker times');
  assert(!prev || input > prev.frame.submitted);
  assert(f.uploaded > 0 && f.triangles > 0 && e.bytes > 0 && memory.ui > 0 && memory.worker > 0);
  const {configuration, parts, instances} = e.manifest;
  return {path, revision:e.accepted, builds, configuration, input, ms:f.submitted-input,
    start:e.start, received:e.received, ready:e.ready, build:e.build, ...e.timings,
    encoding:e.encoding, transfer:e.transfer, decode:e.decode, bytes:e.bytes, frame:f, memory,
    instances:instances.map(i => parts[i.part].id), volumes:parts.map(part => part.volume_mm3),
    cache:e.manifest.cache};
}

async function step(p, current) {
  const before = await p.evaluate(() => ({frame:bench.frames()[0], exports:bench.exports}));
  const t = performance.now();
  const [file] = await Promise.all([p.waitForEvent('download'), p.click('#export')]);
  const path = await file.path();
  const downloadMs = performance.now()-t;
  assert.equal(await file.failure(), null);
  const {e, input, anchor, memory, frame, builds, exports} = await p.evaluate(() => ({
    e:bench.engine(), input:bench.events['click:export'], anchor:bench.anchor, memory:bench.memory(),
    frame:bench.frames()[0], builds:bench.builds, exports:bench.exports,
  }));
  const a = e.artifact;
  assert.equal(a.ext, 'step');
  assert.equal(a.part, null);
  assert.equal(a.revision, current.revision);
  assert.equal(e.accepted, current.revision);
  assert.equal(builds, current.builds);
  assert.equal(exports, before.exports+1);
  assert.equal(frame.totalBytes, before.frame.totalBytes);
  assert(input > current.frame.submitted && input <= e.start && e.start <= anchor);
  nonnegative(a.ms, a.transfer, downloadMs);
  const b = fs.readFileSync(path);
  assert.equal(b.length, a.bytes);
  assert(b.toString('ascii', 0, 32).startsWith('ISO-10303-21;'));
  assert(b.toString('ascii', b.length-64).includes('END-ISO-10303-21;'));
  await file.delete();
  return {...a, name:file.suggestedFilename(), input, anchor, clickMs:anchor-input, downloadMs, memory};
}

async function selection(p, data, current) {
  await p.click('#multi');
  await p.waitForFunction(() => bench.frames().length === 3);
  const start = data.mount = await p.evaluate(() => bench.frames());
  for (let i=0; i<Math.max(2,n); i++) {
    const id = i%2 ? 'lid' : 'base';
    const part = current.instances.indexOf(id);
    assert(part >= 0);
    const before = await p.evaluate(() => bench.frames());
    await p.click(`[data-part="${id}"]`);
    await p.waitForFunction(({before, part}) => {
      const end = bench.frames();
      return end.length === 3 && end.every((f,j) => f.draws > before[j].draws && f.hit?.part === part);
    }, {before, part});
    const row = await p.evaluate(id => ({id, input:bench.events[`click:${id}`], frames:bench.frames(),
      builds:bench.builds, memory:bench.memory()}), id);
    assert.equal(row.builds, current.builds);
    for (const [j, f] of row.frames.entries()) {
      assert.equal(f.revision, current.revision);
      assert.equal(f.totalBytes, start[j].totalBytes);
      assert.equal(f.uploaded, 0);
      assert.deepEqual(f.hit, row.frames[0].hit);
      assert.equal(f.hit.part, part);
      nonnegative(f.submitted-row.input);
      assert(row.input >= before[j].submitted);
    }
    row.ms = Math.max(...row.frames.map(f => f.submitted-row.input));
    data.selections.push(row);
  }
}

async function* exercise(p, data, save) {
  const {version} = data;
  let current = data.startups.at(-1).warm;
  const remember = async (path, key, action) => {
    await action();
    current = await preview(p, path, current, key);
    data.edits.push(current);
  };
  const model = async id => {
    // NativeSelect can dispatch during input, before the subsequent change.
    // Start at the earlier event so the entire dispatch cost is counted.
    await remember(`switch ${id}`, 'input:model', () => p.selectOption('#model', id));
    assert.equal(current.configuration.model, id);
  };
  const field = async (path, key, value) => {
    const name = version === 'm1' ? key : `/${key}`;
    const expected = structuredClone(current.configuration);
    assert.notEqual(expected.parameters[key], value);
    expected.parameters[key] = value;
    if (key === 'device') {
      const select = p.locator(`select[name="${name}"]`);
      await remember(path, `input:${name}`, () => select.selectOption({label:value}));
    } else {
      const input = p.locator(`input[name="${name}"]:not([type=range])`);
      await remember(path, `input:${name}`, () => input.fill(String(value)));
    }
    assert.deepEqual(current.configuration, expected);
  };
  await field('warmup', 'clearance', .4);
  await model('nuc-rackmount');
  assert.deepEqual(current.instances, ['left','right']);
  const defaults = current.configuration.parameters;
  assert.equal(defaults.layout, 'paired');
  assert.equal(defaults.device, 'nuc7');
  assert.equal(defaults.right_device, 'nuc8');
  assert.equal(defaults.spacers, false);
  await p.selectOption('#format', 'step');
  const checkRack = hits => {
    assert.deepEqual(current.instances, ['left','right']);
    if (version === 'm1') return;
    const c = current.cache;
    assert(c, 'Missing M2 manifest.cache');
    assert.equal(c.solid_hits, hits);
    assert.equal(c.mesh_hits, hits);
    assert.equal(c.solid_builds, 2-hits);
    assert.equal(c.solid_misses, 2-hits);
    assert.equal(c.mesh_misses, 2-hits);
  };
  if (command==='balanced') {
    // Two passes, reversed starting device. 19 intervening distinct
    // clearances evict BOTH halves even with a 16-entry LRU. Never rely
    // on that assumption: verify every transition below. Smoke uses
    // unique clearances too, so it tests the same eviction contract.
    const seed=Number(process.env.SEED||0);
    data.seed=seed;
    const count=smoke?8:20;
    const seen=new Map();
    const shape=s=>[s.configuration,s.instances,s.volumes,s.frame.triangles];
    for(let i=-2;i<2*count;i++) {
      const direction=(i+2+seed+Number(i>=count))%2;
      const a=direction?'nuc8':'nuc7', b=direction?'nuc7':'nuc8';
      if(current.configuration.parameters.device!==a) {
        await field('position','device',a);
        if(i>-2) checkRack(2);
      }
      const gap=i<0?.45+i*.01:(105+8*((7*i+seed)%count))/1000;
      const label=s=>i<0?'prime '+s:s;
      await field(label('shared'),'side_clearance',gap);
      checkRack(0);
      const first=current;
      await field(label(`${a} → ${b}`),'device',b);
      checkRack(1);
      assert.equal(current.volumes[1],first.volumes[1]);
      assert.notEqual(current.volumes[0],first.volumes[0]);
      if(i>=count) {
        const [left,right]=seen.get(gap);
        assert.deepEqual(shape(first),right);
        assert.deepEqual(shape(current),left);
      } else if(i>=0) seen.set(gap,[shape(first),shape(current)]);
      await field(label('cached'),'device',a);
      checkRack(2);
      assert.deepEqual(shape(first),shape(current));
      data.load.push(os.loadavg());
      save();
      yield `matched ${i}`;
    }
    return;
  }
  // Each A has a new shared clearance. B can reuse the right holder, but
  // cannot have seen this left holder. Only the return to A repeats both.
  for (const [a,b] of [['nuc7','nuc8'], ['nuc8','nuc7']]) {
    if (a !== current.configuration.parameters.device) await field('turnaround', 'device', a);
    for (let i=0; i<n; i++) {
      const clearance = (105 + 4*(i + (a === 'nuc7' ? 0 : n)))/1000;
      await field('shared clearance', 'side_clearance', clearance);
      checkRack(0);
      const first = current;
      await field(`${a} → ${b}`, 'device', b);
      checkRack(1);
      assert.equal(current.volumes[1], first.volumes[1]);
      assert.notEqual(current.volumes[0], first.volumes[0]);
      await field('return to A', 'device', a);
      checkRack(2);
      assert.deepEqual(current.volumes, first.volumes);
      assert.equal(current.frame.triangles, first.frame.triangles);
      data.exports.push(await step(p, current));
      console.log(a, i+1, 'shared / one bay / return (ms)', ...data.edits.slice(-3).map(s => Math.round(s.ms)));
      save();
      yield `rack ${a} ${i}`;
    }
  }
  data.mixedStart = data.edits.length;
  // 100 further parameter edits interleaved with 60 model switches, same worker.
  for (let i=0; i<n; i++) {
    await model('nuc-gauge');
    await field('gauge clearance', 'clearance', .15);
    await field('gauge clearance', 'clearance', .6);
    await model('washer');
    await field('washer thickness', 'thickness', (25+i)/10);
    await model('enclosure');
    await field('enclosure width', 'width', 100+i);
    await field('enclosure width', 'width', 120+i);
    save();
    yield `mixed ${i}`;
  }
  assert.deepEqual(current.instances, ['base','lid']);
  await selection(p, data, current);
}

async function* run(version, source, output) {
  assert(['m1','m2','m2.5'].includes(version), 'Usage: node scripts/bench2.mjs m1|m2|m2.5 [dist directory] OR pair M2_DIST NEW_DIST');
  const out = resolve(output || `out/bench2-${version}${smoke ? '-smoke' : ''}`);
  const dist = resolve(source ?? (version === 'm1' ? 'out/m2-before-dist' : 'dist'));
  fs.mkdirSync(out, {recursive:true});
  const scratch = fs.mkdtempSync(`${out}/scratch-`);
  const data = {version, date:new Date().toISOString(), n, args, node:process.version,
    noGpu:process.env.NO_GPU === '1', headed:process.env.HEADED === '1',
    host:[os.platform(), os.release(), os.arch(), os.cpus()[0].model, os.totalmem()],
     startups:[], edits:[], exports:[], selections:[]};
  if(command==='balanced') data.load=[];
  const save = () => fs.writeFileSync(`${out}/results.json`, JSON.stringify(data)+'\n');
  const root = process.cwd();
  try {
    fs.cpSync(dist, `${scratch}/dist`, {recursive:true});
    // The pinned M1/M2 controls and explicit pre-split workload trees retain
    // their original URLs and file hashes. Measure only the UI under test.
    const frozen = version === 'm1' || (version === 'm2' && command === 'pair');
    const archived = source && command !== 'pair' && !fs.existsSync(`${dist}/customizer`) &&
      fs.existsSync(`${dist}/studio/studio_bg.wasm`);
    const app = frozen || archived ? 'studio' : 'customizer';
    data.payload = payload(`${scratch}/dist`, app);
    if (version === 'm1') {
      assert.deepEqual(data.payload, read(`${root}/docs/m1/evidence/payload.json`));
    }
    if (version === 'm2' && command === 'pair') {
      assert.deepEqual(data.payload, read(`${root}/docs/m2/evidence/perf/final.json`).payload);
    }
    const server = await serve(`${scratch}/dist`);
    try {
      for (let i=command==='balanced'?n-1:0; i<n; i++) {
        const {browser,page:p,errors} = await session({noGpu:data.noGpu});
        const pair = {browser:browser.version(), errors};
        data.startups.push(pair);
        try {
          await p.addInitScript(observe);
          const cdp = await p.context().newCDPSession(p);
          const startup = async path => {
            await p.goto(`${server.root}/${app}/?model=nuc-gauge&debug`);
            const s = await preview(p, path);
            assert.equal(s.configuration.model, 'nuc-gauge');
            s.adapter = await diagnostics(p);
            return s;
          };
          await cdp.send('Network.setCacheDisabled', {cacheDisabled:true});
          pair.cold = await startup('cold');
          await cdp.send('Network.setCacheDisabled', {cacheDisabled:false});
          await startup('prime');
          pair.warm = await startup('warm');
          console.log(`Startup ${i+1}:`, pair.cold.ms, pair.warm.ms, pair.warm.adapter.adapter);
          save();
          if (i === n-1) {
            yield `startup ${i}`;
            yield* exercise(p, data, save);
          }
          assert.deepEqual(errors, []);
        } catch (e) {
          data.last = await p.evaluate(() => ({engine:bench.engine(), frames:bench.frames(),
            alerts:[...document.querySelectorAll('[role=alert]')].map(e => e.textContent)})).catch(() => null);
          console.error(errors, data.last?.engine?.status, data.last?.alerts);
          throw e;
        } finally {
          await browser.close();
        }
        if (i !== n-1) yield `startup ${i}`;
      }
      data.pass = true;
    } catch (e) {
      data.failure = String(e);
      throw e;
    } finally {
      save();
      server.close();
    }
  } finally {
    fs.rmSync(scratch, {recursive:true, force:true});
  }
  if(command!=='balanced') fs.writeFileSync(`${out}/summary.md`, summary(data));
}

function stats(rows, metric, target) {
  const values = rows.map(typeof metric === 'function' ? metric : row => row[metric]).sort((a,b) => a-b);
  nonnegative(...values);
  return percentiles(values, target);
}

function percentiles(values, target) {
  assert(values.length > 0 && values.every(Number.isFinite));
  const n = values.length;
  const median = (values[Math.floor((n-1)/2)] + values[Math.floor(n/2)])/2;
  const p95 = values[Math.ceil(.95*n)-1];
  const status = target ? ` (${p95 < target ? 'pass' : 'miss'} <${target})` : '';
  return `${median.toFixed(2)} / ${p95.toFixed(2)}${status}`;
}

function summary(...runs) {
  assert(runs.length, 'Usage: node scripts/bench2.mjs summary M1.json [M2.json]');
  const current = runs.some(d => 'customizer/customizer_bg.wasm' in d.payload);
  const lines = [current ? '# Customizer release samples' : '# Studio release samples', '',
    'Median / nearest-rank p95, milliseconds unless labelled. Targets apply to p95.'];
  const row = (...cells) => lines.push(`| ${cells.join(' | ')} |`);
  const table = (first, ...cols) => {
    lines.push('');
    row(first, ...cols);
    row('---', ...cols.map(() => '---:'));
  };
  const base = runs[0];
  for (const data of runs) {
    const {version, startups, edits, mixedStart, selections, exports, n} = data;
    assert.equal(data.pass, true, 'Incomplete run');
    assert.equal(startups.length, n);
    assert.equal(mixedStart, 6*n + 3);
    assert.equal(edits.length-mixedStart, 8*n);
    assert.equal(exports.length, 2*n);
    assert.deepEqual(exports.map(e => e.revision), edits.filter(e => e.path === 'return to A').map(e => e.revision));
    assert.equal(selections.length, Math.max(2,n));
    const first = startups[0].cold.adapter;
    assert(first.adapter, 'Missing adapter');
    for (const pair of startups) {
      assert.deepEqual(pair.errors, []);
      assert.equal(pair.browser, base.startups[0].browser);
      for (const s of [pair.cold,pair.warm]) assert.deepEqual(s.adapter, first);
    }
    assert.deepEqual(first.adapter, base.startups[0].cold.adapter.adapter);
    assert.equal(first.dpr, base.startups[0].cold.adapter.dpr);
    assert.deepEqual(data.host, base.host);
    assert.deepEqual(data.args, base.args);
    assert.equal(data.headed, base.headed);
    assert.equal(data.noGpu, base.noGpu);
    assert.equal(data.n, base.n);
    if (data !== base) {
      assert.equal(version, base.version === 'm1' ? 'm2' : 'm2.5');
      const inputs = ({path,configuration,instances}) => ({path,configuration,instances});
      assert.deepEqual(edits.map(inputs), base.edits.map(inputs), 'Workloads differ');
      for (const kind of ['cold','warm']) {
        assert.deepEqual(startups.map(p => inputs(p[kind])), base.startups.map(p => inputs(p[kind])));
      }
      assert.deepEqual(selections.map(s => s.id), base.selections.map(s => s.id));
    }
    lines.push('', `## ${version.toUpperCase()}${n === 1 ? ' (smoke)' : ''}`, '',
      `${data.date} · ${data.host[3]} · Node ${data.node} · Chromium ${startups[0].browser}`,
      '', `${first.backend} · ${first.pixels.join(' × ')} px · DPR ${first.dpr}`);
  }
  const names = runs.map(d => d.version.toUpperCase());
  if (runs.length === 2) {
    const later = runs[1].edits;
    const changed = base.edits.filter((s,i) => s.frame.triangles !== later[i].frame.triangles);
    const deltas = base.edits.flatMap((s,i) => s.volumes.map((v,j) => Math.abs(v-later[i].volumes[j])));
    nonnegative(...deltas);
    if (runs[1].version === 'm2.5') {
      assert.equal(changed.length, 0);
      assert.equal(Math.max(...deltas), 0);
      assert.deepEqual(base.exports.map(s=>s.bytes), runs[1].exports.map(s=>s.bytes));
    }
    lines.push('', `Matched ${later.length} ordered preview requests by path, configuration and instance part IDs.`,
      `${changed.length} triangle-count changes; maximum absolute part-volume difference: ${Math.max(...deltas)} mm³.`);
  }
  const sizeColumns = names.flatMap(v => [`${v} bytes`, `${v} gzip-9`]);
  const worker = f => f.startsWith('cad/') || f.endsWith('/engine-worker.js');
  const sizes = (payload, include) => {
    const files = Object.keys(payload).filter(include);
    return ['bytes','gzip9'].map(key => files.reduce((sum,f) => sum + payload[f][key], 0));
  };
  const bootstrap = current ? 'the app directory' : '`studio/`';
  lines.push('', `The worker subtotal includes the bootstrap in ${bootstrap}. UI JS includes snippets.`,
    'Embedded CSS stays in HTML and WASM. The all-JS row overlaps both subtotals.');
  table('Resource', ...sizeColumns, ...(runs.length === 2 ? ['Δ gzip-9'] : []));
  for (const [label, include] of [
    ['UI HTML', f => f.endsWith('.html')],
    ['UI external CSS', f => f.endsWith('.css')],
    ['UI JS', f => !worker(f) && f.endsWith('.js')],
    ['UI WASM', f => !worker(f) && f.endsWith('.wasm')],
    ['UI subtotal', f => !worker(f)],
    ['Worker JS', f => worker(f) && f.endsWith('.js')],
    ['Worker WASM', f => worker(f) && f.endsWith('.wasm')],
    ['Worker subtotal', worker],
    ['Total', () => true],
    ['All JS', f => f.endsWith('.js')],
  ]) {
    const v = runs.flatMap(d => sizes(d.payload,include));
    if (runs.length === 2) v.push(v[3]-v[1]);
    row(label, ...v);
  }
  table('File', ...sizeColumns);
  const files = new Set(runs.flatMap(d => Object.keys(d.payload)));
  for (const f of files) row(`\`${f}\``, ...runs.flatMap(({payload}) =>
    payload[f] ? [payload[f].bytes,payload[f].gzip9] : ['—','—']));
  row('Total', ...runs.flatMap(d => sizes(d.payload, () => true)));

  const groups = runs.map(({startups,edits}) => ({
    cold:startups.map(s => s.cold), warm:startups.map(s => s.warm),
    'one bay':edits.filter(s => s.path.includes('→')),
    ...Object.groupBy(edits, s => s.path),
  }));
  lines.push('', '## Event to submission', '',
    'One bay pools both directions, excluding returns to A. The individual directions follow separately.');
  table('Preview', 'n each', ...names);
  for (const key of Object.keys(groups[0])) {
    const target = key === 'one bay' || key.includes('→') ? 1000 : undefined;
    row(key, groups[0][key].length, ...groups.map(g => stats(g[key], 'ms', target)));
  }
  table('One-bay changes at or above 1,000 ms', ...names);
  for (const key of Object.keys(groups[0]).filter(k => k === 'one bay' || k.includes('→'))) {
    row(key, ...groups.map(g => `${g[key].filter(s => s.ms >= 1000).length} / ${g[key].length}`));
  }
  if (groups.length === 2) {
    lines.push('', `Differences below pair the same rack inputs in order. Positive values mean ${names[1]} was faster.`);
    const delta = names.join(' − ');
    table('Rack path', 'Pairs', `${names[1]} faster`, `${delta} event → submit`, `${delta} solid`, `${delta} mesh`);
    for (const key of ['shared clearance','one bay','nuc7 → nuc8','nuc8 → nuc7','return to A']) {
      const diff = field => groups[0][key].map((s,i) => s[field]-groups[1][key][i][field]).sort((a,b) => a-b);
      const ms = diff('ms');
      row(key, ms.length, ms.filter(v => v>0).length, percentiles(ms), percentiles(diff('solid')), percentiles(diff('mesh')));
    }
  }
  table('One-bay breakdown', 'n each', ...names);
  for (const [label, metric] of [
    ['Solid construction', 'solid'],
    ['Solid share of event → submission (%)', s => 100*s.solid/s.ms],
    ['All other work including debounce', s => s.ms-s.solid],
    ['Tessellation', 'mesh'], ['CPU upload', s => s.frame.uploadMs],
  ]) row(label, groups[0]['one bay'].length, ...groups.map(g => stats(g['one bay'],metric)));
  table('Interaction', 'n each', ...names);
  for (const [label, series, key] of [
    ['Selection → last of three submissions', 'selections', 'ms'],
    ['STEP worker', 'exports', 'ms'], ['STEP transfer', 'exports', 'transfer'],
    ['STEP click → anchor', 'exports', 'clickMs'], ['STEP through local download', 'exports', 'downloadMs'],
    ['STEP bytes', 'exports', 'bytes'],
  ]) row(label, base[series].length, ...runs.map(d => stats(d[series], key)));
  for (const [i, data] of runs.entries()) {
    const paths = Object.entries(groups[i]);
    lines.push('', `## ${names[i]} phases`, '',
      `Worker ready, cold: ${stats(groups[i].cold, 'ready')}; warm: ${stats(groups[i].warm, 'ready')}.`);
    const bay = groups[i]['one bay'];
    const slowest = bay.toSorted((a,b) => b.ms-a.ms).slice(0,5);
    lines.push('', 'Slowest one-bay samples, individual milliseconds. Rank 1 is the slowest.');
    table('Rank', 'Revision', 'Direction', 'Clearance (mm)', 'Event → submit', 'Event → dispatch',
      'Solid', 'Mesh', 'Packet', 'Receipt → submit');
    for (const [index, s] of slowest.entries()) {
      row(index+1, s.revision, s.path, s.configuration.parameters.side_clearance,
        ...[s.ms,s.start-s.input,s.solid,s.mesh,s.packet,s.frame.submitted-s.received].map(x => x.toFixed(2)));
    }
    table('Preview', 'n', 'Start → dispatch', 'Dispatch → receipt', 'Receipt → submit');
    for (const [key, ss] of paths) row(key, ss.length, stats(ss, s => s.start-s.input),
      stats(ss, 'build'), stats(ss, s => s.frame.submitted-s.received));
    table('Preview', 'n', 'Validation', 'Solid', 'Mesh', 'Packet', 'Job total');
    for (const [key, ss] of paths) row(key, ss.length, ...['validation','solid','mesh','packet','total']
      .map(k => stats(ss,k)));
    table('Preview', 'n', 'Encode', 'Transfer', 'Decode', 'Upload', 'CPU draw', 'Uploaded bytes');
    for (const [key, ss] of paths) row(key, ss.length, ...['encoding','transfer','decode'].map(k => stats(ss,k)),
      ...['uploadMs','submitMs','uploaded'].map(k => stats(ss,s => s.frame[k])));
    const cache = bay[0].cache;
    if (cache) {
      const counters = Object.keys(cache).filter(k => Number.isFinite(cache[k]));
      table('Manifest cache (counts or bytes)', 'n', ...counters);
      for (const [key, ss] of paths) {
        if (ss.every(s => s.cache)) row(key, ss.length, ...counters.map(k => stats(ss, s => s.cache[k])));
      }
      const totals = ['solid_builds','solid_hits','mesh_misses','mesh_hits','evictions','mesh_evictions'];
      table('Cache totals', 'n', ...totals, 'Peak definitions', 'Peak meshes', 'Peak mesh bytes');
      for (const [label,ss] of [
        ['Rack incl. switch and turnaround', data.edits.slice(1,data.mixedStart)],
        ['Mixed edits + switches', data.edits.slice(data.mixedStart)],
      ]) row(label, ss.length, ...totals.map(k => ss.reduce((sum,s) => sum+s.cache[k], 0)),
        ...['entries','mesh_entries','mesh_bytes'].map(k => Math.max(...ss.map(s => s.cache[k]))));
    }
    table('Memory (MiB)', 'n', 'UI first / max / last', 'Worker first / max / last', 'Heap first / max / last');
    const rack = data.edits.slice(1, data.mixedStart);
    for (const [phase, samples] of [
      ['Rack incl. STEP', [...rack, ...data.exports].sort((a,b) => a.input-b.input)],
      ['Mixed edits + switches', data.edits.slice(data.mixedStart)], ['Selection', data.selections],
    ]) row(phase, samples.length, ...['ui','worker','heap'].map(k => {
      const v = samples.map(s => s.memory[k]/2**20);
      return [v[0], Math.max(...v), v.at(-1)].map(n => n.toFixed(2)).join(' / ');
    }));
  }
  return lines.join('\n')+'\n';
}

if (command === 'balanced') {
  assert(source && after);
  for await (const _ of run('m2.5',source,after)) { /* isolated browser */ }
} else if (command === 'summary') {
  process.stdout.write(summary(...[source,after].filter(Boolean).map(read)));
} else if (command === 'pair') {
  assert(source && after);
  const out = resolve(process.env.RESULTS || `out/pair25${smoke ? '-smoke' : ''}`);
  const runs = [run('m2', source, `${out}/m2`), run('m2.5', after, `${out}/m2.5`)];
  // AB, BA, ... over whole startup, rack and mixed cycles. Never drive two
  // actions at once. Each last warm page retains its own worker until done.
  try {
    for (let i=0;;i++) {
      const first = await runs[i%2].next();
      const second = await runs[1-i%2].next();
      assert.deepEqual(first, second);
      if (first.done) break;
    }
  } finally {
    await Promise.all(runs.map(r=>r.return()));
  }
  fs.writeFileSync(`${out}/comparison.md`, summary(read(`${out}/m2/results.json`),read(`${out}/m2.5/results.json`)));
} else {
  for await (const _ of run(command, source)) { /* standalone */ }
}
