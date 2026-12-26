// DIST=dist node scripts/placement-read7.mjs FRESH_DIR
// A discard confirmation covers X=5, not a later edit to an already dirty form.
import assert from 'node:assert/strict';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir, 'Usage: DIST=dist node scripts/placement-read7.mjs FRESH_DIR');
assert(mkdirSync(dir, {recursive:true}), 'Supply a fresh results directory');
const fixture = 'examples/attached.json';
const assembly = JSON.parse(readFileSync(fixture, 'utf8'));
const washer = {format_version:1, model:'washer', model_version:1,
  parameters:{outside_diameter:12, bore:5.4, thickness:2}};
const active = '1'.repeat(32);
const target = {project_version:1, id:'0'.repeat(32), name:'Target', active,
  documents:[{id:active, name:'Washer', design:washer, revision:1, trashed:false, origin:null}]};
const file = {name:'target.cadproject.json', mimeType:'application/json',
  buffer:Buffer.from(JSON.stringify(target))};
const button = (p,name) => p.getByRole('button',{name,exact:true});
const ready = (p,model) => p.waitForFunction(model => {
  const e = probe.engine();
  return e?.can_export && e.accepted === e.revision && e.manifest.configuration.model === model &&
    probe.frames()[0]?.revision === e.accepted && document.querySelector('#export:enabled');
},model);

async function download(p,control) {
  const [dl] = await Promise.all([p.waitForEvent('download'), control.click()]);
  return JSON.parse(readFileSync(await dl.path(), 'utf8'));
}

async function checkProject(p,local) {
  await p.locator(`[data-document="${active}"][aria-pressed=true]`).waitFor();
  if (local) await p.waitForFunction(() => document.querySelector('#save-status')?.textContent === 'Saved locally');
  await ready(p,'washer');
  assert.deepEqual(await p.evaluate(() => probe.engine().manifest.configuration),washer);
  const copy = await download(p,p.locator('#backup'));
  assert.notEqual(copy.id,target.id);
  assert.deepEqual(copy,{...target,id:copy.id});
  return copy;
}

// Delay only delivery of the real bytes or completed readonly transaction.
// Restore the original method before the user retries the same operation.
function holdRead({id,name}) {
  if (id) {
    const get = IDBObjectStore.prototype.get;
    IDBObjectStore.prototype.get = function(key) {
      const tx = this.transaction;
      if (this.name === 'projects' && key === id && tx.mode === 'readonly') {
        IDBObjectStore.prototype.get = get;
        const done = tx.oncomplete;
        tx.oncomplete = event => { window.finishRead = () => done.call(tx,event); };
      }
      return get.call(this,key);
    };
  } else {
    const read = File.prototype.arrayBuffer;
    File.prototype.arrayBuffer = async function() {
      const bytes = await read.call(this);
      if (this.name === name) {
        delete File.prototype.arrayBuffer;
        await new Promise(resolve => { window.finishRead = resolve; });
      }
      return bytes;
    };
  }
}

async function draft(p,x,revision,value) {
  await p.evaluate(() => probe.settle());
  const e = await p.evaluate(() => probe.engine());
  assert.deepEqual(e.manifest.configuration,assembly);
  assert.equal(e.revision,revision);
  assert.equal(e.accepted,revision);
  assert.equal(e.can_export,false);
  assert.equal(await p.locator('#project-shortcut').count(),0);
  assert.equal(await p.inputValue('#model'),'assembly');
  assert.equal(await x.inputValue(),value);
  for (const id of ['export','bundle','prepare','save']) assert(await p.isDisabled('#'+id),id);
}

