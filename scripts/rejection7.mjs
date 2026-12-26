// DIST=dist node scripts/rejection7.mjs FRESH_DIR
// Combined Studio, disposable contexts. Hold real reads and delete acknowledgements.
import assert from 'node:assert/strict';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir, 'Usage: DIST=dist node scripts/rejection7.mjs FRESH_DIR');
mkdirSync(dir, {recursive:true});
const rack = JSON.parse(readFileSync('examples/subrack.json', 'utf8'));
const grid = JSON.parse(readFileSync('examples/gridfinity-layout.json', 'utf8'));
const washer = {format_version:1, model:'washer', model_version:1,
  parameters:{outside_diameter:12, bore:5.4, thickness:2}};
const project = (design, revision = 1) => {
  const active = '1'.repeat(32);
  return {project_version:1, id:'0'.repeat(32), name:'Test', active,
    documents:[{id:active, name:design.model, design, revision, trashed:false, origin:null}]};
};
const file = data => ({name:'test.cadproject.json', mimeType:'application/json',
  buffer:Buffer.from(JSON.stringify(data))});
const button = (p,name) => p.getByRole('button', {name,exact:true});
const session = p => p.getByLabel('Open in session', {exact:true});
const settle = p => p.evaluate(() => probe.settle());
const engine = p => p.evaluate(() => probe.engine());
const ready = (p,model) => p.waitForFunction(model => {
  const e = probe.engine();
  return e?.can_export && e.revision === e.accepted && e.manifest.configuration.model === model &&
    probe.frames()[0]?.revision === e.accepted && document.querySelector('#export:enabled');
},model);

async function download(p,control) {
  const [dl] = await Promise.all([p.waitForEvent('download'), control.click()]);
  return JSON.parse(readFileSync(await dl.path(), 'utf8'));
}
const backup = p => download(p,p.locator('#backup'));

// Projects stays open after import. Only the project ID changes on import.
async function install(p,source,local = false) {
  await p.click('#projects');
  const input = local ? p.getByLabel('Import project', {exact:true}) : session(p);
  await input.setInputFiles(file(source));
  await p.locator(`[data-document="${source.active}"][aria-pressed=true]`).waitFor();
  if (local) await p.waitForFunction(() => document.querySelector('#save-status')?.textContent === 'Saved locally');
  await ready(p,source.documents[0].design.model);
  const copy = await backup(p);
  assert.notEqual(copy.id,source.id);
  assert.deepEqual(copy,{...source,id:copy.id});
  return copy;
}

async function keepRack(p) {
  await p.fill('#bay-label','Accepted');
  await p.click('#rack-apply');
  await ready(p,rack.model);
  const accepted = (await engine(p)).manifest.configuration;
  assert.equal(accepted.parameters.bays[0].label,'Accepted');
  await p.fill('#bay-slot','5.');
  await p.locator('#export:disabled').waitFor();
  assert.equal(await p.inputValue('#bay-slot'),'5.');
  assert(await p.isDisabled('#rack-apply'));
  await install(p,project(washer));
  const slot = button(p,'Download Modular subrack JSON');
  assert.equal(await slot.count(),1,'Missing standalone rack in Projects after discard');
  assert.deepEqual(await download(p,slot),accepted);
}

async function lateProject(p,row) {
  const source = project(rack);
  const before = await engine(p);
  await p.click('#projects');
  await p.evaluate(() => {
    const read = File.prototype.arrayBuffer;
    File.prototype.arrayBuffer = async function() {
      const bytes = await read.call(this);
      if (this.name === 'test.cadproject.json') {
        delete File.prototype.arrayBuffer;
        await new Promise(resolve => { window.finishRead = resolve; });
      }
      return bytes;
    };
  });
  await session(p).setInputFiles(file(source));
  await p.waitForFunction(() => !!window.finishRead);
  await session(p).setInputFiles({name:'oversized.json', mimeType:'application/json',
    buffer:Buffer.alloc(9 * 1024 * 1024 + 1)});
  const rejection = p.locator('#library').getByText('Project exceeds 9 MiB',{exact:true});
  await rejection.waitFor();
  await p.evaluate(async () => { window.finishRead(); await probe.settle(); });
  const after = await engine(p);
  row.afterRead = {notice:await rejection.isVisible(), documents:await p.locator('[data-document]').count(),
    revision:after.revision};
  assert.deepEqual(row.afterRead,{notice:true,documents:0,revision:before.revision});
  assert.deepEqual(after.manifest.configuration,washer);
  // Prove the exact held input is valid when selected again.
  await p.click('#close-projects');
  await install(p,source);
}

