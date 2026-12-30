// DIST=site CAD=/path/to/cad node scripts/profile-faults9.mjs FRESH_DIR
// Leave draft preview, isolation and fine display off: display-v1 is then
// exclusively the profile validator. Only intercept actual worker replies.
import assert from 'node:assert/strict';
import {backupName,directName,checkName} from './download-names.mjs';
import {execFileSync} from 'node:child_process';
import {mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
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
const mm = value => ({literal:{value,unit:'mm'}});
const batch = (...edits) => ({batch:{edits}});
function resized(value) {
  const design = structuredClone(mount);
  design.parameters.parameters.find(p => p.id==='width').expr = mm(value);
  return design;
}

function intercept() {
  const gate = window.gate = {armed:false, checks:[], jobs:[], stopped:[]};
  let serial = 0;
  const ticket = ({epoch,revision,request}) => ({epoch,revision,request});
  window.Worker = class extends Worker {
    constructor(...args) {
      super(...args);
      this.id = ++serial;
      this.addEventListener('message', event => {
        if (!event.isTrusted || !this.pending) return;
        const check = this.pending;
        this.pending = null;
        const data = event.data;
        const meta = JSON.parse(data.meta);
        check.reply = ticket(data);
        check.configuration = JSON.parse(meta.manifest).configuration;
        check.bytes = data.bytes.byteLength;
        if (!check.hold) return;
        event.stopImmediatePropagation();
        gate.deliver = mode => {
          if (mode==='error') {
            this.dispatchEvent(new ErrorEvent('error',{message:'injected validation failure',cancelable:true}));
            return;
          }
          const copy = structuredClone(data);
          if (mode==='wrong-ticket') copy.request++;
          if (mode==='wrong-configuration') {
            // Change only a label: even geometrically identical parts need
            // exact configuration identity. Preserve the original JSON numbers.
            const manifest = meta.manifest.replace('"Plate width"','"Other width"');
            const width = JSON.parse(manifest).configuration.parameters.parameters.find(p => p.id==='width');
            if (width.label!=='Other width') throw Error('Configuration injection missed width');
            copy.meta = JSON.stringify({...meta,manifest});
          }
          if (mode==='trap') copy.trap = 'injected validation trap';
          this.dispatchEvent(new MessageEvent('message',{data:copy}));
          if (mode==='late') delete gate.deliver;
        };
      },true);
    }
    postMessage(data,...rest) {
      const {kind,fine,ext} = data;
      const entry = {worker:this.id,ticket:ticket(data)};
      if (kind==='display-v1') {
        this.pending = {...entry,fine,hold:gate.armed,design:JSON.parse(data.design)};
        gate.checks.push(this.pending);
        gate.armed = false;
      } else if (kind==='build' || kind==='export') {
        gate.jobs.push({...entry,kind,ext});
      }
      super.postMessage(data,...rest);
    }
    terminate() {
      gate.stopped.push(this.id);
      super.terminate();
    }
  };
}

const server = await serve(DIST);
const {page:p,browser,errors} = await session({noGpu:true});
const report = {pass:false,browser:browser.version(),errors,checks:[],downloads:{}};
const id = name => p.locator('#'+name);
const click = name => id(name).click();
const engine = () => p.locator('main').evaluate(el => JSON.parse(el.dataset.engine));
const history = () => p.locator('.inputs').evaluate(({dataset:d}) => ({
  revision:+d.revision,undo:+d.undo,redo:+d.redo,command:JSON.parse(d.command || 'null'),
}));
const saved = () => p.waitForFunction(() => document.querySelector('#save-status')?.textContent==='Saved locally');
const settle = () => p.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))));
let project, disk, committed, stacks, owner, jobCount, downloads = 0;
p.on('download',() => downloads++);
p.on('dialog',d => {
  if (d.type()==='prompt' && ['Project name','First document'].includes(d.message()))
    return d.accept(d.defaultValue());
  if (d.type()==='confirm' && /^(Replace this generator|Save locally in this profile)/.test(d.message()))
    return d.accept();
  errors.push(`Unexpected ${d.type()}: ${d.message()}`);
  return d.dismiss();
});