async function exercise(p,row,local) {
  await p.addInitScript(observe);
  await p.addInitScript(() => Object.defineProperty(navigator,'gpu',{value:undefined}));
  const url = `${server.root}/customizer/?debug&model=washer`;
  await p.goto(url);
  await ready(p,'washer');
  let prior;
  if (local) {
    await p.click('#projects');
    await p.getByLabel('Import project',{exact:true}).setInputFiles(file);
    prior = await checkProject(p,true);
    await p.goto(url); // Explicit standalone route keeps the saved project available.
    await ready(p,'washer');
  }
  await p.setInputFiles('#import',fixture);
  await ready(p,'assembly');
  await p.locator('[data-instance=base][aria-pressed=true]').waitFor();
  const x = p.getByRole('form',{name:'Placement',exact:true}).locator('input[name="x"]');
  const revision = await p.evaluate(() => probe.engine().accepted);
  await x.fill('5');
  await p.locator('#export:disabled').waitFor();
  await draft(p,x,revision,'5');

  const open = () => local
    ? button(p,`Open Target · ${prior.id.slice(-6)}`).click()
    : p.getByLabel('Open in session',{exact:true}).setInputFiles(file);
  const initialDialogs = local ? 1 : 0;
  await p.click('#projects');
  await p.evaluate(holdRead,{id:prior?.id,name:file.name});
  await open();
  await p.waitForFunction(() => !!window.finishRead);
  assert.equal(row.dialogs.length,initialDialogs+1,'Expected discard before the read');
  await p.click('#close-projects');
  await draft(p,x,revision,'5');
  await x.fill('7');
  await draft(p,x,revision,'7');
  await p.evaluate(() => window.finishRead());
  await draft(p,x,revision,'7');
  await p.click('[data-instance=base][aria-pressed=true]');
  await draft(p,x,revision,'7');
  assert.equal(row.dialogs.length,initialDialogs+1,'Stale read prompted again');

  await p.click('#projects');
  assert.equal(await p.locator('[data-document], #backup').count(),0);
  await open();
  const copy = await checkProject(p,local);
  assert.equal(row.dialogs.length,initialDialogs+2,'Expected a new discard confirmation on retry');
  if (local) assert.deepEqual(copy,prior,'Local project backup changed');
  const retained = button(p,'Download Assembly (experimental) JSON');
  assert.deepEqual(await download(p,retained),assembly,'Unapplied placement changed the retained design');
}

const server = await serve(process.env.DIST || 'dist');
const report = {cases:[]};
let browser;
try {
  browser = await chromium.launch({executablePath:process.env.CHROME,args});
  report.browser = browser.version();
  for (const local of [false,true]) {
    const name = local ? 'placement during local Open' : 'placement during session import';
    const row = {name,errors:[],dialogs:[],downloads:[]};
    report.cases.push(row);
    const p = await browser.newPage({viewport:{width:1440,height:960}});
    p.setDefaultTimeout(20000);
    p.on('pageerror',e => row.errors.push(String(e)));
    p.on('console',m => { if (m.type() === 'error') row.errors.push(m.text()); });
    p.on('download',d => row.downloads.push(d.suggestedFilename()));
    const discard = 'Discard the unfinished draft?';
    const confirmations = local ? ['Save locally in this profile',discard,discard] : [discard,discard];
    p.on('dialog',d => {
      const prefix = confirmations[row.dialogs.length];
      row.dialogs.push(d.message());
      if (prefix && d.type() === 'confirm' && d.message().startsWith(prefix)) return d.accept();
      row.errors.push(`Unexpected ${d.type()}: ${d.message()}`);
      return d.dismiss();
    });
    try {
      await exercise(p,row,local);
      assert.deepEqual(row.errors,[]);
      row.pass = true;
      console.log('PASS',name);
    } catch (e) {
      row.pass = false;
      row.failure = e.stack;
      console.error('FAIL',name,e,row.errors);
    } finally { await p.close(); }
  }
  assert.deepEqual(report.cases.filter(c => !c.pass).map(c => c.name),[]);
} finally {
  await browser?.close();
  server.close();
  writeFileSync(join(dir,'placement-read7.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
}