const history = (p,selector) => p.locator(selector).evaluate(el =>
  ({undo:el.dataset.undo, redo:el.dataset.redo}));
const maxRevision = 4294967295;
const builds = p => p.evaluate(() => probe.traffic.filter(t => t.kind === 'build').length);
const disabled = p => p.evaluate(() => Object.fromEntries(['export','bundle','prepare','save'].map(id =>
  [id,document.getElementById(id)?.disabled])));

async function editLayout(p,design) {
  if (design === rack) {
    await p.fill('#bay-label','Still editing');
    await p.click('#rack-apply');
  } else {
    await p.click('#cell-0-1');
    await button(p,'Remove').click();
  }
}

async function exhausted(p,row,design) {
  const prior = await install(p,project(design,maxRevision));
  await p.click('#close-projects');
  const selector = design === rack ? '#rack' : design === grid ? '#grid-editor' : null;
  const initial = selector && await history(p,selector);
  if (selector) assert.deepEqual(initial,{undo:'0',redo:'0'});
  const before = await engine(p);
  const bore = p.locator('input[name="/bore"]');
  if (selector) await editLayout(p,design);
  else await bore.fill('5.8');
  await p.getByText('Document revision exhausted',{exact:true}).waitFor();
  await settle(p);
  const after = await engine(p);
  const actual = row.afterRejection = {accepted:after.accepted};
  const expected = {accepted:before.accepted};
  if (selector) {
    actual.history = await history(p,selector);
    expected.history = initial;
  }
  if (design === rack) {
    actual.draft = await p.inputValue('#bay-label');
    actual.canCancel = await button(p.locator('#rack'),'Cancel').isEnabled();
    expected.draft = 'Still editing';
    expected.canCancel = true;
  } else if (design === washer) {
    actual.draft = await bore.inputValue();
    expected.draft = '5.8';
  }
  if (design !== grid) {
    actual.disabled = await disabled(p);
    expected.disabled = {export:true,bundle:true,prepare:true,save:true};
  }
  await p.click('#projects');
  assert.deepEqual(await backup(p),prior);
  assert.deepEqual(after.manifest.configuration,design);
  assert.deepEqual(actual,expected);
  await p.click('#close-projects');
  if (design === rack) {
    await button(p.locator('#rack'),'Cancel').click();
  } else if (design === washer) {
    await bore.fill(String(washer.parameters.bore));
  }
  // Grid Remove has no draft to cancel; its accepted design stays usable.
  await ready(p,design.model);
  if (design === rack) assert.equal(await p.inputValue('#bay-label'),rack.parameters.bays[0].label);
  if (design === washer) assert.equal(Number(await bore.inputValue()),washer.parameters.bore);
  assert.deepEqual((await engine(p)).manifest.configuration,design);
  row.recovered = await disabled(p);
  assert.deepEqual(row.recovered,{export:false,bundle:false,prepare:false,save:false});
  if (selector) assert.deepEqual(await history(p,selector),initial);
  assert.deepEqual(await download(p,p.locator('#save')),design);
  await p.click('#projects');
  assert.deepEqual(await backup(p),prior);
}