// Keep the raw record, including the previous save and storage revision.
async function storage() {
  return p.evaluate(async () => {
    const read = req => new Promise((resolve,reject) => {
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    });
    const db = await read(indexedDB.open('part-studio'));
    try {
      const tx = db.transaction(['projects','index']);
      const [projects,index] = await Promise.all(['projects','index'].map(name =>
        read(tx.objectStore(name).getAll())));
      return {projects,index};
    } finally { db.close(); }
  });
}

async function ready(job) {
  await p.waitForFunction(job => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
    return e.revision===job && e.accepted===job && e.manifest?.revision===job && e.can_export &&
      document.querySelector('#export:enabled') && document.querySelector('#prepare:enabled') &&
      document.querySelector('#save:enabled') && !document.querySelector('header[inert], #profile-check');
  },job);
  return engine();
}

async function download(control,name,suggested) {
  const [dl] = await Promise.all([p.waitForEvent('download'),click(control)]);
  suggested=checkName(dl,suggested);
  assert(!Object.hasOwn(report.downloads,name));
  await dl.saveAs(file(name));
  report.downloads[name] = suggested;
  return read(file(name));
}

async function unchanged(blocked) {
  const e = await engine();
  for (const key of ['epoch','revision','accepted','manifest','active','failure'])
    assert.deepEqual(e[key],committed[key],key);
  assert.equal(e.can_export,!blocked);
  for (const control of ['export','prepare','bundle']) assert.equal(await id(control).isDisabled(),blocked,control);
  assert.equal(await id('save').evaluate(el => el.disabled || !!el.closest('[inert]')),blocked);
  assert.deepEqual(await history(),stacks);
  for (const action of ['undo','redo'])
    assert.equal(await id('part-'+action).isDisabled(),blocked || stacks[action]===0,action);
  assert.deepEqual(await storage(),disk);
  assert.equal(await p.evaluate(() => gate.jobs.length),jobCount,'unexpected build or export');
  assert(!await p.evaluate(worker => gate.stopped.includes(worker),owner),'retained worker terminated');
  assert.equal(downloads,Object.keys(report.downloads).length);
}

async function evidence(name) {
  await ready(committed.revision);
  await saved();
  await unchanged(false);
  const design = name+'.json';
  assert.deepEqual(await download('save',design,new RegExp(`^mount---r${project.documents[0].revision}-[a-f0-9]{8}\\.json$`)),committed.manifest.configuration);
  assert.equal(JSON.parse(execFileSync(CAD,['--json','validate',file(design)],{timeout:30000})).valid,true);
  await click('projects');
  assert.deepEqual(await download('backup',name+'.cadproject.json',backupName),project);
  await click('close-projects');
  assert.equal(await id('target').inputValue(),'*');
  await id('format').selectOption('manifest');
  const artifact = await download('export',name+'.manifest.json',directName('solid-part',committed.revision,'manifest'));
  const {export:output,...manifest} = artifact;
  assert.deepEqual(manifest,committed.manifest);
  assert.deepEqual(output.build.map(b => b.part),['root']);
  assert(output.build[0].triangles>0);
  const sent = await p.evaluate(() => gate.jobs.at(-1));
  assert.equal(sent.worker,owner);
  assert.equal(sent.kind,'export');
  assert.equal(sent.ext,'manifest');
  assert.equal(sent.ticket.epoch,committed.epoch);
  assert.equal(sent.ticket.revision,committed.revision);
  jobCount++;
  await ready(committed.revision);
  await unchanged(false);
  return artifact;
}

