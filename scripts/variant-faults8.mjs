// DIST=isolated/site node scripts/variant-faults8.mjs FRESH_DIR
// M8.2 · Synthetic private projects only. Keep the three replayable backups.
import assert from 'node:assert/strict';
import {backupName,checkName} from './download-names.mjs';
import {mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {chromium} from 'playwright';
import {args, diagnostics, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir && process.env.DIST, 'Usage: DIST=isolated/site node scripts/variant-faults8.mjs FRESH_DIR');
const dist = resolve(process.env.DIST);
assert.deepEqual(readdirSync(dist).sort(), ['cad', 'customizer']);
mkdirSync(dir, {recursive:true});
assert.deepEqual(readdirSync(dir), [], 'Use a fresh evidence directory');
const read = path => JSON.parse(readFileSync(path, 'utf8'));
const catalog = read('crates/cad-documents/tests/baseline7/catalog.json');
const {version, defaults} = catalog.find(s => s.id === 'enclosure');
const enclosure = {format_version:1, model:'enclosure', model_version:version, parameters:defaults};
const grid = read('examples/gridfinity-layout.json');
const saved = 'Saved locally', session = 'Session only';
const flags = [...new Set([...args, '--enable-unsafe-swiftshader', '--use-angle=swiftshader'])];
const server = await serve(dist, {'Cache-Control':'no-store'});
const errors = [], downloads = new Set(), dialogs = new Map();
const report = {dist, errors, requests:[], cases:[], saves:{}, renderers:[]};
let browser;

async function profile(task) {
  const ctx = await browser.newContext({viewport:{width:1440,height:960}, serviceWorkers:'block'});
  ctx.setDefaultTimeout(30000);
  try {
    await ctx.route('**/*', route => {
      const req = route.request(), url = new URL(req.url());
      report.requests.push(url.pathname + url.search);
      if (url.origin === server.root && req.method() === 'GET' &&
          /^\/(customizer\/|cad\/cad_worker(_bg\.wasm|\.js)$)/.test(url.pathname)) return route.continue();
      errors.push(`Unexpected request: ${req.method()} ${url}`);
      return route.abort();
    });
    await ctx.routeWebSocket('**/*', socket => {
      errors.push(`Unexpected socket: ${socket.url()}`);
      return socket.close();
    });
    ctx.on('requestfailed', r => errors.push(`${r.failure()?.errorText} ${r.url()}`));
    ctx.on('response', r => { if (!r.ok()) errors.push(`${r.status()} ${r.url()}`); });
    ctx.on('weberror', e => errors.push(String(e.error())));
    ctx.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    ctx.on('dialog', d => {
      const next = dialogs.get(d.page())?.shift();
      if (next && d.type() === next[0] && d.message().startsWith(next[1])) return d.accept(next[2]);
      errors.push(`Unexpected ${d.type()}: ${d.message()}`);
      return d.dismiss();
    });
    await ctx.addInitScript(observe);
    await ctx.addInitScript(() => Object.defineProperty(navigator, 'gpu', {value:undefined}));
    await task(ctx);
    for (const p of ctx.pages()) {
      assert.deepEqual(dialogs.get(p), []);
      assert.deepEqual(p.workers().map(w => w.url()), [server.root + '/customizer/engine-worker.js']);
      assert.deepEqual(await p.evaluate(() => probe.violations), []);
    }
    assert.deepEqual(errors, []);
  } finally {
    await ctx.close();
  }
}

const status = (p, text) => p.waitForFunction(t => document.querySelector('#save-status')?.textContent === t, text);
const revision = p => p.evaluate(() => probe.engine().revision);
const field = (p, key) => p.locator(`.parameter-form input[name="/${key}"]`);
const click = (p, name) => p.locator('#library').getByRole('button', {name, exact:true}).click();
const open = async p => { if (!await p.locator('#library').count()) await p.click('#projects'); };
const close = async p => { if (await p.locator('#library').count()) await p.click('#close-projects'); };

async function accepted(p, expected, after = 0) {
  await p.waitForFunction(after => {
    const e = probe.engine();
    return e?.can_export && e.accepted > after && e.revision === e.accepted &&
      probe.frames()[0]?.revision === e.accepted && document.querySelector('#export:enabled');
  }, after);
  const job = await p.evaluate(() => probe.engine().manifest);
  assert.deepEqual(job.configuration, expected);
  if(await p.locator('#model').count()) assert.equal(await p.inputValue('#model'), expected.model);
  else assert(await p.isVisible('#switch-document'));
  if (expected.model === 'enclosure') {
    assert.deepEqual(job.parts.map(v => v.id), ['base', 'lid']);
    for (const key of ['width', 'vent_count'])
      assert.equal(Number(await field(p, key).inputValue()), expected.parameters[key]);
  } else {
    assert.equal(job.instances.length, 5);
    assert.match(await p.innerText('#grid-editor'), /6\/6 occupied/);
  }
  assert.deepEqual(await p.evaluate(() => probe.violations), []);
}

async function page(ctx, design, restore = false) {
  const p = await ctx.newPage();
  dialogs.set(p, []);
  p.on('download', d => downloads.add(d));
  await p.goto(server.root + '/customizer/?debug' + (restore ? '' : `&model=${design.model}`));
  await status(p, restore ? saved : session);
  await accepted(p, design);
  const renderer = await diagnostics(p);
  report.renderers.push(renderer);
  assert.equal(renderer.navigatorGPU, false);
  assert.match(renderer.adapter, /SwiftShader/i);
  return p;
}

// Inspect the whole disposable profile, including recovery bytes and launcher.
async function storage(p) {
  return p.evaluate(async () => {
    const read = req => new Promise((resolve, reject) => {
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    });
    const db = await read(indexedDB.open('part-studio'));
    try {
      const tx = db.transaction(['projects', 'index']);
      const [projects, index] = await Promise.all(['projects', 'index'].map(name =>
        read(tx.objectStore(name).getAll())));
      return {projects, index};
    } finally { db.close(); }
  });
}

async function stored(p, expected, previous) {
  const snapshot = await storage(p);
  assert.equal(snapshot.projects.length, 1);
  const [record] = snapshot.projects;
  assert.deepEqual(JSON.parse(record.body), expected);
  if (previous) {
    assert.equal(record.revision, previous.projects[0].revision + 1);
    assert.equal(record.previous, previous.projects[0].body);
  } else assert.equal(record.revision, 1);
  assert.deepEqual(snapshot.index, [{id:expected.id, name:expected.name}, {last:expected.id}]);
  return snapshot;
}

async function download(p, control, filename, keep) {
  const [file] = await Promise.all([p.waitForEvent('download'), p.click(control)]);
  assert(downloads.delete(file));
  checkName(file, filename);
  assert.equal(await file.failure(), null);
  if (keep) await file.saveAs(join(dir, keep));
  return read(keep ? join(dir, keep) : await file.path());
}

async function backup(p, keep) {
  await open(p);
  const project = await download(p, '#backup', backupName, keep);
  const buttons = p.locator('#library [data-document]');
  assert.deepEqual(await buttons.evaluateAll(nodes => nodes.map(n => n.dataset.document)),
    project.documents.map(d => d.id));
  assert.equal(await p.locator('[data-document][aria-pressed=true]').getAttribute('data-document'), project.active);
  return project;
}

async function create(p, design, name) {
  await open(p);
  const before = await revision(p);
  await click(p, 'New local project');
  await p.fill('#project-name',name);
  await p.getByLabel('First document').fill('Original');
  await click(p,'Save locally');
  await status(p, saved);
  await accepted(p, design, before);
  const project = await backup(p);
  assert.deepEqual(project, {project_version:1, id:project.id, name, active:project.active,
    documents:[{id:project.active, name:'Original', revision:1, design, trashed:false, origin:null}]});
  return {project, snapshot:await stored(p, project)};
}

async function edit(p, project, key, value, state) {
  await close(p);
  const next = structuredClone(project), doc = next.documents[1];
  assert.equal(doc.id, next.active);
  doc.design.parameters[key] = value;
  doc.revision++;
  const before = await revision(p);
  await field(p, key).fill(String(value));
  await field(p, key).press('Tab');
  await accepted(p, doc.design, before);
  await status(p, state);
  return next;
}

async function named(ctx) {
  const p = await page(ctx, enclosure);
  const first = await create(p, enclosure, 'Enclosures');
  const before = await revision(p);
  dialogs.get(p).push(['prompt','Variant name','Eight vents']);
  await click(p, 'Duplicate document');
  await accepted(p, enclosure, before);
  await status(p, saved);
  const pair = await backup(p);
  const source = first.project.documents[0];
  assert.notEqual(pair.active, source.id);
  assert.deepEqual(pair, {...first.project, active:pair.active, documents:[source,
    {...source, id:pair.active, name:'Eight vents', origin:{kind:'variant', source:source.id, revision:1}}]});
  const duplicated = await stored(p, pair, first.snapshot);
  const project = await edit(p, pair, 'vent_count', 8, saved);
  assert.deepEqual(await backup(p), project);
  return {p, project, snapshot:await stored(p, project, duplicated)};
}

async function verifyReload(p, project, snapshot) {
  assert.equal(new URL(p.url()).searchParams.has('model'), false);
  assert.deepEqual(await p.evaluate(() => probe.violations), []);
  await p.reload();
  await status(p, saved);
  await accepted(p, project.documents[1].design);
  assert.deepEqual(await backup(p), project);
  assert.deepEqual(await storage(p), snapshot);
}

async function rescue(ctx, fault) {
  const {p, project, snapshot} = await named(ctx);
  let durable = project, committed = snapshot;
  if (fault === 'conflict') {
    const other = await page(ctx, project.documents[1].design, true);
    assert.deepEqual(await backup(other), project);
    durable = await edit(other, project, 'width', 105, saved);
    committed = await stored(other, durable, snapshot);
    await p.bringToFront();
  } else {
    await p.evaluate(() => {
      const put = IDBObjectStore.prototype.put;
      window.quota = true;
      IDBObjectStore.prototype.put = function(...args) {
        if (window.quota && this.name === 'projects') throw new DOMException('Injected', 'QuotaExceededError');
        return put.apply(this, args);
      };
    });
  }
  const failure = fault === 'quota' ? 'Quota exceeded · unsaved' : 'Conflict · unsaved';
  await p.evaluate(() => {
    const status = document.querySelector('#save-status');
    window.states = [];
    new MutationObserver(() => states.push(status.textContent))
      .observe(status, {childList:true, characterData:true, subtree:true});
  });
  const pending = await edit(p, project, 'width', 112, failure);
  assert.deepEqual(await storage(p), committed);
  const file = `${fault}.json`;
  assert.deepEqual(await backup(p, file), pending);
  // Backup may retry the write. Keep the fault active until that attempt settles.
  await status(p, failure);
  assert.deepEqual(await storage(p), committed);
  const states = await p.evaluate(() => window.states);
  report.saves[fault] = {states, pending:pending.documents[1].design.parameters.width,
    durable:durable.documents[1].design.parameters.width};
  assert(states.includes(failure) && !states.includes(saved), JSON.stringify(states));
  await p.evaluate(() => { window.quota = false; });
  const before = await revision(p);
  dialogs.get(p).push(['confirm','Discard unsaved project changes?']);
  await click(p, 'Reload saved');
  await status(p, saved);
  await accepted(p, durable.documents[1].design, before);
  assert.deepEqual(await backup(p), durable);
  assert.deepEqual(await storage(p), committed);
  await verifyReload(p, durable, committed);

  // A rescue must also work without the original profile or a local write.
  await profile(async fresh => {
    const copy = await page(fresh, enclosure);
    await open(copy);
    const start = await revision(copy);
    await copy.getByLabel('Open in session', {exact:true}).setInputFiles(join(dir, file));
    await accepted(copy, pending.documents[1].design, start);
    await status(copy, session);
    const reopened = await backup(copy);
    assert.notEqual(reopened.id, pending.id);
    assert.deepEqual(reopened, {...pending, id:reopened.id});
    assert.deepEqual(await storage(copy), {projects:[], index:[]});
  });
}

const file = (name, value) => ({name, mimeType:'application/json', buffer:Buffer.from(JSON.stringify(value))});

async function abortedFirstSave(ctx) {
  const p = await page(ctx, enclosure);
  const before = await revision(p);
  await p.click('#configuration-save summary');
  await p.evaluate(() => {
    const put = IDBObjectStore.prototype.put;
    window.aborted = 0;
    IDBObjectStore.prototype.put = function(...args) {
      const request = put.apply(this, args);
      if (this.name === 'index' && args[1] === 'last') {
        request.addEventListener('success', () => {
          window.aborted++;
          this.transaction.abort();
        });
      }
      return request;
    };
    window.states = [];
    const status = document.querySelector('#save-status');
    new MutationObserver(() => states.push(status.textContent))
      .observe(status, {childList:true, characterData:true, subtree:true});
  });
  await p.click('#configuration-local');
  await p.fill('#project-name','Interrupted');
  await p.getByLabel('First document').fill('Original');
  await click(p,'Save locally');
  const failure = 'Storage unavailable · unsaved';
  await status(p, failure);
  await accepted(p, enclosure, before);
  assert.deepEqual(await storage(p), {projects:[], index:[]});
  const rescue = await backup(p, 'aborted.json');
  await status(p, failure);
  assert.equal(rescue.documents.length, 1);
  assert.deepEqual(rescue.documents[0].design, enclosure);
  assert.deepEqual(await storage(p), {projects:[], index:[]});
  const state = await p.evaluate(() => ({aborted, states}));
  assert.equal(state.aborted, 2);
  assert(state.states.includes(failure) && !state.states.includes(saved));
  report.saves.abort = state;
}

async function missing(ctx) {
  const {p, project, snapshot} = await named(ctx);
  const current = project.documents[1].design;
  const model = 'missing-enclosure-generator';
  const absent = {...current, model};
  // Keep the active design valid and give the missing generator an independent
  // inactive document so the only rejection reason is the unknown model.
  const mixed = structuredClone(project);
  mixed.documents.push({...mixed.documents[0], id:'f'.repeat(32), name:'Unavailable', design:absent});
  const before = await revision(p);
  const traffic = await p.evaluate(() => probe.traffic);
  for (const isProject of [false, true]) {
    if (isProject) await open(p); else await close(p);
    const input = isProject ? p.getByLabel('Import project', {exact:true}) : p.locator('#import');
    const original = isProject ? file('missing.cadproject.json', mixed) : file('missing.json', absent);
    // Both pickers clear their value on change. Retain the actual selected File.
    await input.evaluate(el => el.addEventListener('change', () => { window.original = el.files[0]; },
      {capture:true, once:true}));
    await input.setInputFiles(original);
    const notice = isProject ? p.locator('#library [role=status]') : p.locator('.workspace-error [role=alert]');
    const message = isProject ? '/documents/2/design/model: model.unknown' : `/model: Unknown model: ${model}`;
    await notice.filter({hasText:message}).waitFor();
    if (isProject) assert.match(await p.innerText('#project-recovery'), /Keep the original project/);
    else assert.match(await notice.innerText(), /\(v1\)\. Keep the original JSON/);
    assert.deepEqual(await p.evaluate(async () => [window.original.name, await window.original.text()]),
      [original.name, original.buffer.toString()]);
    await status(p, saved);
    await accepted(p, current);
    assert.equal(await revision(p), before);
    assert.deepEqual(await p.evaluate(() => probe.traffic), traffic);
    assert.deepEqual(await backup(p), project);
    await close(p);
    assert.deepEqual(await download(p, '#save', 'Eight-vents---r2.json'), current);
    assert.deepEqual(await storage(p), snapshot);
  }
  await verifyReload(p, project, snapshot);
}

async function compareGrid(ctx) {
  const p = await page(ctx, grid);
  const first = await create(p, grid, 'Drawer');
  await close(p);
  const changed = structuredClone(grid), bins = changed.parameters.bins;
  assert.deepEqual(bins.map(b => b.id), ['a','b','c','d']);
  [bins[0], bins[3]] = [bins[3], bins[0]];
  bins[0].bin.height = 5;
  const before = await revision(p);
  await p.setInputFiles('#import', file('reordered.json', changed));
  await accepted(p, changed, before);
  await status(p, saved);
  const project = await backup(p, 'grid.json');
  assert.notEqual(project.active, first.project.active);
  assert.deepEqual(project, {...first.project, active:project.active, documents:[first.project.documents[0],
    {id:project.active, name:project.documents[1].name, revision:1, design:changed, trashed:false, origin:null}]});
  const snapshot = await stored(p, project, first.snapshot);
  await verifyReload(p, project, snapshot);
  await p.click(`[data-compare="${first.project.active}"]`);
  await p.locator('#comparison').waitFor();
  const lines = await p.locator('#comparison p').allInnerTexts();
  report.comparison = lines;
  assert.deepEqual(lines.slice(1).map(s => s.trim()), [
    'bin order › 0: "a" → "d"',
    'bin order › 3: "d" → "a"',
    'bins › d › bin › height: 3 → 5 U',
  ]);
  assert.deepEqual(await backup(p), project);
  assert.deepEqual(await storage(p), snapshot);
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args:flags, headless:process.env.HEADED !== '1'});
  report.chromium = browser.version();
  for (const [name, task] of [['quota', ctx => rescue(ctx, 'quota')],
      ['conflict', ctx => rescue(ctx, 'conflict')], ['abort', abortedFirstSave],
      ['missing', missing], ['grid', compareGrid]]) {
    await profile(task);
    report.cases.push(name);
    console.log('PASS', name);
  }
  assert.deepEqual([...downloads].map(d => d.suggestedFilename()), []);
  assert.deepEqual(errors, []);
} finally {
  await browser?.close();
  server.close();
  writeFileSync(join(dir, 'faults8.json'), JSON.stringify(report, null, 2)+'\n', {flag:'wx'});
  if (errors.length) console.error(errors);
}