async function exhaustedHistory(p,row,design,action) {
  const redo = action === 'Redo';
  const prior = await install(p,project(design,maxRevision - (redo ? 2 : 1)));
  await p.click('#close-projects');
  const selector = design === rack ? '#rack' : '#grid-editor';
  const edited = structuredClone(design);
  if (design === rack) edited.parameters.bays[0].label = 'Still editing';
  else edited.parameters.bins = edited.parameters.bins.filter(bin => bin.id !== 'c');

  await editLayout(p,design);
  await p.locator(`${selector}[data-undo="1"][data-redo="0"]`).waitFor();
  await ready(p,design.model);
  assert.deepEqual((await engine(p)).manifest.configuration,edited);
  if (redo) {
    // The successful Undo consumes the final document revision.
    await button(p,'Undo').click();
    await p.locator(`${selector}[data-undo="0"][data-redo="1"]`).waitFor();
    await ready(p,design.model);
  }
  const accepted = redo ? design : edited;
  const expected = {...prior,documents:[{...prior.documents[0],revision:maxRevision,design:accepted}]};
  await p.click('#projects');
  assert.deepEqual(await backup(p),expected);
  await p.click('#close-projects');

  async function state() {
    const e = await engine(p);
    assert.deepEqual(e.manifest.configuration,accepted);
    return {revision:e.revision,accepted:e.accepted,history:await history(p,selector),
      canUndo:await button(p,'Undo').isEnabled(),canRedo:await button(p,'Redo').isEnabled(),
      builds:await builds(p)};
  }
  const before = row.before = await state();
  assert.deepEqual(before.history,redo ? {undo:'0',redo:'1'} : {undo:'1',redo:'0'});
  assert.equal(before.canUndo,!redo);
  assert.equal(before.canRedo,redo);
  assert(before.builds > 0,'Expected to observe worker builds');
  await button(p,action).click();
  await p.getByText('Document revision exhausted',{exact:true}).waitFor();
  await settle(p);
  await ready(p,design.model);
  row.afterRejection = await state();
  assert.deepEqual(row.afterRejection,before);
  assert.deepEqual(await download(p,p.locator('#save')),accepted);
  await p.click('#projects');
  assert.deepEqual(await backup(p),expected);
  assert.equal(await builds(p),before.builds);
}

// Create the same model inside a project. Invalid edits and cancellation must
// leave both independent documents intact, including their revision counters.
async function cancelProject(p,row) {
  const first = {...washer,parameters:{...washer.parameters,bore:6.6}};
  const original = await install(p,project(first,8));
  await p.click('#close-projects');
  await p.click('#create');
  await p.fill('#component-search','washer');
  assert.equal(await p.locator('[id^="resume-"]').count(),0);
  assert.equal(await p.innerText('#create-washer'),'Add to project');
  await p.click('#create-washer');
  await p.waitForFunction(() => probe.engine()?.manifest?.configuration?.parameters?.bore === 5.4);
  await ready(p,'washer');
  await p.click('#projects');
  const added = await backup(p);
  assert.equal(added.documents.length,2);
  assert.deepEqual(added.documents[0],original.documents[0]);
  assert.deepEqual(added.documents[1].design,washer);
  assert.equal(added.active,added.documents[1].id);
  assert.notEqual(added.active,original.active);
  const bore = p.getByLabel('Bore (mm)',{exact:true});
  for (const {id,design} of added.documents) {
    await p.click(`[data-document="${id}"]`);
    await p.click('#close-projects');
    await p.waitForFunction(n => probe.engine()?.manifest?.configuration?.parameters?.bore === n,design.parameters.bore);
    await ready(p,'washer');
    await bore.fill('11');
    await p.locator('#stale-preview').waitFor();
    assert.deepEqual(await disabled(p),{export:true,bundle:true,prepare:true,save:true});
    await p.click('#cancel-changes');
    await ready(p,'washer');
    assert.equal(Number(await bore.inputValue()),design.parameters.bore);
    assert.equal(await p.locator('#stale-preview, #cancel-changes').count(),0);
    assert.deepEqual(await download(p,p.locator('#save')),design);
    await p.click('#projects');
    assert.deepEqual(await backup(p),{...added,active:id});
  }
  row.documents = added.documents;
}

