// DIST=dist node scripts/plan-conflict7.mjs RESULTS_DIR
import assert from 'node:assert/strict';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';
import {backupName} from './download-names.mjs';

const dir = process.argv[2];
assert(dir, 'Usage: node scripts/plan-conflict7.mjs RESULTS_DIR');
mkdirSync(dir, {recursive:true});
const server = await serve(process.env.DIST || 'dist', {'Cache-Control':'no-store'});
const errors = [], focus = [];
const session = 'Session only', saved = 'Saved locally', conflict = 'Conflict · unsaved';
const workspace = p => p.locator('#workspace');
const button = (p,name) => workspace(p).getByRole('button', {name,exact:true});
const status = (p,text,plan=text===saved?'Plan saved locally':'Plan in memory') =>
  workspace(p).locator('.prepare-tools').getByText(`Design: ${text} · ${plan}`,{exact:true}).waitFor();
let browser, consent = 0;

async function page(context) {
  const p = await context.newPage();
  p.setDefaultTimeout(15000);
  p.on('pageerror', e => errors.push(String(e)));
  p.on('dialog', d => {
    if (d.type() === 'beforeunload') return d.accept();
    if (d.type() === 'confirm') {
      if (d.message().startsWith('Delete this document’s saved plan?')) return d.accept();
      if (d.message().startsWith('Save locally')) {
        consent++;
        return d.accept();
      }
    }
    errors.push(`Unexpected dialog: ${d.message()}`);
    return d.dismiss();
  });
  return p;
}

async function enter(p) {
  await p.waitForFunction(() => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
    return e.can_export && e.manifest.configuration.model === 'washer';
  });
  await p.click('#prepare');
  await p.locator('#bed').waitFor();
}

async function close(p,phase) {
  await button(p,'← Design').click();
  await workspace(p).waitFor({state:'detached'});
  await p.locator('main:not([inert]) #prepare:enabled').waitFor();
  // Give the host's post-unmount focus callback a frame before observing it.
  focus.push({phase,active:await p.evaluate(async () => {
    await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)));
    return document.activeElement.id || document.activeElement.tagName;
  })});
}

async function arrange(p) {
  await enter(p);
  await status(p,'Standalone · unsaved','Temporary plan');
  await p.click('#arrange');
  await p.locator('#copy-1').waitFor();
  await status(p,'Standalone · unsaved','Plan unsaved');
  // Let both the export and its URL cleanup rerender the host before promotion.
  await p.evaluate(() => {
    const revoke = URL.revokeObjectURL;
    URL.revokeObjectURL = function(url) {
      URL.revokeObjectURL = revoke;
      window.revoked = true;
      return revoke.call(this,url);
    };
  });
  const [file] = await Promise.all([p.waitForEvent('download'),p.click('#export-plate')]);
  assert.match(file.suggestedFilename(),/^washer-bore5p4mm-[a-f0-9]{16}-standalone-1pcs-[a-f0-9]{8}-plate-1\.3mf$/);
  assert.equal(await file.failure(),null);
  await p.waitForFunction(() => window.revoked === true);
  await p.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))));
}

async function save(p,from,to) {
  await status(p,from,'Plan unsaved');
  assert(await button(p,'Private backup').isDisabled());
  await p.click('#save-plan');
  await status(p,to);
}

async function backup(p,name) {
  const [file] = await Promise.all([p.waitForEvent('download'),button(p,'Private backup').click()]);
  assert.match(file.suggestedFilename(),backupName);
  const path = join(dir,`${name}.cadproject.json`);
  await file.saveAs(path);
  return JSON.parse(readFileSync(path));
}