async function submit(control,candidate,mode='pass') {
  const index = report.checks.length;
  const start = await p.evaluate(hold => {
    gate.armed = hold;
    return performance.now();
  },mode!=='pass');
  await click(control);
  await p.waitForFunction(i => gate.checks[i]?.reply,index);
  const {design,configuration,reply,ticket,worker,bytes,hold,fine} = await p.evaluate(i => gate.checks[i],index);
  const row = {control,mode,ticket,worker,bytes,job:committed.revision,...stacks};
  report.checks.push(row);
  assert.notEqual(worker,owner);
  assert.equal(hold,mode!=='pass');
  assert.equal(fine,false);
  assert.deepEqual(ticket,reply);
  assert.deepEqual(design,candidate);
  assert.deepEqual(configuration,candidate);
  assert(bytes>0);
  if (!hold) return;

  const modal = p.locator('dialog#profile-check:modal');
  await modal.waitFor();
  await unchanged(true);
  let reason;
  if (mode==='wrong-ticket') {
    await p.evaluate(() => gate.deliver('wrong-ticket'));
    await settle();
    assert(await modal.isVisible(),'wrong request consumed the active check');
    await unchanged(true);
    await click('cancel-check');
    reason = 'Check cancelled';
  } else if (mode==='escape') {
    await p.keyboard.press('Escape');
    reason = 'Check cancelled';
  } else if (mode==='timeout') {
    // Keep the real reply withheld through the production 15 s deadline.
    reason = 'Geometry check timed out';
  } else {
    reason = {error:'Worker failed: injected validation failure',trap:'WASM trap: injected validation trap',
      'wrong-configuration':'Invalid CAD reply'}[mode];
    assert(reason);
    await p.evaluate(mode => gate.deliver(mode),mode);
  }
  const area = control==='draw-finish' ? '#drawing' : '#part-output';
  const alert = p.locator(`${area} [role=alert]`).filter({hasText:reason}).first();
  await alert.waitFor({timeout:22000});
  await id('profile-check').waitFor({state:'detached'});
  row.message = await alert.innerText();
  assert.doesNotMatch(row.message,/Restart CAD|last valid build \d+|retry build \d+/);
  if (control==='part-redo') {
    assert.match(row.message,/Redo was not applied.*current part is unchanged/);
    assert.doesNotMatch(row.message,/cancel/i);
    assert.equal(await id('part-cancel').count(),0);
  } else if (['error','trap','wrong-configuration','timeout'].includes(mode))
    assert.match(row.message,/Retry or cancel the edit/);
  row.elapsedMs = await p.evaluate(start => performance.now()-start,start);
  if (mode==='timeout') assert(row.elapsedMs>=14999);
  assert(await p.evaluate(w => gate.stopped.includes(w),worker),'validator still alive');
  const draft = control!=='part-redo';
  await unchanged(draft);
  // Replay the original successful result after teardown. It must stay stale.
  await p.evaluate(() => gate.deliver('late'));
  await settle();
  assert(await alert.isVisible());
  await unchanged(draft);
}

async function commit(control,candidate,action) {
  await submit(control,candidate);
  const before = stacks;
  stacks = {revision:before.revision+1,undo:before.undo+(action==='undo' ? -1 : 1),
    redo:action==='undo' ? before.redo+1 : action==='redo' ? before.redo-1 : 0,
    command:{expected_revision:before.revision,action}};
  committed = await ready(committed.revision+1);
  assert.deepEqual(committed.manifest.configuration,candidate);
  await saved();
  const previous = disk.projects[0];
  project.documents[0].design = candidate;
  project.documents[0].revision++;
  disk = await storage();
  assert.equal(disk.projects.length,1);
  assert.deepEqual(JSON.parse(disk.projects[0].body),project);
  assert.equal(disk.projects[0].previous,previous.body);
  assert.equal(disk.projects[0].revision,previous.revision+1);
  jobCount++;
  await unchanged(false);
}

