// DIST=dist node scripts/assembly-reject7.mjs FRESH_DIR
// Each edit starts in its own session-only project at the document revision limit.
import assert from 'node:assert/strict';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir, 'Usage: DIST=dist node scripts/assembly-reject7.mjs FRESH_DIR');
assert(mkdirSync(dir, {recursive:true}), 'Supply a fresh results directory');

// Embed the fixture verbatim, including the floating-point parameter spellings.
const attached = readFileSync('examples/attached.json', 'utf8');
const active = '1'.repeat(32);
const source = `{"project_version":1,"id":"${'0'.repeat(32)}","name":"Assembly","active":"${active}",
  "documents":[{"id":"${active}","name":"Attached","revision":4294967295,
    "trashed":false,"origin":null,"design":${attached}}]}`;
const project = JSON.parse(source);
const design = project.documents[0].design;
const button = (p,name) => p.getByRole('button', {name,exact:true});
const ready = (p,model) => p.waitForFunction(model => {
  const e = probe.engine();
  return e?.can_export && e.accepted === e.revision && e.manifest.configuration.model === model &&
    probe.frames()[0]?.revision === e.accepted && document.querySelector('#export:enabled');
},model);

async function download(p,selector) {
  const [dl] = await Promise.all([p.waitForEvent('download'), p.click(selector)]);
  return readFileSync(await dl.path(), 'utf8');
}

async function backup(p) {
  await p.click('#projects');
  const body = await download(p,'#backup');
  await p.click('#close-projects');
  return body;
}

async function install(p, app) {
  await p.addInitScript(observe);
  await p.addInitScript(() => Object.defineProperty(navigator,'gpu',{value:undefined}));
  await p.goto(`${server.root}/${app}/?debug&model=washer`);
  await ready(p,'washer');
  await p.click('#projects');
  await p.getByLabel('Open in session', {exact:true}).setInputFiles({
    name:'attached.cadproject.json', mimeType:'application/json', buffer:Buffer.from(source),
  });
  await p.locator(`[data-document="${active}"][aria-pressed=true]`).waitFor();
  await ready(p,'assembly');
  const body = await download(p,'#backup');
  const copy = JSON.parse(body);
  assert.notEqual(copy.id,project.id);
  assert.deepEqual(copy,{...project,id:copy.id});
  await p.click('#close-projects');
  await p.locator('[data-instance=base][aria-pressed=true]').waitFor();
  return body;
}

async function state(p,field) {
  await p.evaluate(() => probe.settle());
  const e = await p.evaluate(() => probe.engine());
  assert.deepEqual(e.manifest.configuration,design);
  return {
    value:await field.inputValue(), revision:e.revision, accepted:e.accepted, canExport:e.can_export,
    disabled:await p.evaluate(() => Object.fromEntries(['export','bundle','prepare','save'].map(id =>
      [id,document.getElementById(id)?.disabled]))),
    undoDisabled:await button(p,'Undo').isDisabled(),
    redoDisabled:await button(p,'Redo').isDisabled(),
  };
}

async function exercise(p,row,placement) {
  const prior = await install(p,row.app);
  const form = p.getByRole('form',{name:'Placement',exact:true});
  const field = placement ? form.locator('input[name="y"]') : p.locator('input[name="/spacing"]');
  const original = placement ? design.parameters.instances[0].translation[1] :
    design.parameters.definitions[0].component.parameters.spacing;
  const typed = placement ? '12.5' : '52';
  const before = row.before = await state(p,field);
  assert.equal(await p.locator('#stale-preview').count(),0);
  assert(before.value.trim() && Number(before.value) === original,'Wrong initial field value');
  assert.notEqual(Number(typed),original);
  // Normal builds expose history through the buttons. Check again once the draft
  // is gone, since a pending edit disables even nonempty history stacks.
  assert.deepEqual(before,{
    value:before.value, revision:before.accepted, accepted:before.accepted, canExport:true,
    disabled:{export:false,bundle:false,prepare:false,save:false}, undoDisabled:true, redoDisabled:true,
  });
  await field.fill(typed);
  if (placement) await button(form,'Apply').click();
  await p.getByText('Document revision exhausted',{exact:true}).waitFor();
  const rejected = row.rejected = await state(p,field);
  assert(await p.isVisible('article #stale-preview'));
  assert.equal(await backup(p),prior,'Rejected edit changed the private backup');
  assert.deepEqual(rejected,{...before,value:typed,canExport:false,
    disabled:{export:true,bundle:true,prepare:true,save:true}});
  assert.deepEqual(await state(p,field),rejected,'Draft changed while downloading backup');
  await p.click('[data-instance=base][aria-pressed=true]');
  assert.deepEqual(await state(p,field),rejected,'Reselecting the inspected instance lost the rejected draft');
  await p.getByText('Document revision exhausted',{exact:true}).waitFor();

  if (placement) await field.press('Escape');
  else await field.fill(before.value);
  await ready(p,'assembly');
  row.recovered = await state(p,field);
  assert.equal(await p.locator('#stale-preview').count(),0);
  assert.deepEqual(row.recovered,before);
  assert.deepEqual(JSON.parse(await download(p,'#save')),design);
  assert.equal(await backup(p),prior,'Recovery changed the private backup');
}

const server = await serve(process.env.DIST || 'dist');
const report = {cases:[]};
let browser;
try {
  browser = await chromium.launch({executablePath:process.env.CHROME,args});
  report.browser = browser.version();
  for (const app of ['customizer','cad-studio']) for (const placement of [true,false]) {
    const name = placement ? 'placement Apply and Escape' : 'component spacing and retype';
    const row = {name,app,errors:[]};
    report.cases.push(row);
    const p = await browser.newPage({viewport:{width:1440,height:960}});
    p.setDefaultTimeout(20000);
    p.on('pageerror',e => row.errors.push(String(e)));
    p.on('console',m => { if (m.type() === 'error') row.errors.push(m.text()); });
    p.on('dialog',d => {
      row.errors.push(`Unexpected ${d.type()}: ${d.message()}`);
      return d.dismiss();
    });
    try {
      await exercise(p,row,placement);
      assert.deepEqual(row.errors,[]);
      row.pass = true;
      console.log('PASS',app,name);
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
  writeFileSync(join(dir,'assembly-reject7.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
}
