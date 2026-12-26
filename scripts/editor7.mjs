// A local project read finishes after the user starts a solid draft.
import assert from 'node:assert/strict';
import {mkdirSync, writeFileSync} from 'node:fs';
import {serve, session} from './browser05.mjs';

const dir = process.argv[2] || process.env.RESULTS;
assert(dir, 'Usage: node scripts/editor7.mjs RESULTS_DIR');
mkdirSync(dir, {recursive:true});
const server = await serve(process.env.DIST || 'dist');
const {page:p, browser, errors} = await session({noGpu:true});
const button = name => p.getByRole('button', {name, exact:true});
const engine = () => p.evaluate(() => JSON.parse(document.querySelector('main').dataset.engine));
const history = () => p.locator('.inputs').evaluate(({dataset:d}) => [+d.revision, +d.undo, +d.redo]);
const ready = (name, side) => p.waitForFunction(([name, side]) => {
  const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
  return document.querySelector('#projects')?.textContent.includes(`${name} · Nominal`) &&
    document.querySelector('#save-status')?.textContent === 'Saved locally' &&
    e.can_export && e.accepted === e.revision && Math.abs(e.manifest.parts[0].volume_mm3 - side**3) < .001;
}, [name, side]);
const records = () => p.evaluate(() => new Promise((resolve, reject) => {
  const open = indexedDB.open('part-studio');
  open.onerror = () => reject(open.error);
  open.onsuccess = () => {
    const db = open.result;
    const tx = db.transaction(['projects', 'index']);
    const rows = tx.objectStore('projects').getAll();
    const last = tx.objectStore('index').get('last');
    tx.oncomplete = () => resolve({rows:rows.result, last:last.result.last});
    tx.onabort = () => reject(tx.error);
    db.close();
  };
}));

const names = ['Target', 'Source'];
p.on('dialog', d => {
  if (d.message() === 'Project name') return d.accept(names.shift());
  if (d.message() === 'First document' || d.message().startsWith('Save locally')) return d.accept(d.defaultValue());
  errors.push(d.message());
  return d.dismiss();
});
try {
  await p.goto(`${server.root}/cad-studio/?parts&debug&model=solid-part`);
  await p.locator('#export:enabled').waitFor();
  for (const name of [...names]) {
    await p.click('#projects');
    await button('New local project').click();
    await ready(name, 10);
    await p.click('#close-projects');
  }
  await p.click('#row-size');
  await p.fill('#part-text', '12mm');
  await p.click('#part-apply');
  await ready('Source', 12);
  const before = await records();
  const projects = before.rows.map(r => JSON.parse(r.body));
  assert.equal(projects.length, 2);
  const target = projects.find(v => v.name === 'Target');
  const source = projects.find(v => v.name === 'Source');
  assert.equal(before.last, source.id);
  const original = await engine();
  assert.deepEqual(original.manifest.configuration, source.documents[0].design);
  assert.deepEqual(await history(), [1,1,0]);

  // Hold just this load's completion, leaving index enumeration and writes alone.
  await p.evaluate(id => {
    const get = IDBObjectStore.prototype.get;
    IDBObjectStore.prototype.get = function(key) {
      const tx = this.transaction;
      if (this.name === 'projects' && key === id && tx.mode === 'readonly') {
        IDBObjectStore.prototype.get = get;
        const complete = tx.oncomplete;
        tx.oncomplete = event => { window.releaseLoad = () => complete.call(tx, event); };
      }
      return get.call(this, key);
    };
  }, target.id);
  const openTarget = button(`Open Target · ${target.id.slice(-6)}`);
  await p.click('#projects');
  await openTarget.click();
  await p.waitForFunction(() => !!window.releaseLoad);
  await p.click('#close-projects');
  await p.click('#row-size');
  const acceptedText = await p.inputValue('#part-text');
  await p.fill('#part-text', '17mm');
  await p.locator('#part-apply').waitFor();
  await p.evaluate(() => {
    window.releaseLoad();
    return new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)));
  });
  assert.equal(await p.inputValue('#part-text'), '17mm');
  assert.match(await p.textContent('#projects'), /Source · Nominal/);
  for (const id of ['#prepare', '#export', '#part-undo']) assert(await p.isDisabled(id));
  const draft = await engine();
  assert.equal(draft.can_export, false);
  assert.equal(draft.accepted, original.revision);
  assert.equal(draft.revision, original.revision);
  assert.deepEqual(draft.manifest, original.manifest);
  assert.deepEqual(await history(), [1,1,0]);
  assert.deepEqual(await records(), before);

  await p.click('#part-cancel');
  await ready('Source', 12);
  assert.equal(await p.inputValue('#part-text'), acceptedText);
  assert.equal((await engine()).revision, original.revision);
  assert.deepEqual(await history(), [1,1,0]);
  assert.deepEqual(await records(), before);
  await p.click('#projects');
  await openTarget.click();
  await ready('Target', 10);
  await p.click('#close-projects');
  const switched = await engine();
  assert(switched.revision > original.revision);
  assert.deepEqual(switched.manifest.configuration, target.documents[0].design);
  assert.deepEqual(await history(), [0,0,0]);
  assert.deepEqual(await records(), {...before, last:target.id});
  assert.deepEqual(errors, []);
  const result = {browser:browser.version(), source:original.revision, draft:draft.revision,
    switched:switched.revision, unchangedRecords:projects.length, errors};
  writeFileSync(`${dir}/editor7.json`, JSON.stringify(result, null, 2) + '\n', {flag:'wx'});
  console.log('Late project read discarded, draft canceled and clean switch verified', result);
} catch (error) {
  console.error(errors, (await p.locator('body').innerText()).slice(0,1200));
  throw error;
} finally {
  await browser.close();
  server.close();
}