const warns = p => p.evaluate(() => !window.dispatchEvent(new Event('beforeunload',{cancelable:true})));
async function deleteLocal(p,row) {
  const prior = await install(p,project(washer),true);
  await settle(p);
  assert.equal(await warns(p),false,'Clean local project should not warn');
  await p.evaluate(id => {
    const remove = IDBObjectStore.prototype.delete;
    IDBObjectStore.prototype.delete = function(key) {
      if (this.name === 'projects' && key === id) {
        IDBObjectStore.prototype.delete = remove;
        const tx = this.transaction;
        const done = tx.oncomplete;
        tx.oncomplete = event => { window.finishDelete = () => done.call(tx,event); };
      }
      return remove.call(this,key);
    };
  },prior.id);
  await button(p,'Remove local project and recovery').click();
  await p.waitForFunction(() => !!window.finishDelete);
  await p.locator('main[inert]').waitFor();
  await settle(p);
  assert.equal(await p.textContent('#save-status'),'Removing local data');
  row.warnDuringDelete = await warns(p);
  await p.evaluate(async () => { window.finishDelete(); await probe.settle(); });
  await p.locator('main:not([inert])').waitFor();
  assert.equal(await p.textContent('#save-status'),'Session only');
  assert.equal(await warns(p),true,'Remaining session needs a backup');
  const copy = await backup(p);
  assert.deepEqual(copy,{...prior,id:copy.id});
  assert.equal(row.warnDuringDelete,true,'Missing unload warning while awaiting delete completion');
}

const server = await serve(process.env.DIST || 'dist');
const report = {cases:[]};
let browser;
async function check(name,run,confirmations = [],start = washer) {
  const row = {name,errors:[],dialogs:[],downloads:[]};
  report.cases.push(row);
  const p = await browser.newPage({viewport:{width:1440,height:960}});
  p.setDefaultTimeout(20000);
  p.on('pageerror',e => row.errors.push(String(e)));
  p.on('console',m => { if (m.type() === 'error') row.errors.push(m.text()); });
  p.on('download',d => row.downloads.push(d.suggestedFilename()));
  p.on('dialog',d => {
    const prefix = confirmations[row.dialogs.length];
    row.dialogs.push(d.message());
    if (prefix && d.type() === 'confirm' && d.message().startsWith(prefix)) return d.accept();
    row.errors.push(`Unexpected ${d.type()}: ${d.message()}`);
    return d.dismiss();
  });
  try {
    await p.addInitScript(observe);
    await p.addInitScript(() => Object.defineProperty(navigator,'gpu',{value:undefined}));
    await p.goto(`${server.root}/customizer/?debug&model=${start.model}`);
    await ready(p,start.model);
    await run(p,row);
    assert.equal(row.dialogs.length,confirmations.length,'Missing confirmation');
    assert.deepEqual(row.errors,[]);
    row.pass = true;
    console.log('PASS',name);
  } catch (e) {
    row.pass = false;
    row.failure = e.message;
    console.error('FAIL',name,e,row.errors);
  } finally { await p.close(); }
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME,args});
  report.browser = browser.version();
  await check('standalone rack slot after draft discard',keepRack,['Discard the unfinished draft?'],rack);
  await check('oversize rejection supersedes valid project read',lateProject);
  await check('cancel in two same-model project documents',cancelProject);
  for (const design of [rack,grid,washer])
    await check(`exhausted revision: ${design.model}`,(p,row) => exhausted(p,row,design));
  for (const design of [rack,grid])
    for (const action of ['Undo','Redo'])
      await check(`exhausted ${action}: ${design.model}`,(p,row) => exhaustedHistory(p,row,design,action));
  await check('unload during local deletion',deleteLocal,
    ['Save locally in this profile','Permanently remove this local project']);
  assert.deepEqual(report.cases.filter(c => !c.pass).map(c => c.name),[]);
} finally {
  await browser?.close();
  server.close();
  writeFileSync(join(dir,'rejection7.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
}
