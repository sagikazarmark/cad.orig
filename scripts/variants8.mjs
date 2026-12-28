// DIST=isolated/site node scripts/variants8.mjs FRESH_DIR
// M8.2: carry a real configuration download between profiles. Keep the final
// design files and private backup as downloaded for independent CLI replay.
import assert from 'node:assert/strict';
import {backupName} from './download-names.mjs';
import {mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {chromium} from 'playwright';
import {args, diagnostics, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir && process.env.DIST, 'Usage: DIST=isolated/site node scripts/variants8.mjs FRESH_DIR');
const dist = resolve(process.env.DIST);
assert.deepEqual(readdirSync(dist).sort(), ['cad', 'customizer']);
mkdirSync(dir, {recursive:true});
assert.deepEqual(readdirSync(dir), [], 'Use a fresh evidence directory');
const fixture = 'crates/cad-documents/tests/baseline7/catalog.json';
const catalog = JSON.parse(readFileSync(fixture, 'utf8'));
const enclosure = catalog.find(s => s.id === 'enclosure');
const design = (spec, patch = {}) => ({format_version:1, model:spec.id, model_version:spec.version,
  parameters:{...spec.defaults, ...patch}});
const standard = design(enclosure);
const wider = design(enclosure, {width:112});
const wide = design(enclosure, {width:112, vent_count:12});
const {width, depth, height, vent_count} = standard.parameters;
assert.deepEqual([enclosure.version, width, depth, height, vent_count], [1, 96, 64, 32, 9]);
const projectName = 'Enclosure studies';
const route = '/customizer/?debug&model=';
const desktop = {width:1440, height:960}, narrow = {width:390, height:844};
const field = key => `.parameter-form input[name="/${key}"]`;
const flags = [...new Set([...args, '--enable-unsafe-swiftshader', '--use-angle=swiftshader'])];
const report = {dist, fixture, args:flags, cases:[]};
const server = await serve(dist, {'Cache-Control':'no-store'});

async function guard(p, row) {
  const ctx = p.context(), errors = row.errors;
  await ctx.route('**/*', route => {
    const req = route.request(), url = new URL(req.url());
    row.requests.push(url.pathname + url.search);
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
  p.on('download', d => row.downloads.push(d.suggestedFilename()));
  p.on('dialog', d => {
    const [type, message, value] = row.answers.shift() || [];
    row.dialogs.push(d.message());
    if (d.type() === type && (type === 'prompt' ? d.message() === message : d.message().startsWith(message)))
      return value === null ? d.dismiss() : d.accept(value);
    errors.push(`Unexpected ${d.type()}: ${d.message()}`);
    return d.dismiss();
  });
  await p.addInitScript(observe);
  await p.addInitScript(() => {
    Object.defineProperty(navigator, 'gpu', {value:undefined});
    // Let the browser commit normally. Only delay delivery to the real
    // project writer; reads (including startup restore) remain untouched.
    const complete = Object.getOwnPropertyDescriptor(IDBTransaction.prototype, 'oncomplete');
    Object.defineProperty(IDBTransaction.prototype, 'oncomplete', {...complete, set(fn) {
      if (!window.holdWrite || this.mode !== 'readwrite' || !this.objectStoreNames.contains('projects'))
        return complete.set.call(this, fn);
      window.holdWrite = false;
      return complete.set.call(this, event => {
        window.releaseWrite = () => {
          window.releaseWrite = null;
          fn.call(this, event);
        };
      });
    }});
  });
}

async function shot(p, row, name, selector) {
  if (selector) await p.locator(selector).evaluate(el => el.scrollIntoView({block:'center'}));
  await p.evaluate(() => probe.settle());
  const viewport = p.viewportSize(), screen = `${name}.png`;
  const widths = await p.locator('html, #configuration-save, #library, #comparison').evaluateAll(nodes =>
    nodes.map(el => [el.id || 'page', el.scrollWidth, el.clientWidth]));
  await p.screenshot({path:join(dir, screen)});
  row.screens.push({screen, viewport, widths});
  assert.equal(await p.evaluate(() => innerWidth), viewport.width);
  for (const [id, width, available] of widths) assert(width <= available, `${id}: ${width} > ${available}px`);
}

async function accepted(p, row, label, expected, local = false) {
  const after = row.jobs.at(-1)?.revision || 0;
  await p.waitForFunction(({after, status}) => {
    const e = probe.engine();
    return e?.can_export && e.accepted > after && e.accepted === e.revision &&
      probe.frames()[0]?.revision === e.accepted && document.querySelector('#export:enabled') &&
      document.querySelector('#save-status')?.textContent === status;
  }, {after, status:local ? 'Saved locally' : 'Session only'});
  const {revision, configuration, parts} = await p.evaluate(() => probe.engine().manifest);
  row.jobs.push({label, revision, configuration});
  assert.deepEqual(configuration, expected, label);
  if (await p.locator('#model').count()) assert.equal(await p.inputValue('#model'), expected.model);
  else assert(await p.isVisible('#switch-document'));
  assert.equal(await p.locator('main.modeling, #new-part, #find-operation, #edit-component, #part-apply').count(), 0);
  assert.deepEqual(await p.locator('[role=alert]').allTextContents(), []);
  if (expected.model !== 'enclosure') return;
  assert.deepEqual(parts.map(part => part.id), ['base', 'lid']);
  for (const key of ['width', 'depth', 'height', ...(expected.parameters.ventilation ? ['vent_count'] : [])])
    assert.equal(Number(await p.inputValue(field(key))), expected.parameters[key], key);
  const options = await p.getByRole('combobox', {name:'Preset', exact:true})
    .evaluate(el => [...el.options].filter(o => o.value).map(o => o.label));
  assert.deepEqual(options, enclosure.presets.map(([label]) => label));
}

async function finishVisit(p, row) {
  const renderer = await diagnostics(p);
  assert.equal(renderer.navigatorGPU, false);
  assert.match(renderer.backend, /WebGL2/i);
  assert.match(renderer.adapter, /SwiftShader/i);
  assert.deepEqual(p.workers().map(w => w.url()), [server.root + '/customizer/engine-worker.js']);
  const {violations, builds} = await p.evaluate(() => ({
    violations:probe.violations, builds:probe.traffic.filter(t => t.kind === 'build').map(t => t.revision),
  }));
  row.visits.push({route:p.url().slice(server.root.length), renderer, builds, jobs:row.jobs});
  for (const job of row.jobs) assert(builds.includes(job.revision), job.label);
  row.jobs = [];
  assert.deepEqual(violations, []);
  assert.deepEqual(row.errors, []);
  assert.deepEqual(row.answers, []);
  assert.deepEqual(row.downloads, row.files.map(f => f.suggested));
}

async function download(p, row, selector, name) {
  const [file] = await Promise.all([p.waitForEvent('download'), p.click(selector)]);
  const suggested = file.suggestedFilename();
  if(selector==='#backup') assert.match(suggested,backupName);
  else assert.equal(suggested,{'session.json':'enclosure.json','standard.json':'Standard---r1.json','wide.json':'Wide---r3.json'}[name]);
  const path = join(dir, name);
  await file.saveAs(path);
  row.files.push({name, suggested});
  return JSON.parse(readFileSync(path, 'utf8'));
}

async function configuration(p) {
  const details = p.locator('details#configuration-save');
  const summary = details.locator('summary');
  assert.equal((await summary.innerText()).trim(), 'Save configuration');
  if (!await details.evaluate(el => el.open)) await summary.click();
  await p.locator('#configuration-requires').waitFor();
  assert.match(await p.innerText('#configuration-requires'), /\benclosure v1\b/);
  assert.match(await details.innerText(), /settings only.*no printable parts or reusable template/i);
  assert.match(await p.innerText('#configuration-download'), /JSON/i);
  await p.locator('#configuration-download:enabled').waitFor();
}

async function saveDesign(p, row, name, expected) {
  await configuration(p);
  assert.deepEqual(await download(p, row, '#configuration-download', name), expected);
}

async function write(p, row, label, action) {
  await p.evaluate(() => {
    window.holdWrite = true;
    const status = () => document.querySelector('#save-status')?.textContent;
    const states = [status()];
    const observer = new MutationObserver(() => {
      if (states.at(-1) !== status()) states.push(status());
    });
    observer.observe(document, {subtree:true, childList:true, characterData:true});
    window.beforeRelease = () => {
      observer.disconnect();
      return states;
    };
  });
  await action();
  await p.waitForFunction(() => !!window.releaseWrite);
  await p.evaluate(() => probe.settle());
  const held = await p.textContent('#save-status');
  assert.equal(held, 'Saving…', label);
  assert.equal(await p.locator('#save-variant:enabled').count(), 0);
  assert.deepEqual(row.answers, []);
  if (!row.writes.length) await shot(p, row, `${row.name}-saving`);
  const states = await p.evaluate(() => window.beforeRelease());
  assert.equal(states[0], row.writes.length ? 'Saved locally' : 'Session only');
  assert.equal(states.at(-1), held);
  assert(!states.slice(1).includes('Saved locally'), `Premature save confirmation: ${label}`);
  await p.evaluate(() => window.releaseWrite());
  await p.waitForFunction(() => document.querySelector('#save-status')?.textContent === 'Saved locally');
  row.writes.push({label, states, released:await p.textContent('#save-status')});
}

async function projects(p, open) {
  if (await p.isVisible('#library') !== open) await p.click(open ? '#projects' : '#close-projects');
  await p.locator('#library').waitFor({state:open ? 'visible' : 'hidden'});
}

async function documents(p, row, expected, active) {
  await projects(p, true);
  const docs = await p.locator('#library [data-document]').evaluateAll(nodes => nodes.map(n => ({
    id:n.dataset.document, title:n.innerText.trim(), active:n.getAttribute('aria-pressed'),
    requires:n.parentElement.querySelector(`[data-requires="${n.dataset.document}"]`)?.innerText.trim(),
  })));
  row.documents.push(docs);
  assert.equal(docs.length, expected.length);
  for (const [i, doc] of docs.entries()) {
    const [name, revision] = expected[i];
    assert.match(doc.id, /^[0-9a-f]{32}$/);
    row.ids[name] ??= doc.id;
    assert.equal(doc.id, row.ids[name]);
    assert.equal(doc.title, `${name} · ${doc.id.slice(-6)} · r${revision}`);
    assert.equal(doc.active, String(name === active));
    assert.match(doc.requires, /^(?:Requires )?enclosure v1$/);
    assert(await p.isVisible(`[data-requires="${doc.id}"]`));
  }
  assert.equal(new Set(docs.map(d => d.id)).size, docs.length);
}

async function compare(p, row, name) {
  await p.click(`[data-compare="${row.ids.Standard}"]`);
  await p.locator('#comparison:focus').waitFor();
  const lines = (await p.locator('#comparison p').allInnerTexts()).map(s => s.trim());
  row.comparisons.push(lines);
  assert.equal(lines.length, 3);
  assert.equal(lines[0], 'Standard → Wide · 2 parameter differences. Geometry unchecked.');
  assert.equal(lines[1], 'vent count: 9 → 12');
  assert.match(lines[2], /^width: 96(?:\.0)? → 112(?:\.0)? mm$/);
  assert.match(await p.innerText('#library'), /Historical Variant · source r1 at creation\. Independent\./);
  await shot(p, row, name);
  assert(await p.locator('#comparison').evaluate(el => {
    const r = el.getBoundingClientRect(), panel = el.closest('#library').getBoundingClientRect();
    return r.top >= panel.top && r.bottom <= panel.bottom && r.bottom <= innerHeight;
  }));
}

async function session(p, row) {
  await accepted(p, row, 'Defaults', standard);
  await configuration(p);
  await p.locator('#configuration-local:enabled').waitFor();
  await shot(p, row, 'session', '#configuration-save');
  await saveDesign(p, row, 'session.json', standard);
  assert.equal(await p.textContent('#save-status'), 'Session only');
}

async function sessionCopy(p, row) {
  await accepted(p, row, 'New profile', standard);
  await configuration(p);
  const empty = () => p.evaluate(async () => {
    const read = req => new Promise((resolve, reject) => {
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    });
    const db = await read(indexedDB.open('part-studio'));
    try {
      const tx = db.transaction(['projects','index']);
      return await Promise.all(['projects','index'].map(name => read(tx.objectStore(name).count())));
    } finally { db.close(); }
  });
  await p.click('#configuration-local');
  await p.waitForSelector('#project-name:focus');
  await p.locator('#library').getByRole('button',{name:'Cancel',exact:true}).click();
  assert.deepEqual(row.answers, []);
  assert.equal(await p.locator('#switch-document').count(), 0);
  assert.deepEqual(await empty(), [0,0]);
  await projects(p, true);
  await p.getByRole('button', {name:'New session', exact:true}).click();
  await p.fill('#project-name',projectName);
  await p.getByLabel('First document').fill('Standard');
  await p.getByRole('button',{name:'Create session',exact:true}).click();
  await accepted(p, row, 'Session project', standard);
  await projects(p, false);
  await configuration(p);
  row.answers.push(['prompt','Variant name',null]);
  await p.click('#save-variant');
  await documents(p, row, [['Standard',1]], 'Standard');
  await projects(p, false);
  row.answers.push(['prompt','Variant name','Copy']);
  await p.click('#save-variant');
  await accepted(p, row, 'Session variant', standard);
  await documents(p, row, [['Standard',1],['Copy',1]], 'Copy');
  const before = await download(p, row, '#backup', 'before-local.json');
  await projects(p, false);
  await configuration(p);
  row.answers.push(['confirm','Save locally',null]);
  await p.click('#configuration-local');
  assert.deepEqual(await empty(), [0,0]);
  assert.equal(await p.textContent('#save-status'), 'Session only');
  row.answers.push(['confirm','Save locally']);
  await write(p, row, 'Save session as a local copy', () => p.click('#configuration-local'));
  await accepted(p, row, 'Local copy', standard, true);
  await documents(p, row, [['Standard',1],['Copy',1]], 'Copy');
  const saved = await download(p, row, '#backup', 'after-local.json');
  assert.notEqual(saved.id, before.id);
  assert.deepEqual(saved, {...before, id:saved.id});
  assert.deepEqual(await empty(), [1,2]);
}

async function variants(p, row) {
  await accepted(p, row, 'Fresh profile', design(catalog.find(s => s.id === 'washer')));
  await p.setInputFiles('#import', join(dir, 'session.json'));
  await accepted(p, row, 'Reopened session.json', standard);
  await configuration(p);
  await p.click('#configuration-local');
  await p.fill('#project-name',projectName);
  await p.getByLabel('First document').fill('Standard');
  await write(p, row, 'New local project', () => p.getByRole('button',{name:'Save locally',exact:true}).click());
  await accepted(p, row, 'Standard', standard, true);
  await documents(p, row, [['Standard', 1]], 'Standard');
  await projects(p, false);
  await configuration(p);
  row.answers.push(['prompt', 'Variant name', 'Wide']);
  await write(p, row, 'Derive Wide', () => p.click('#save-variant'));
  await accepted(p, row, 'Independent copy', standard, true);
  await documents(p, row, [['Standard', 1], ['Wide', 1]], 'Wide');
  for (const [key, next, revision] of [['width', wider, 2], ['vent_count', wide, 3]]) {
    await projects(p, false);
    const input = p.locator(field(key));
    await write(p, row, `Edit /${key}`, async () => {
      await input.fill(String(next.parameters[key]));
      await input.press('Tab');
    });
    await accepted(p, row, `Wide r${revision}`, next, true);
    await documents(p, row, [['Standard', 1], ['Wide', revision]], 'Wide');
  }
  await compare(p, row, 'compare');
  const order = [['Wide', 3], ['Standard', 1]];
  await write(p, row, 'Move first', () => p.getByRole('button', {name:'Move first', exact:true}).click());
  await documents(p, row, order, 'Wide');
  await write(p, row, 'Open source', () => p.click('#open-source'));
  await accepted(p, row, 'Source unchanged', standard, true);
  await documents(p, row, order, 'Standard');
  await projects(p, false);
  await finishVisit(p, row);

  // Restore each active document on startup, preserving identity and order.
  await p.setViewportSize(narrow);
  await p.reload();
  await accepted(p, row, 'Restored Standard', standard, true);
  await configuration(p);
  await shot(p, row, 'standard-narrow', '#configuration-save');
  await saveDesign(p, row, 'standard.json', standard);
  await documents(p, row, order, 'Standard');
  await write(p, row, 'Switch to Wide', () => p.click(`[data-document="${row.ids.Wide}"]`));
  await accepted(p, row, 'Switched to Wide', wide, true);
  await documents(p, row, order, 'Wide');
  await compare(p, row, 'compare-narrow');
  await projects(p, false);
  await finishVisit(p, row);

  await p.setViewportSize(desktop);
  await p.reload();
  await accepted(p, row, 'Restored Wide', wide, true);
  await saveDesign(p, row, 'wide.json', wide);
  await documents(p, row, order, 'Wide');
  const backup = await download(p, row, '#backup', 'project.json');
  const {Standard, Wide} = row.ids;
  assert.match(backup.id, /^[0-9a-f]{32}$/);
  assert.deepEqual(backup, {project_version:1, id:backup.id, name:projectName, active:Wide, documents:[
    {id:Wide, name:'Wide', revision:3, design:wide, trashed:false,
      origin:{kind:'variant', source:Standard, revision:1}},
    {id:Standard, name:'Standard', revision:1, design:standard, trashed:false, origin:null},
  ]});
  await projects(p, false);
  await finishVisit(p, row);

  // A direct link in this same profile bypasses restore. Exercise the actual
  // shipped values without applying any preset to either saved document.
  await p.goto(server.root + route + 'enclosure');
  await accepted(p, row, 'Shipped defaults', standard);
  for (const [label, patch] of enclosure.presets) {
    await p.getByRole('combobox', {name:'Preset', exact:true}).selectOption({label});
    await accepted(p, row, label, design(enclosure, patch));
  }
  await p.locator('.parameter-form').getByRole('button', {name:'Reset dimensions', exact:true}).click();
  await accepted(p, row, 'Reset to shipped defaults', standard);
}

let browser;
async function run(name, model, task) {
  const row = {name, visits:[], jobs:[], screens:[], requests:[], dialogs:[], answers:[], downloads:[],
    files:[], writes:[], documents:[], ids:{}, comparisons:[], errors:[]};
  report.cases.push(row);
  const ctx = await browser.newContext({viewport:desktop, serviceWorkers:'block'});
  const p = await ctx.newPage();
  p.setDefaultTimeout(30000);
  try {
    await guard(p, row);
    await p.goto(server.root + route + model);
    await task(p, row);
    await finishVisit(p, row);
    for (const path of ['/customizer/engine-worker.js', '/cad/cad_worker.js', '/cad/cad_worker_bg.wasm'])
      assert.equal(row.requests.filter(r => r === path).length, row.visits.length, path);
    console.log('PASS', name, row.visits.flatMap(v => v.jobs.map(j => j.label)).join(' → '));
  } catch (e) {
    row.failure = e.stack;
    row.last = await p.locator('#save-status, #library, [role=alert], :focus').allTextContents().catch(() => []);
    await p.screenshot({path:join(dir, `${name}-failure.png`)}).catch(() => {});
    console.error('FAIL', name, row.last, row.errors);
    throw e;
  } finally {
    await ctx.close();
  }
  assert.deepEqual(row.errors, []);
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args:flags, headless:process.env.HEADED !== '1'});
  report.chromium = browser.version();
  await run('session', 'enclosure', session);
  await run('variants', 'washer', variants);
  await run('session-copy', 'enclosure', sessionCopy);
} finally {
  await browser?.close();
  server.close();
  writeFileSync(join(dir, 'variants8.json'), JSON.stringify(report, null, 2)+'\n', {flag:'wx'});
}
