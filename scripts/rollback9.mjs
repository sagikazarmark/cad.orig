// DIST=current/site PRE_DIST=preserved/site node scripts/rollback9.mjs FRESH_DIR
// Each reader gets its own origin and fresh, non-persistent Chromium contexts.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';

const dir = process.argv[2];
const {DIST, PRE_DIST} = process.env;
assert(dir && DIST && PRE_DIST, 'Usage: DIST=current/site PRE_DIST=preserved/site node scripts/rollback9.mjs FRESH_DIR');
assert.notEqual(realpathSync(DIST), realpathSync(PRE_DIST), 'Supply separate builds');
mkdirSync(dir, {recursive:true});
assert.deepEqual(readdirSync(dir), [], 'Use a fresh evidence directory');

// Both readers understand the box operation. Only the solid version changes.
const cube = {format_version:1, model:'solid-part', model_version:2, parameters:{
  parameters:[{id:'size', symbol:'size', label:'Side', expr:{literal:{value:17, unit:'mm'}}}],
  history:[{id:'block', label:'Control cube', suppressed:false,
    op:{box:{width:'size', depth:'size', height:'size'}}}],
  root:{id:'block', role:'solid'},
}};
const washer = {format_version:1, model:'washer', model_version:1,
  parameters:{outside_diameter:12, bore:5.4, thickness:2}};
const id = n => String(n).repeat(32);
const digest = text => createHash('sha256').update(text).digest('hex');
function fixture(version) {
  const design = {...cube, model_version:version};
  const project = {project_version:1, id:id(version), name:`Mixed ${version}`, active:id(4),
    documents:[washer, design].map((design, i) => ({
      id:id(i+3), name:design.model, revision:3+i, design, trashed:false, origin:null,
    }))};
  // The previous save has a supported active washer, and the same solid inactive.
  const previous = {...project, active:id(3)};
  const record = {revision:8, body:JSON.stringify(project), previous:JSON.stringify(previous)};
  return {version, design, project, previous, record};
}
const old = fixture(1), current = fixture(2);
const report = {pass:false, fixtureSha256:[old, current].map(({version, design, record}) => ({
  version, design:digest(JSON.stringify(design)), body:digest(record.body), previous:digest(record.previous),
})), cases:[]};

// Seed before any application code runs. Compare every key and value, including
// the original strings (whitespace and all), revision, names and launcher.
async function storage(p, seed = null) {
  return p.evaluate(async seed => {
    const read = req => new Promise((resolve, reject) => {
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    });
    const open = indexedDB.open('part-studio', 1);
    if (seed) open.onupgradeneeded = () => {
      for (const name of Object.keys(seed)) open.result.createObjectStore(name);
    };
    const db = await read(open);
    try {
      const names = [...db.objectStoreNames];
      const tx = db.transaction(names, seed ? 'readwrite' : 'readonly');
      const done = new Promise((resolve, reject) => {
        tx.oncomplete = resolve;
        tx.onabort = () => reject(tx.error);
      });
      const entries = await Promise.all(names.map(async name => {
        const store = tx.objectStore(name);
        if (seed) for (const [key, value] of seed[name]) store.add(value, key);
        const [keys, values] = await Promise.all([read(store.getAllKeys()), read(store.getAll())]);
        return [name, keys.map((key, i) => [key, values[i]])];
      }));
      await done;
      return Object.fromEntries(entries);
    } finally { db.close(); }
  }, seed);
}

const saved = 'Saved locally', session = 'Session only';
const failure = '/documents/1/design/model_version: model.version';
const restoreFailure = failure + '. Try Previous save or import a backup.';
const picker = (p, label) => p.getByLabel(label, {exact:true});
const local = (p, {project}) => p.getByRole('button',
  {name:`Open ${project.name} · ${project.id.slice(-6)}`, exact:true});
async function previous(p, source) {
  const row = p.locator('#library div').filter({has:local(p, source)}).last();
  await row.getByRole('button', {name:'Previous save', exact:true}).click();
}
async function select(input, bytes, name = 'mixed.cadproject.json') {
  // Both pickers clear their value on change. Retain the selected File itself.
  await input.evaluate(el => el.addEventListener('change', () => {
    window.selected = el.files[0];
  }, {capture:true, once:true}));
  await input.setInputFiles({name, mimeType:'application/json', buffer:Buffer.from(bytes)});
  assert.equal(await input.page().evaluate(() => window.selected.text()), bytes);
}
async function download(p, selector) {
  const [file] = await Promise.all([p.waitForEvent('download'), p.click(selector)]);
  return JSON.parse(readFileSync(await file.path(), 'utf8'));
}
async function accepted(p, design, status) {
  await p.waitForFunction(([design, status]) => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || 'null');
    const active = e?.manifest?.configuration;
    return document.querySelector('#save-status')?.textContent === status &&
      e?.can_export && e.accepted === e.revision && active?.model === design.model &&
      (design.model !== 'solid-part' || active.parameters.parameters[0].expr.literal.value ===
        design.parameters.parameters[0].expr.literal.value) &&
      document.querySelector('#export:enabled');
  }, [design, status]);
  const e = await p.locator('main').evaluate(el => JSON.parse(el.dataset.engine));
  assert.deepEqual(e.manifest.configuration, design);
  return e.accepted;
}
async function rejected(p, message) {
  await p.locator('#library').getByText(message, {exact:true}).waitFor();
  assert.match(await p.innerText('#project-recovery'), /Keep the original project.*reopen/);
}
async function copy(p, project) {
  await p.locator(`[data-document="${project.active}"][aria-pressed=true]`).waitFor();
  const backup = await download(p, '#backup');
  assert.notEqual(backup.id, project.id);
  assert.deepEqual(backup, {...project, id:backup.id});
}

