// DIST=site CAD=/path/to/cad node scripts/profile-prepare9.mjs FRESH_DIR
// Keep the original Studio downloads. Each repeat follows a full project restore.
import assert from 'node:assert/strict';
import {backupName,plateName,checkName} from './download-names.mjs';
import {execFileSync, spawnSync} from 'node:child_process';
import {existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {serve, session} from './browser05.mjs';

const dir = process.argv[2], {DIST, CAD} = process.env;
assert(dir && DIST && CAD, 'Supply DIST, CAD and a fresh results directory');
mkdirSync(dir, {recursive:true});
assert.deepEqual(readdirSync(dir), [], 'Use a fresh results directory');
const file = name => join(dir,name);
const read = path => JSON.parse(readFileSync(path,'utf8'));
const fixture = fileURLToPath(new URL('../examples/sketch/mount.json',import.meta.url));
const mount = read(fixture);
assert.deepEqual(mount.parameters.root,{id:'pocket',role:'solid'});
assert.equal(mount.parameters.history.find(f => f.id==='pocket').op.pocket.depth,'through_all');
const wide = structuredClone(mount);
const width = wide.parameters.parameters.find(p => p.id==='width').expr.literal;
assert.deepEqual(width,{value:80,unit:'mm'});
width.value = 100; // Expected result only. Studio receives the original fixture once.

const server = await serve(DIST,{'Cache-Control':'no-store'});
const url = server.root+'/cad-studio/?parts&debug';
const report = {pass:false,errors:[],downloads:{},outputs:{}};
let browser, p, downloads = 0;
const workspace = () => p.locator('#workspace');
const button = name => workspace().getByRole('button',{name,exact:true});
const saved = () => p.waitForFunction(() => document.querySelector('#save-status')?.textContent==='Saved locally');
const engine = () => p.locator('main').evaluate(el => JSON.parse(el.dataset.engine));

async function ready(after, design) {
  await p.waitForFunction(after => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
    return e.can_export && e.accepted>after && e.revision===e.accepted &&
      e.manifest?.revision===e.accepted && document.querySelector('main:not([inert]) #prepare:enabled');
  },after);
  const {manifest} = await engine();
  if (design) {
    assert.deepEqual(manifest.configuration,design);
    assert.deepEqual(manifest.parts.map(part => [part.id,part.reference]),[['root',false]]);
    const w = design.parameters.parameters.find(p => p.id==='width').expr.literal.value;
    assert(Math.abs(manifest.parts[0].volume_mm3-(w*50-16*Math.PI)*6)<=.001);
  }
  return manifest.revision;
}

async function enter() {
  await p.click('#prepare');
  await p.locator('#bed').waitFor();
  assert(await p.locator('main').evaluate(el => el.inert));
  assert.equal(await workspace().locator('.prep-row').count(),1);
}

async function leave() {
  await button('← Design').click();
  await workspace().waitFor({state:'detached'});
  await p.locator('main:not([inert]) #prepare:enabled').waitFor();
}

async function download(control,name,suggested) {
  assert(!existsSync(file(name)),name);
  const [dl] = await Promise.all([p.waitForEvent('download'),control.click()]);
  suggested=checkName(dl,suggested);
  await dl.saveAs(file(name));
  report.downloads[name] = suggested;
}

async function backup(name) {
  await saved();
  await download(button('Private backup'),name,backupName);
  const project = read(file(name));
  assert.equal(project.project_version,2);
  assert.equal(project.documents.length,1);
  assert.equal(project.active,project.documents[0].id);
  return project;
}

async function plate(name,job,copy) {
  await p.locator('#delete-plan:enabled').waitFor();
  await workspace().getByText('Placement checked · 1 on this plate',{exact:true}).waitFor();
  assert.equal(await p.inputValue('#printer'),'Bambu Lab A1');
  assert.equal(await p.locator('#bed .prep-copy').getAttribute('id'),`copy-${copy.id}`);
  assert.equal(await p.innerText('#export-plate'),'Download plate 1 · 3MF');
  await download(p.locator('#export-plate'),name,plateName);
  const bytes = readFileSync(file(name));
  assert.equal(bytes.readUInt32LE(0),0x04034b50);
  await p.locator('#export-plate:enabled').waitFor();
  const {artifact} = await engine();
  assert.deepEqual([artifact.ext,artifact.revision,artifact.bytes],['plate',job,bytes.length]);
  return bytes;
}

