// A local import gets a fresh project ID. Document IDs and content must survive.
import assert from 'node:assert/strict';
import {mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {execFileSync, spawnSync} from 'node:child_process';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {serve, session} from './browser05.mjs';

const server = await serve(process.env.DIST || 'dist');
const {page, browser, errors} = await session({noGpu:true});
const cad = process.env.CAD || 'target/release/cad';
const scratch = mkdtempSync(join(tmpdir(),'mixed7-'));
const id = i => String(i).padStart(32,'0');
const washer = {format_version:1, model:'washer', model_version:1,
  parameters:{outside_diameter:12,bore:5.4,thickness:2}};
const load = name => JSON.parse(readFileSync(`examples/${name}.json`));
const project = {project_version:1,id:id(0),name:'Mixed',active:id(1),
  documents:[washer,load('solid/plate'),load('attached'),load('solid/ring')].map((design,i) =>
    ({id:id(i+1),name:design.model+i,revision:1,design,trashed:i===3,origin:null}))};
const open = async () => {
  if (!await page.locator('#library').count()) await page.click('#projects');
};
const upload = data => uploadBytes(Buffer.from(JSON.stringify(data)));
async function uploadBytes(buffer) {
  await open();
  await page.getByLabel('Import project',{exact:true}).setInputFiles({
    name:'mixed.cadproject.json', mimeType:'application/json', buffer
  });
}
function validate(path,data) {
  const result = JSON.parse(execFileSync(cad,['project','validate',path,'--json']));
  assert.equal(result.valid,true);
  assert.equal(result.project_version,data.project_version);
  assert.equal(result.count,data.documents.length);
}
async function backup() {
  await open();
  const [file] = await Promise.all([page.waitForEvent('download'),page.click('#backup')]);
  const path = await file.path();
  const data = JSON.parse(readFileSync(path));
  validate(path,data);
  return data;
}
async function accepted(model) {
  await page.waitForFunction(model => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
    return document.querySelector('#save-status')?.textContent === 'Saved locally' &&
      e.can_export && e.manifest.configuration.model === model;
  },model);
  assert.equal(await page.inputValue('#model'),model);
  assert.deepEqual(page.workers().map(w => w.url()),[new URL('engine-worker.js',page.url()).href]);
  assert.equal(await page.locator('#new-part, main.modeling, #find-operation').count(),0);
  if (model === 'solid-part') {
    await page.getByText('Read-only preview. Use cad solid to edit and reopen the saved Design.',
      {exact:true}).waitFor();
    const design = await page.locator('main').evaluate(el => JSON.parse(el.dataset.engine).manifest.configuration);
    assert.deepEqual(design,load('solid/plate'));
  } else if (model === 'washer') {
    if (new URL(page.url()).pathname === '/cad-studio/') {
      await page.getByText(/^Read-only preview\./).waitFor();
      assert.equal(await page.locator('.inputs .parameter-form').count(),0);
    } else {
      assert(await page.getByLabel('Bore (mm)',{exact:true}).isEditable());
    }
  }
}
async function rejectV2(name,data,message,prior) {
  const path = join(scratch,`${name}.cadproject.json`);
  writeFileSync(path,JSON.stringify(data));
  const result = spawnSync(cad,['project','validate',path,'--json'],{encoding:'utf8'});
  assert.equal(result.status,1);
  const failure = JSON.parse(result.stderr);
  assert.equal(failure.valid,false);
  assert.equal(failure.diagnostics[0].message,message);
  await upload(data);
  await page.locator('#library').getByText(message,{exact:true}).waitFor();
  assert.deepEqual(await backup(),prior);
  await page.reload();
  await accepted('assembly');
  assert.deepEqual(await backup(),prior);
}
async function rejectHiddenNumbers(prior) {
  const damaged = structuredClone(prior);
  const hidden = damaged.documents.at(-1);
  assert(hidden.trashed);
  hidden.design = structuredClone(washer);
  hidden.design.parameters.outside_diameter = 'TOKEN';
  const design = `/documents/${damaged.documents.length-1}/design`;
  const diameter = `${design}/parameters/outside_diameter`;
  for (const [name,token,pointer,code] of [
    ['overflow','1e400',diameter,'value.range'],
    ['marker','{"$serde_json::private::Number":"12"}',diameter,'doc.reserved'],
    ['escaped','{"\\u0024serde_json::private::Number":"12"}',diameter,'doc.reserved'],
    ['integer','-0',`${design}/bins/0/x`,'value.type'],
  ]) {
    if (name==='integer') {
      hidden.design = load('gridfinity-layout');
      hidden.design.parameters.bins[0].x = 'TOKEN';
    }
    // Keep literal tokens intact until both Rust readers have seen them.
    const raw = Buffer.from(JSON.stringify(damaged).replace('"TOKEN"',()=>token));
    const path = join(scratch,`${name}.cadproject.json`);
    writeFileSync(path,raw);
    const result = spawnSync(cad,['project','validate',path,'--json'],{encoding:'utf8'});
    assert.equal(result.status,1);
    const failure = JSON.parse(result.stderr);
    assert.equal(failure.valid,false);
    if (name==='overflow') assert.match(failure.diagnostics[0].message,/Invalid project JSON/);
    else assert.equal(failure.diagnostics[0].message,`${pointer}: ${code}`);
    await uploadBytes(raw);
    await page.locator('#library').getByText(`${pointer}: ${code}`,{exact:true}).waitFor();
    assert.deepEqual(await backup(),prior);
    await page.reload();
    await accepted('solid-part');
    assert.deepEqual(await backup(),prior);
  }
}
async function mixedV2() {
  const incoming = load('rack.cadproject');
  const [,,source,fork] = incoming.documents;
  // The fork retains its original source revision after a later edit and trash.
  source.design.parameters.coupon = true;
  source.revision++;
  source.trashed = true;
  assert.equal(fork.origin.source,source.id);
  assert(fork.origin.revision < source.revision);
  const [planned] = load('prepare-a1.cadproject').documents;
  planned.revision++;
  planned.trashed = true;
  assert(planned.plan.revision < planned.revision);
  const plate = {id:id(5),name:'Plate',revision:1,design:load('solid/plate'),trashed:false,origin:null};
  const legacy = {id:id(6),name:'Mount',revision:1,design:load('mount'),trashed:true,origin:null};
  legacy.design.parameters.instances[1].rotation = 30;
  incoming.project_version = 2;
  incoming.documents.push(plate,planned,legacy);
  const path = join(scratch,'incoming.cadproject.json');
  writeFileSync(path,JSON.stringify(incoming));
  validate(path,incoming);

  await upload(incoming);
  await accepted('assembly');
  await page.locator('#library').getByText(/Historical Fork .*Source unavailable/).waitFor();
  const saved = await backup();
  assert.notEqual(saved.id,incoming.id);
  const expected = structuredClone(incoming);
  expected.id = saved.id;
  const migrated = expected.documents.at(-1).design;
  assert.equal(migrated.model_version,1);
  migrated.model_version = 2;
  for (const instance of migrated.parameters.instances) instance.rotation = [0,0,instance.rotation];
  assert.deepEqual(saved,expected);
  await page.click(`[data-document="${plate.id}"]`);
  await accepted('solid-part');
  assert.deepEqual(await backup(),{...saved,active:plate.id});
  await upload(saved);
  await accepted('assembly');
  const prior = await backup();
  assert.notEqual(prior.id,saved.id);
  assert.deepEqual(prior,{...saved,id:prior.id});

  const cyclic = structuredClone(prior);
  cyclic.documents[0].origin = {kind:'variant',source:cyclic.documents[1].id,revision:1};
  await rejectV2('cycle',cyclic,'/documents/0/origin: cycle',prior);
  // A solid snapshot is legal in v2, but the original v1 assembly must reject it.
  const invalid = structuredClone(prior);
  const mount = invalid.documents.at(-1);
  mount.design = structuredClone(legacy.design);
  mount.design.parameters.definitions[0].component = plate.design;
  await rejectV2('migration',invalid,'/documents/6/design/definitions: assembly.component',prior);
  return prior;
}
page.on('dialog', async dialog => {
  if (dialog.type()==='confirm' && dialog.message().startsWith('Save locally')) return dialog.accept();
  errors.push(dialog.message());
  await dialog.dismiss();
});
async function exercise(app, other) {
  const route = `${server.root}/${app}/?debug`;
  await page.goto(`${route}&model=washer`);
  await upload(project);
  await accepted('washer');
  assert.equal(new URL(page.url()).pathname,`/${app}/`);
  const saved = await backup();
  assert.notEqual(saved.id,project.id);
  assert.deepEqual(saved,{...project,id:saved.id});
  await page.click(`[data-document="${id(2)}"]`);
  await accepted('solid-part');
  const active = {...saved,active:id(2)};
  assert.deepEqual(await backup(),active);
  await page.goto(route);
  await accepted('solid-part');
  assert.deepEqual(await backup(),active);
  await rejectHiddenNumbers(active);
  for (const version of [1, 999]) {
    const damaged = structuredClone(active);
    damaged.documents[3].design.model_version = version;
    await upload(damaged);
    await page.locator('#library').getByText('/documents/3/design/model_version: model.version',{exact:true}).waitFor();
    assert.deepEqual(await backup(),active);
    await page.reload();
    await accepted('solid-part');
    assert.deepEqual(await backup(),active);
  }
  assert.deepEqual(errors,[]);
  console.log(app,'Mixed local project, active restore, invalid trash rejection and CLI backups passed');
  const prior = await mixedV2();
  assert.deepEqual(errors,[]);
  console.log(app,'Mixed v2 stale plan, historical fork, migration and rejected imports passed');

  // Reopen the exact same IndexedDB record from the other app, without importing.
  await page.goto(`${server.root}/${other}/?debug`);
  await accepted('assembly');
  assert.equal(new URL(page.url()).pathname,`/${other}/`);
  assert.deepEqual(await backup(),prior);
  assert.deepEqual(errors,[]);
  console.log(app,'→',other,'mixed local project restore passed');
}
try {
  await exercise('customizer','cad-studio');
  await exercise('cad-studio','customizer');
} finally {
  rmSync(scratch,{recursive:true,force:true});
  await browser.close();
  server.close();
}