// A standalone route may never have opened the database. Don't create it here.
const records = p => p.evaluate(async () => {
  if (!(await indexedDB.databases()).some(db => db.name === 'part-studio')) return [];
  const read = r => new Promise((resolve,reject) => {
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
  const db = await read(indexedDB.open('part-studio'));
  try {
    return await read(db.transaction('projects').objectStore('projects').getAll());
  } finally { db.close(); }
});

function copy(project) {
  assert.equal(project.project_version,2);
  assert.equal(project.documents.length,1);
  const [doc] = project.documents;
  assert.equal(doc.design.model,'washer');
  assert.equal(doc.id,project.active);
  assert.equal(doc.revision,1);
  assert.equal(doc.plan.document,doc.id);
  assert.equal(doc.plan.revision,doc.revision);
  assert.equal(doc.plan.copies.length,1);
  const [item] = doc.plan.copies;
  assert.equal(item.id,1);
  assert.equal(item.plate,1);
  return item;
}

async function reopen(p,phase,state,expected) {
  await close(p,phase);
  await enter(p);
  await status(p,state);
  await p.locator('#copy-1').waitFor();
  assert(await p.isDisabled('#plan-undo'));
  const item = copy(expected);
  await button(p,item.locked ? 'Unlock' : 'Lock').waitFor();
  for (const [i,label] of ['X','Y'].entries()) {
    const value = await workspace(p).getByLabel(label,{exact:true}).inputValue();
    assert.equal(Number(value),item.xy[i]/1000);
  }
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME,args});
  const context = await browser.newContext({viewport:{width:1440,height:960}});
  await context.addInitScript(() => Object.defineProperty(navigator,'gpu',{value:undefined}));
  const a = await page(context);
  const studio = server.root+'/customizer/?debug';
  await a.goto(studio+'&model=washer');
  await arrange(a);
  await a.click('.plan-name summary');
  await a.fill('#plan-name','Workshop session');
  await button(a,'Create session project').click();
  await status(a,session);
  assert.deepEqual(await records(a),[]);
  await button(a,'Lock').click();
  await save(a,session,session);
  const kept = await backup(a,'session');
  assert.equal(kept.name,'Workshop session');
  assert.equal(copy(kept).locked,true);
  assert.deepEqual(await records(a),[]);

  await a.click('#delete-plan');
  await a.locator('#delete-plan').waitFor({state:'detached'});
  assert.equal(await a.locator('#copy-1').count(),0);
  const deleted = structuredClone(kept);
  deleted.project_version = 1;
  delete deleted.documents[0].plan;
  assert.deepEqual(await backup(a,'deleted'),deleted);
  await a.click('#plan-undo');
  await save(a,session,session);
  assert.deepEqual(await backup(a,'restored'),kept);
  await reopen(a,'session',session,kept);
  await close(a,'restored');
  assert.equal(consent,0);
  assert.deepEqual(await records(a),[]);

  // Start fresh in the same profile. This time explicitly consent to local storage.
  await a.goto(studio+'&model=washer');
  await arrange(a);
  await a.click('#save-plan');
  await status(a,saved);
  assert.equal(consent,1);
  const initial = await records(a);
  assert.equal(initial.length,1);
  const [base] = initial;
  assert.equal(base.revision,1);
  const original = JSON.parse(base.body);
  assert.notEqual(original.id,kept.id);
  assert.equal(copy(original).locked,false);

  // Both tabs hold the same head. Edit A first, but commit B's distinct move first.
  const b = await page(context);
  await b.goto(server.root+'/cad-studio/?debug');
  await b.waitForFunction(() => document.querySelector('#save-status')?.textContent === 'Saved locally');
  await b.getByText(/^Read-only preview\./).waitFor();
  assert.equal(await b.locator('.parameter-form').count(),0);
  await enter(b);
  await status(b,saved);
  assert.deepEqual(await backup(b,'baseline'),original);
  const loser = structuredClone(original), winner = structuredClone(original);
  copy(loser).xy[1] += 1000;
  copy(winner).xy[0] += 1000;
  await a.bringToFront();
  await a.locator('#copy-1').press('ArrowUp');
  await status(a,saved,'Plan unsaved');
  await b.bringToFront();
  await b.locator('#copy-1').press('ArrowRight');
  await save(b,saved,saved);
  const committed = await records(b);
  assert.equal(committed.length,1);
  assert.equal(committed[0].revision,base.revision+1);
  assert.equal(committed[0].previous,base.body);
  assert.deepEqual(JSON.parse(committed[0].body),winner);

  await a.bringToFront();
  await save(a,'Saved version changed · check Projects',conflict);
  assert.deepEqual(await records(a),committed);
  assert.deepEqual(await backup(a,'rescue'),loser);
  // Backup can retry a dirty write. Wait for its result before checking storage again.
  await status(a,conflict);
  assert.deepEqual(await records(a),committed);
  await reopen(a,'conflict',conflict,loser);
  await b.bringToFront();
  await reopen(b,'winner',saved,winner);
  assert.deepEqual(await backup(b,'winner'),winner);
  assert.deepEqual(await records(b),committed);
  assert.equal(consent,1);
  // First save can promote the document even when storage rejects the
  // transaction. The newly committed plan must still be recoverable.
  const c = await page(context);
  await c.goto(studio+'&model=washer');
  await arrange(c);
  await c.evaluate(() => {
    IDBObjectStore.prototype.put = function() {
      throw new DOMException('injected quota failure','QuotaExceededError');
    };
  });
  await c.click('#save-plan');
  await status(c,'Quota exceeded · unsaved');
  assert.equal(consent,2);
  assert.equal(await button(c,'Create session project').count(),0);
  const recovery = await backup(c,'quota');
  assert.notEqual(recovery.id,winner.id);
  assert.deepEqual(copy(recovery),copy(original));
  await status(c,'Quota exceeded · unsaved');
  assert.deepEqual(await records(c),committed);
  await close(c,'quota');
  assert.deepEqual(errors,[]);
  const report = {focus,errors,sessionOnly:true,revision:committed[0].revision,
    initial:copy(original).xy,winner:copy(winner).xy,rescue:copy(loser).xy};
  writeFileSync(join(dir,'plan-conflict.json'),JSON.stringify(report,null,2)+'\n');
  console.log(report);
  for (const {phase,active} of focus) assert.equal(active,'prepare',`Focus after ${phase}`);
} catch (error) {
  console.error({errors,focus,consent});
  throw error;
} finally {
  await browser?.close();
  server.close();
}