async function prepare(w,design,job,revision) {
  const base = `prepared-${w}`;
  const row = report.outputs[base] = {width:w,kind:'through',root:'pocket',job,revision,
    project:base+'.cadproject.json',print:base+'.3mf',repeat:base+'-repeat.3mf'};
  assert.equal(await p.locator('#bed .prep-copy').count(),0);
  assert(await p.isDisabled('#export-plate') && await p.isDisabled('#export-plates'));
  await p.selectOption('#printer','Bambu Lab A1');
  await p.click('#arrange');
  await workspace().getByText('Placement checked · 1 on this plate',{exact:true}).waitFor();
  await p.click('#save-plan');
  await workspace().getByText(/Plan saved locally/).waitFor();
  const project = await backup(row.project);
  const doc = project.documents[0], plan = doc.plan;
  assert.deepEqual(doc.design,design);
  assert.deepEqual([doc.revision,plan.document,plan.revision],[revision,doc.id,revision]);
  assert.equal(plan.profile.name,'Bambu Lab A1');
  assert.deepEqual(plan.profile.bed,[256000,256000,256000]);
  assert.deepEqual(plan.plates,[1]);
  assert.equal(plan.copies.length,1);
  const [copy] = plan.copies;
  assert.deepEqual([copy.definition,copy.included,copy.extra,copy.plate],['root',true,false,1]);

  // Keep the native placement matrix alongside the downloads for independent readers.
  const check = row.validation = JSON.parse(execFileSync(CAD,
    ['--json','prepare','validate',file(row.project)],{timeout:30000}));
  assert(check.valid && !check.partial);
  assert.deepEqual(check.plates,[{plate:1,quantity:1}]);
  assert.equal(check.prediction.status,'no_risk_detected');
  assert.equal(check.copies[0].copy,copy.id);
  assert.deepEqual(check.copies[0].size_mm,[w,50,6]);

  const bytes = await plate(row.print,job,copy);
  await leave();
  await p.goto(url);
  await saved();
  row.reopenedJob = await ready(1,design); // r1 is the startup model.
  await enter();
  const repeat = await plate(row.repeat,row.reopenedJob,copy);
  assert(bytes.equals(repeat),`${base}: 3MF changed after reopening`);
  row.bytes = bytes.length;
  await leave();
  return project;
}

async function review(previous) {
  await workspace().getByText('Source changed. Review before export.',{exact:true}).waitFor();
  const stale = report.stale = {project:'stale.cadproject.json',message:await p.innerText('#workspace .alert')};
  assert.match(stale.message,/Previous plan r1 · design r2/);
  assert.equal(await p.innerText('#copy-review'),'Keep 1 copy · reset 1 placement · 0 excluded · remove 0 · add 0 unplaced');
  for (const id of ['arrange','save-plan','export-plate','export-plates'])
    assert(await p.isDisabled('#'+id),`Stale plan: ${id}`);
  const expected = structuredClone(previous);
  Object.assign(expected.documents[0],{design:wide,revision:2});
  assert.deepEqual(await backup(stale.project),expected);
  const blocked = file('blocked');
  const result = spawnSync(CAD,['--json','prepare','export',file(stale.project),'--plate','1','--out',blocked],
    {encoding:'utf8',timeout:30000});
  assert.ifError(result.error);
  assert.equal(result.status,1,result.stderr);
  assert.equal(result.stdout,'');
  assert(!existsSync(blocked));
  const {diagnostics} = JSON.parse(result.stderr);
  assert.equal(diagnostics.length,1);
  stale.refusal = diagnostics[0];
  assert.equal(stale.refusal.code,'prepare');
  assert.match(stale.refusal.message,/^Stale plan:/);
  await button('Review and reconcile').click();
  await workspace().locator('.prep-row').filter({hasText:'Unplaced'}).waitFor();
}

async function run() {
  await p.goto(url+'&model=solid-part');
  const start = await ready(0);
  await p.setInputFiles('#import',fixture);
  const imported = await ready(start,mount);
  await enter();
  const original = await prepare(80,mount,imported,1);

  await p.click('#row-width');
  await p.fill('#part-text','100mm');
  await p.click('#part-apply');
  const edited = await ready(report.outputs['prepared-80'].reopenedJob,wide);
  report.edit = JSON.parse(await p.locator('.inputs').getAttribute('data-command'));
  assert.deepEqual(report.edit,{expected_revision:0,action:{batch:{edits:[{formula:{id:'width',text:'100mm'}}]}}});
  await saved();
  await enter();
  await review(original);
  const updated = await prepare(100,wide,edited,2);
  assert.deepEqual([updated.id,updated.active],[original.id,original.active]);
  const before = original.documents[0].plan, after = updated.documents[0].plan;
  assert.notEqual(after.source,before.source);
  assert.equal(after.copies[0].id,before.copies[0].id);
  assert.notEqual(after.copies[0].geometry,before.copies[0].geometry);
  assert(!readFileSync(file('prepared-80.3mf')).equals(readFileSync(file('prepared-100.3mf'))));
  assert.equal(downloads,Object.keys(report.downloads).length);
  assert.deepEqual(report.errors,[]);
}

try {
  const sessionInfo = await session({noGpu:true});
  ({browser,page:p,errors:report.errors} = sessionInfo);
  report.browser = browser.version();
  p.on('download',() => downloads++);
  p.on('dialog',d => {
    if (d.type()==='confirm' && /^(Replace this generator|Save locally in this profile)/.test(d.message()))
      return d.accept();
    report.errors.push(`Unexpected ${d.type()}: ${d.message()}`);
    return d.dismiss();
  });
  await run();
  report.pass = true;
  console.log('Studio Prepare passed',dir,Object.keys(report.downloads));
} catch (error) {
  report.failure = String(error.stack);
  if (p) {
    report.text = await p.locator('body').innerText({timeout:2000}).catch(() => '');
    await p.screenshot({path:file('error.png'),timeout:3000}).catch(() => {});
  }
  throw error;
} finally {
  await browser?.close();
  server.close();
  writeFileSync(file('profile-prepare9.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
}