async function exercise() {
  await p.addInitScript(intercept);
  await p.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');
  await ready(1);
  await id('import').setInputFiles(fixture);
  assert.deepEqual((await ready(2)).manifest.configuration,mount);
  await click('projects');
  await p.getByRole('button',{name:'New local project',exact:true}).click();
  await p.getByRole('button',{name:'Save locally',exact:true}).click();
  await saved();
  committed = await ready(3);
  await p.locator('.inspection-display summary').click();
  await id('preview-draft').uncheck();
  assert.deepEqual(committed.manifest.configuration,mount);
  disk = await storage();
  assert.equal(disk.projects.length,1);
  project = JSON.parse(disk.projects[0].body);
  assert.equal(project.documents.length,1);
  assert.equal(project.documents[0].revision,1);
  assert.deepEqual(project.documents[0].design,mount);
  stacks = {revision:0,undo:0,redo:0,command:null};
  [owner,jobCount] = await p.evaluate(() => [gate.jobs.at(-1).worker,gate.jobs.length]);
  await unchanged(false);

  const wide = resized(100), blind = resized(100);
  await click('row-width');
  await id('part-text').fill('100mm');
  await commit('part-apply',wide,batch({formula:{id:'width',text:'100mm'}}));
  await click('row-pocket');
  await id('pocket-depth').selectOption('blind');
  await id('dim-depth').fill('3mm');
  const parameter = {id:'p1',symbol:'depth2',label:'depth2',expr:mm(3)};
  blind.parameters.parameters.push(parameter);
  const op = blind.parameters.history.find(f => f.id==='pocket').op;
  op.pocket.depth = {blind:'p1'};
  await commit('part-apply',blind,batch({add:{parameter}},{properties:{id:'pocket',op}}));
  await commit('part-undo',wide,'undo');
  assert(stacks.undo && stacks.redo);
  const baseline = await evidence('before');

  for (const mode of ['error','wrong-ticket']) {
    await click('row-width');
    await id('part-text').fill('90mm');
    await submit('part-apply',resized(90),mode);
    assert.equal(await id('part-text').inputValue(),'90mm');
    await click('part-cancel');
    assert.deepEqual(await evidence(mode),baseline);
  }
  for (const mode of ['wrong-configuration','timeout']) {
    await submit('part-redo',blind,mode);
    assert(await id('part-redo').isEnabled());
    assert.deepEqual(await evidence(mode),baseline);
  }

  // Exercise the actual stack entries, including the previously failed redo.
  await commit('part-redo',blind,'redo');
  await commit('part-undo',wide,'undo');
  await commit('part-undo',mount,'undo');
  await commit('part-redo',wide,'redo');
  await commit('part-redo',blind,'redo');
  await evidence('recovered');

  const feature = {id:'s1',label:'Sketch 1',suppressed:false,op:{sketch:{
    plane:'xy',points:[{id:'sp1',u:20,v:15}],lines:[],constraints:[],
    circles:[{id:'sc1',center:'sp1',radius:4,construction:false}],profiles:[{id:'sr1',edges:['sc1']}],
  }}};
  const drawn = structuredClone(blind);
  drawn.parameters.history.push(feature);
  await click('new-sketch');
  await p.locator('dialog#drawing:modal').waitFor();
  await click('draw-circle');
  for (const [field,value] of Object.entries({u:20,v:15,radius:4})) await id('draw-'+field).fill(String(value));
  await click('draw-add');
  const closed = p.locator('#draw-contour[data-code="closed"]');
  await closed.waitFor();
  for (const mode of ['escape','trap']) {
    await submit('draw-finish',drawn,mode);
    assert(await p.locator('dialog#drawing:modal').isVisible());
    assert(await closed.isVisible());
    await click('draw-undo');
    await p.locator('#draw-contour[data-code="contour.empty"]').waitFor();
    await click('draw-redo');
    await closed.waitFor();
    assert.deepEqual(await p.locator('#drawing [role=alert]').allInnerTexts(),[]);
    await unchanged(true);
  }
  await commit('draw-finish',drawn,batch({insert:{feature}}));
  assert.equal(await id('drawing').count(),0);
  await evidence('finished');
  assert.equal(await p.evaluate(() => gate.checks.length),report.checks.length);
  assert.deepEqual(errors,[]);
}

try {
  await exercise();
  report.pass = true;
  console.log('M9.4 profile validation faults passed',report.browser,dir);
} catch (error) {
  report.failure = String(error.stack);
  report.text = await p.locator('body').innerText({timeout:2000}).catch(() => '');
  report.engine = await engine().catch(() => null);
  await p.screenshot({path:file('error.png'),timeout:3000}).catch(() => {});
  throw error;
} finally {
  report.traffic = await p.evaluate(() => ({jobs:gate.jobs,stopped:gate.stopped})).catch(() => null);
  await browser.close();
  server.close();
  writeFileSync(file('profile-faults9.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
}