async function exercise(browser, root, app, supported, other, last) {
  const row = {app, reader:supported.version, last:last.version, checks:[], errors:[]};
  report.cases.push(row);
  const p = await browser.newPage({viewport:{width:1440, height:960}, serviceWorkers:'block'});
  const url = `${root}/${app}/?debug`;
  const seed = {
    projects:[old, current].map(f => [f.project.id, f.record]),
    index:[old, current].map(({project:{id, name}}) => [id, {id, name}]).concat([['last', {last:last.project.id}]]),
  };
  let expectPrevious = false;
  const unchanged = async action => {
    assert.deepEqual(await storage(p), seed, `IndexedDB changed: ${action}`);
    assert.deepEqual(row.errors, []);
    assert(!expectPrevious, 'Missing previous save confirmation');
    row.checks.push(action);
  };
  try {
    p.setDefaultTimeout(30000);
    p.on('pageerror', e => row.errors.push(String(e)));
    p.on('console', m => { if (m.type() === 'error') row.errors.push(m.text()); });
    p.on('dialog', d => {
      if (expectPrevious && d.type() === 'confirm' && d.message().startsWith('Open the previous saved project')) {
        expectPrevious = false;
        return d.accept();
      }
      row.errors.push(`Unexpected ${d.type()}: ${d.message()}`);
      return d.dismiss();
    });
    await p.addInitScript(() => Object.defineProperty(navigator, 'gpu', {value:undefined}));
    await p.route(`${root}/seed`, r => r.fulfill({
      contentType:'text/html', body:'<!doctype html><link rel="icon" href="data:,">',
    }), {times:1});
    await p.goto(`${root}/seed`);
    await p.unrouteAll();
    assert.deepEqual(await storage(p, seed), seed);
    await p.goto(url);
    if (last === other) {
      await rejected(p, restoreFailure);
      assert.equal(await p.textContent('#save-status'), session);
      assert.equal(await p.locator('#backup, [data-document], #project-shortcut').count(), 0);
      await unchanged('refused startup restore');

      // Reopen the very same design and backup bytes refused by the other build.
      await p.goto(url + '&model=washer');
      await accepted(p, washer, session);
      await select(p.locator('#import'), JSON.stringify(supported.design), 'cube.json');
      await accepted(p, supported.design, session);
      assert.deepEqual(await download(p, '#save'), supported.design);
      await unchanged('opened design copy');
      await p.click('#projects');
      await select(picker(p, 'Open in session'), supported.record.body);
      await copy(p, supported.project);
      await accepted(p, supported.design, session);
      await unchanged('opened backup in session');
    } else {
      // Start each refusal from a clean restore so an earlier notice cannot pass
      // a later check. The accepted project must survive in memory and on disk.
      for (const action of ['Open JSON', 'Import project', 'Open in session', 'Open local', 'Previous save']) {
        if (action !== 'Open JSON') await p.reload();
        const before = await accepted(p, supported.design, saved);
        if (action === 'Open JSON') {
          await p.click('#projects');
          assert.deepEqual(await download(p, '#backup'), supported.project);
          await p.click('#close-projects');
          await unchanged('restored matching project');
          await select(p.locator('#import'), JSON.stringify(other.design), 'cube.json');
          await p.getByText(`/model_version: Solid part requires version ${supported.version}`, {exact:true}).waitFor();
          assert.deepEqual(await download(p, '#save'), supported.design);
          await p.click('#projects');
        } else {
          await p.click('#projects');
          if (action === 'Previous save') {
            expectPrevious = true;
            await previous(p, other);
          } else if (action === 'Open local') await local(p, other).click();
          else await select(picker(p, action), other.record.body);
          await rejected(p, action === 'Previous save' || action === 'Open local' ? restoreFailure : failure);
        }
        assert.equal(await accepted(p, supported.design, saved), before);
        assert.deepEqual(await download(p, '#backup'), supported.project);
        await unchanged(`refused ${action}; retained restored project`);
      }
      expectPrevious = true;
      await previous(p, supported);
      await p.locator('#library').getByText(/Recovery · separate session copy/).waitFor();
      await accepted(p, washer, session);
      await copy(p, supported.previous);
      await p.click(`[data-document="${supported.project.active}"]`);
      await accepted(p, supported.design, session);
      await unchanged('recovered previous save and opened inactive cube');
    }
    row.pass = true;
    console.log('PASS', app, 'reader', supported.version, 'last', last.version);
  } catch (e) {
    row.failure = e.message;
    throw e;
  } finally { await p.close(); }
}

let browser;
try {
  browser = await chromium.launch({executablePath:process.env.CHROME,
    args:[...args, '--enable-unsafe-swiftshader', '--use-angle=swiftshader']});
  report.browser = browser.version();
  for (const [dist, supported, other] of [[DIST, current, old], [PRE_DIST, old, current]]) {
    const server = await serve(dist, {'Cache-Control':'no-store'});
    try {
      for (const app of ['customizer', 'cad-studio'])
        for (const last of [other, supported])
          await exercise(browser, server.root, app, supported, other, last);
    } finally { server.close(); }
  }
  report.pass = true;
} finally {
  await browser?.close();
  writeFileSync(join(dir, 'rollback9.json'), JSON.stringify(report, null, 2) + '\n', {flag:'wx'});
}
