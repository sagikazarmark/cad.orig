// DIST=site CAD=/path/to/cad node scripts/selection9.mjs FRESH_DIR
// Studio downloads and command receipts are kept for independent readers.
import assert from 'node:assert/strict';
import {backupName,directName,checkName} from './download-names.mjs';
import {execFileSync} from 'node:child_process';
import {mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {serve, session} from './browser05.mjs';

const dir = process.argv[2], {DIST, CAD} = process.env;
assert(dir && DIST && CAD, 'Supply DIST, CAD and a fresh results directory');
mkdirSync(dir,{recursive:true});
assert.deepEqual(readdirSync(dir),[],'Use a fresh results directory');
const file = name => join(dir,name);
const read = path => JSON.parse(readFileSync(path,'utf8'));
const write = (name,data) => writeFileSync(file(name),JSON.stringify(data,null,2)+'\n',{flag:'wx'});
const cli = (...args) => JSON.parse(execFileSync(CAD,['--json',...args],{timeout:30000}));
const fixture = fileURLToPath(new URL('../examples/sketch/mount.json',import.meta.url));
const mount = read(fixture);
const target = {id:'pocket',role:'solid'};
const lineage = {extrusion:'plate',sketch:'outline',profile:'rim',
  corners:['a','b','c','d'],sides:['ab','bc','cd','da'],
  cut:{feature:'pocket',sketch:'bore',profile:'cutout',circle:'hole',center:'center',direction:'negative'}};
const batch = edit => ({batch:{edits:[edit]}});
const widthOf = doc => doc.parameters.parameters.find(x => x.id==='width').expr.literal.value;
const feature = (id,label,member) => ({id,label,suppressed:false,
  op:{selection:{target,reference:{lineage,member}}}});
function design(width,...selections) {
  const doc = structuredClone(mount);
  doc.parameters.parameters.find(x => x.id==='width').expr.literal.value = width;
  doc.parameters.history.push(...selections);
  return doc;
}

// Hold one real successful reply by ticket. The retained build worker is
// separate from the short-lived display-v1 worker checking a proposal.
function intercept() {
  const Real = window.Worker;
  const gate = window.gate = {jobs:[]};
  let serial = 0, retained;
  gate.fail = () => retained.dispatchEvent(new ErrorEvent('error',
    {message:'injected retained worker failure',cancelable:true}));
  window.Worker = class extends Real {
    constructor(...args) {
      super(...args);
      this.id = ++serial;
      this.addEventListener('message',event => {
        const job = this.hold?.job, data = event.data;
        if (!event.isTrusted || !job || data.epoch!==job.epoch ||
            data.revision!==job.revision || data.request!==job.request) return;
        event.stopImmediatePropagation();
        const request = this.hold.request;
        this.hold = null;
        gate.held = {...job,configuration:JSON.parse(JSON.parse(data.meta).manifest).configuration,
          bytes:data.bytes.byteLength,retained:retained.id};
        gate.shiftBore = async () => {
          // Substitute only the mesh. Keep the true source, configuration
          // and ticket of the retained build and use a real second worker.
          const worker = new Real(...args);
          const send = msg => new Promise((resolve,reject) => {
            worker.onmessage = e => resolve(e.data);
            worker.onerror = reject;
            worker.postMessage(msg);
          });
          try {
            await send({...request,kind:'start',revision:0,request:1});
            const config = structuredClone(gate.held.configuration);
            config.parameters.parameters.find(x=>x.id==='y').expr.literal.value = 22;
            const other = await send({...request,design:JSON.stringify(config)});
            const {selection_source,parts,configuration} = JSON.parse(JSON.parse(other.meta).manifest);
            data.bytes = other.bytes;
            return {selection_source,bounds:parts[0].bounds,configuration,bytes:data.bytes.byteLength};
          } finally {
            worker.terminate();
          }
        };
        gate.release = () => {
          delete gate.shiftBore;
          delete gate.release;
          delete gate.held;
          this.dispatchEvent(new MessageEvent('message',{data}));
        };
      },true);
    }
    postMessage(data,...rest) {
      const {kind,epoch,revision,request} = data;
      const job = {worker:this.id,kind,epoch,revision,request};
      gate.jobs.push(job);
      if (kind==='build') retained = this;
      if (gate.arm && kind===gate.arm) {
        this.hold = {job,request:data};
        delete gate.arm;
      }
      super.postMessage(data,...rest);
    }
  };
}

const server = await serve(DIST);
const {page:p,browser,errors} = await session({noGpu:true});
const url = server.root+'/cad-studio/?parts&debug';
const report = {pass:false,browser:browser.version(),errors,states:[],events:[],downloads:{},outputs:{},backups:{}};
const id = name => p.locator('#'+name);
const click = name => id(name).click();
const shot = name => p.screenshot({path:file(name+'.png'),animations:'disabled'});
const engine = () => p.locator('main').evaluate(el => JSON.parse(el.dataset.engine));
const history = () => p.locator('.inputs').evaluate(({dataset:d}) => ({
  revision:+d.revision,undo:+d.undo,redo:+d.redo,command:JSON.parse(d.command || 'null'),
}));
const saved = () => p.waitForFunction(() => document.querySelector('#save-status')?.textContent==='Saved locally');
const settle = () => p.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))));
let current, project, downloads = 0;
p.on('download',() => downloads++);
p.on('dialog',d => {
  const text = d.message();
  if (d.type()==='prompt' && ['Project name','First document'].includes(text))
    return d.accept(d.defaultValue());
  if (d.type()==='confirm' && /^(Replace this generator|Save locally in this profile)/.test(text))
    return d.accept();
  errors.push(`Unexpected ${d.type()}: ${text}`);
  return d.dismiss();
});

async function built(job) {
  await p.waitForFunction(job => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
    const frame = JSON.parse(document.querySelector('.stage section')?.dataset.frame || '{}');
    return e.revision===job && e.accepted===job && e.manifest?.revision===job && e.can_export &&
      frame.revision===job && document.querySelector('#export:enabled') &&
      document.querySelector('#save:enabled') && document.querySelector('#prepare:enabled') &&
      !document.querySelector('header[inert], #profile-check, #pick-choice');
  },job);
  return (await engine()).manifest;
}
async function ready() {
  assert.deepEqual(await built(current.job),current.manifest);
  assert.deepEqual(await history(),current.h);
}
async function accepted(name,doc,action=null,job=current.job+1) {
  const prev = current?.h;
  const expected = action ? {
    revision:prev.revision+1,undo:prev.undo+(action==='undo' ? -1 : 1),
    redo:action==='undo' ? prev.redo+1 : action==='redo' ? prev.redo-1 : 0,
    command:{expected_revision:prev.revision,action},
  } : {revision:0,undo:0,redo:0,command:null};
  const manifest = await built(job), h = await history();
  assert.deepEqual(h,expected,name);
  assert.deepEqual(manifest.configuration,doc,name);
  assert.match(manifest.selection_source,/^[a-f0-9]{64}$/);
  assert.equal(manifest.parts.length,1);
  const width = widthOf(doc), {id,reference,volume_mm3,bounds} = manifest.parts[0];
  assert.equal(id,'root');
  assert.equal(reference,false);
  assert(Math.abs(volume_mm3-(width*50-16*Math.PI)*6)<=.001,`${name}: ${volume_mm3} mm³`);
  if (project && action) {
    project.documents[0].revision++;
    project.documents[0].design = doc;
  }
  current = {name,job,doc,h,manifest};
  report.states.push({name,job,...h,width,volume_mm3,bounds,source:manifest.selection_source});
}
async function download(control,name,suggested) {
  assert(!Object.hasOwn(report.downloads,name),name);
  const [dl] = await Promise.all([p.waitForEvent('download'),click(control)]);
  suggested=checkName(dl,suggested);
  await dl.saveAs(file(name));
  report.downloads[name] = suggested;
  return file(name);
}
async function backup(name,reopened=false) {
  await ready();
  await saved();
  await click('projects');
  const path = name+'.cadproject.json';
  const copy = read(await download('backup',path,backupName));
  await click('close-projects');
  if (!project) {
    assert.equal(copy.documents.length,1);
    assert.equal(copy.active,copy.documents[0].id);
    assert.equal(copy.documents[0].revision,1);
    assert.deepEqual(copy.documents[0].design,mount);
  } else {
    if (reopened) {
      assert.notEqual(copy.id,project.id);
      project.id = copy.id;
    }
    assert.deepEqual(copy,project,name);
  }
  project = copy;
  report.backups[name] = {file:path,revision:copy.documents[0].revision,job:current.job};
}
async function output(name) {
  await ready();
  const {job,doc,manifest} = current, width = widthOf(doc);
  const path = await download('save',name+'.json',new RegExp(`^mount---r${project.documents[0].revision}-[a-f0-9]{8}\\.json$`));
  assert.deepEqual(read(path),doc);
  assert.equal(cli('validate',path).valid,true);
  const {plan,kernel_calls} = cli('solid','explain',path);
  assert.equal(kernel_calls,0);
  assert.equal(plan.source,manifest.selection_source);
  assert.deepEqual(plan.selectable.pocket,{lineage,lo:[0,0,0],hi:[width,50,6],
    bore:{center:[width-12,15],radius:4}});
  const selections = Object.fromEntries(doc.parameters.history.slice(4).map(f => [f.id,f.op.selection.reference]));
  assert.deepEqual(plan.selections ?? {},selections);
  assert.equal(plan.active.at(-1),'pocket');
  for (const prior of Object.values(report.outputs))
    if (prior.width===width) assert.equal(plan.signature,prior.signature);
  const row = {job,width,signature:plan.signature,design:name+'.json',step:name+'.step',print:name+'.3mf'};
  for (const [format,dest] of [
    ['step',row.step],['3mf',row.print],
  ]) {
    assert.equal(await id('target').inputValue(),'*');
    await id('format').selectOption(format);
    const bytes = readFileSync(await download('export',dest,directName('solid-part',job,format)));
    if (format==='step') {
      assert(bytes.toString('ascii',0,32).includes('ISO-10303-21;'));
      assert(bytes.subarray(-64).toString('ascii').includes('END-ISO-10303-21;'));
    } else assert.equal(bytes.readUInt32LE(0),0x04034b50);
    await ready();
  }
  report.outputs[name] = row;
}

async function enter(name) {
  await p.locator(`#${name}:enabled`).waitFor();
  // Let any deferred Inspector focus from the previous action land first.
  await settle();
  for (let i=0;i<150;i++) {
    if (await p.evaluate(name => document.activeElement?.id===name,name))
      return p.keyboard.press('Enter');
    await p.keyboard.press('Tab');
  }
  throw Error('Unreachable by Tab: '+name);
}
async function choice(member) {
  const status = p.locator(`#pick-choice[data-member="${member}"]`);
  await status.waitFor();
  if (member) assert.match(await status.innerText(),new RegExp(`\\b${member}\\b`));
  assert.equal(await id('stale-preview').count(),0);
  assert.equal(await id('part-apply').isEnabled(),!!member);
  assert.equal((await engine()).can_export,false);
  assert.deepEqual(await history(),current.h);
}
async function begin(kind,control='select-'+kind) {
  await enter(control);
  await choice('');
  const expected = kind==='edge' ? lineage.corners : lineage.sides;
  const ids = await p.locator('button:is([id^="pick-edge-"],[id^="pick-face-"]):enabled')
    .evaluateAll(nodes => nodes.map(n => n.id));
  assert.deepEqual(ids.sort(),expected.map(x => `pick-${kind}-${x}`).sort());
}
async function inspect(f,initial=false) {
  if (!initial) await click('row-'+f.id);
  const member = Object.values(f.op.selection.reference.member)[0];
  await p.locator(`#saved-selection[data-member="${member}"][data-target="pocket"]`).waitFor();
  assert.equal(await id('row-'+f.id).getAttribute('aria-pressed'),'true');
  assert.equal(await id('part-label').inputValue(),f.label);
}
async function confirm(f,doc,replace=false) {
  const edit = {source:current.manifest.selection_source,id:f.id,...f.op.selection};
  const action = replace ? {reselect:edit} : {select:{...edit,label:f.label}};
  await enter('part-apply');
  await accepted(`${replace ? 'reselect' : 'select'} ${f.id}`,doc,batch(action));
  await inspect(f,true);
}
async function travel(action,doc) {
  await click('part-'+action);
  await accepted(action,doc,action);
}

// Orthographic Front looks along +Y at ab. Aim away from its diagonal.
async function pointerFace() {
  const canvas = p.locator('.stage canvas');
  await id('orientation').selectOption('Front');
  await settle();
  await begin('face');
  await enter('pick-face-bc');
  await choice('bc');
  const {width,height} = await canvas.boundingBox();
  const outside = {x:width*.46,y:height*.15}, inside = {x:width*.46,y:height*.5};
  await canvas.click({position:outside});
  await choice('');
  const miss = await id('pick-choice').innerText();
  assert.match(miss,/no unique face/i);
  await shot('outside');
  await canvas.click({position:inside});
  await choice('ab');
  await shot('pointer-face');
  // The auxiliary cameras stay independent of the main panel and of
  // each other. Only the front panel can see the front support here.
  await id('orientation').selectOption('Top');
  await click('multi');
  await p.waitForFunction(job=>{
    const panels = [...document.querySelectorAll('.stage section')];
    return panels.length===3 && panels.every(el=>JSON.parse(el.dataset.frame||'{}').revision===job);
  },current.job);
  await settle();
  for(const [panel,member] of [['Main view',''],['Front view','ab'],['Top view','']]) {
    const surface = p.locator(`.stage section[aria-label="${panel}"] canvas`);
    const box = await surface.boundingBox();
    await surface.click({position:{x:box.width*.46,y:box.height*.5}});
    await choice(member);
  }
  await click('multi');
  await id('orientation').selectOption('Front');
  await click('projection');
  await settle();
  await canvas.click({position:inside});
  await choice('ab');
  await click('projection');
  await settle();
  report.views = ['main top','auxiliary front','auxiliary top','perspective front'];
  report.events.push({name:'Front',job:current.job,width,height,outside,miss,inside,member:'ab'});
}
async function held(kind,doc) {
  await p.evaluate(kind => { gate.arm = kind; },kind);
  await click('part-apply');
  await p.waitForFunction(() => !!gate.held);
  const {configuration,...info} = await p.evaluate(() => gate.held);
  assert.deepEqual(configuration,doc);
  assert.equal(info.kind,kind);
  assert(info.bytes>0);
  return info;
}
async function unavailable(reason) {
  if (reason==='pending') {
    await id('stale-preview').waitFor();
  } else {
    // The failed worker lost authority but the visible revision is exact.
    assert.equal(reason,'failed');
    await p.locator('#restart:enabled').waitFor();
    assert.equal(await id('stale-preview').count(),0);
    assert.match(await p.locator('body').innerText(),/Worker failed: injected retained worker failure/);
  }
  for (const name of ['select-edge','select-face','export','prepare'])
    assert(await id(name).isDisabled(),name);
  assert.equal(await id('pick-choice').count(),0);
  const e = await engine();
  assert.equal(e.can_export,false);
  assert.equal(e.accepted,current.job);
  const frame = await p.locator('.stage section').evaluate(el => JSON.parse(el.dataset.frame));
  assert.equal(frame.revision,current.job);
  assert.deepEqual(e.manifest,current.manifest);
  return e;
}
async function widen(wide) {
  await click('row-width');
  await id('part-text').fill('100mm');
  const job = await held('build',wide);
  assert.equal(job.worker,job.retained);
  const e = await unavailable('pending');
  assert.equal(e.revision,current.job+1);
  assert.equal(job.revision,e.revision);
  assert.equal((await history()).revision,current.h.revision+1);
  report.events.push({name:'stale preview',job,accepted:e.accepted,status:e.status});
  await shot('stale-preview');
  await p.evaluate(() => gate.release());
  await accepted('width 100',wide,batch({formula:{id:'width',text:'100mm'}}));
}
async function refuseBlind() {
  assert(current.h.undo && current.h.redo);
  await backup('before-refusal');
  await click('row-pocket');
  await id('pocket-depth').selectOption('blind');
  await id('dim-depth').fill('3mm');
  await click('part-apply');
  const alert = id('part-error').filter({hasText:'selection.changed'});
  await alert.waitFor();
  const text = await alert.innerText();
  assert.match(text,/\bs1\b|Selection 1/);
  assert.equal(await id('pocket-depth').inputValue(),'blind');
  assert.deepEqual(await history(),current.h);
  const e = await engine();
  assert.equal(e.revision,current.job);
  assert.equal(e.can_export,false);
  assert.deepEqual(e.manifest,current.manifest);
  report.events.push({name:'blind pocket refused',text,job:current.job,...current.h});
  await shot('refused');
  await click('part-cancel');
  await backup('after-refusal');
}
async function fault(candidate) {
  await backup('before-failure');
  await begin('edge','reselect');
  await enter('pick-edge-b');
  await choice('b');
  const check = await held('display-v1',candidate);
  assert.notEqual(check.worker,check.retained);
  await p.locator('dialog#profile-check:modal').waitFor();
  await p.evaluate(() => gate.fail());
  await p.waitForFunction(() => JSON.parse(document.querySelector('main').dataset.engine).failure==='Worker');
  await p.evaluate(() => gate.release());
  await id('profile-check').waitFor({state:'detached'});
  await p.locator('#part-apply:disabled').waitFor();
  await id('stale-preview').waitFor();
  assert(await id('pick-edge-b').isDisabled());
  assert.deepEqual(await history(),current.h);
  const message = await id('pick-choice').innerText();
  const alert = await id('part-error').innerText();
  assert.match(alert,/changed|stale/i);
  await shot('failed-pick');
  await click('part-cancel');
  const e = await unavailable('failed');
  assert.equal(e.failure,'Worker');
  assert.equal(e.revision,current.job);
  assert.match(e.status,/injected retained worker failure/);
  report.events.push({name:'retained failure during validation',check,message,alert,status:e.status,...current.h});
  await click('restart');
  current.manifest = await built(++current.job);
  assert.deepEqual(current.manifest.configuration,current.doc);
  assert.equal(current.manifest.selection_source,e.manifest.selection_source);
  assert.equal((await engine()).epoch,e.epoch+1);
  await backup('after-restart');
}

async function exercise() {
  await p.addInitScript(intercept);
  await p.goto(url+'&model=solid-part');
  await built(1);
  await id('import').setInputFiles(fixture);
  await accepted('import mount',mount,null,2);
  await click('projects');
  await p.getByRole('button',{name:'New local project',exact:true}).click();
  await p.getByRole('button',{name:'Save locally',exact:true}).click();
  await saved();
  await accepted('local mount',mount);
  await backup('initial');
  await output('mount-80');

  await begin('edge');
  await id('orientation').selectOption('Front');
  await settle();
  const canvas = p.locator('.stage canvas');
  const {width,height} = await canvas.boundingBox();
  const scale = Math.min(width,height)/(1.07*Math.hypot(80,50,6));
  report.edgeHits = [];
  for (const [x,member] of [[.5,'a'],[40,''],[79.5,'b']]) {
    await canvas.click({position:{x:width/2+(x-40)*scale,y:height/2}});
    await choice(member);
    report.edgeHits.push({x,member});
  }
  await enter('pick-edge-a');
  await choice('a');
  await p.keyboard.press('Escape');
  await ready();
  report.events.push({name:'Escape',member:'a',job:current.job,...current.h});
  await begin('face');
  await enter('pick-face-da');
  await choice('da');
  await click('part-cancel');
  await backup('cancelled');
  report.events.push({name:'Cancel',member:'da',job:current.job,...current.h});

  const c = feature('s1','Selection 1',{edge:'c'});
  const narrow = design(80,c), wide = design(100,c);
  await begin('edge');
  await enter('pick-edge-c');
  await choice('c');
  await shot('keyboard-edge');
  await confirm(c,narrow);
  await output('edge-80');
  await widen(wide);
  await inspect(c);
  await shot('edge-100');
  await output('edge-100');
  await travel('undo',narrow);
  await inspect(c);
  await refuseBlind();
  await travel('redo',wide);
  await inspect(c);

  const b = feature('s1','Selection 1',{edge:'b'});
  const changed = design(100,b);
  await fault(changed);
  await inspect(c);
  await begin('edge','reselect');
  await enter('pick-edge-b');
  await choice('b');
  await confirm(b,changed,true);
  await travel('undo',wide);
  await inspect(c);
  await travel('redo',changed);
  await inspect(b);
  const renamed = {...b,label:'Front right corner'};
  await id('part-label').fill(renamed.label);
  await click('part-apply');
  await accepted('rename',design(100,renamed),batch({rename:{id:'s1',label:renamed.label}}));
  await inspect(renamed);
  const front = feature('s2','Selection 2',{face:'ab'});
  const both = design(100,renamed,front);
  await pointerFace();
  await confirm(front,both);
  await output('both-100');
  await inspect(renamed);
  await id('part-output').getByRole('button',{name:'Delete',exact:true}).click();
  await accepted('delete edge',design(100,front),batch({delete:{id:'s1'}}));
  assert.equal(await id('row-s1').count(),0);
  await inspect(front);
  await backup('deleted');
  await travel('undo',both);
  await inspect(renamed);
  await backup('restored');

  const commands = report.states.flatMap(s => s.command ? [s.command] : []);
  write('commands.json',commands);
  report.replay = cli('solid','replay',file('commands.json'),'--source',fixture,'--out',file('replay'));
  assert.equal(report.replay.accepted,commands.length);
  assert.deepEqual(read(file('replay/design.json')),both);
  report.traffic = await p.evaluate(() => gate.jobs);

  // Cold start with a different design; import the actual private backup.
  await p.goto(url+'&model=solid-part');
  await built(1);
  await click('projects');
  await p.getByLabel('Import project',{exact:true}).setInputFiles(file('restored.cadproject.json'));
  await accepted('reopen backup',both,null,2);
  await saved();
  await click('close-projects');
  await inspect(renamed);
  await inspect(front);
  await shot('reopened');
  await backup('reopened',true);
  await output('reopened-100');

  await p.goto(url+'&model=solid-part');
  await built(1);
  await p.evaluate(()=>{ gate.arm='build'; });
  await id('import').setInputFiles(fixture);
  await p.waitForFunction(()=>!!gate.held);
  const other = await p.evaluate(async()=>{
    const bytes = gate.held.bytes;
    const shifted = await gate.shiftBore();
    gate.release();
    return {...shifted,originalBytes:bytes};
  });
  await built(2);
  const {manifest} = await engine();
  assert.deepEqual(manifest.configuration,mount);
  const shifted = structuredClone(mount);
  shifted.parameters.parameters.find(x=>x.id==='y').expr.literal.value=22;
  assert.deepEqual(other.configuration,shifted);
  assert.notEqual(other.selection_source,manifest.selection_source);
  assert.deepEqual(other.bounds,manifest.parts[0].bounds);
  assert.equal(other.originalBytes,other.bytes);
  for (const kind of ['edge','face']) await p.locator(`#select-${kind}:disabled`).waitFor();
  report.substitution = other;
}

try {
  await exercise();
  assert.equal(downloads,Object.keys(report.downloads).length);
  assert.deepEqual(errors,[]);
  report.pass = true;
  console.log('M9.6 selection passed',report.browser,dir);
} catch (error) {
  report.failure = String(error.stack);
  report.url = p.url();
  report.expected = current;
  report.text = await p.locator('body').innerText({timeout:2000}).catch(() => '');
  report.engine = await engine().catch(() => null);
  report.history = await history().catch(() => null);
  report.gate = await p.evaluate(() => ({jobs:gate.jobs,held:gate.held})).catch(() => null);
  await p.screenshot({path:file('error.png'),timeout:3000}).catch(() => {});
  throw error;
} finally {
  await browser.close();
  server.close();
  write('selection9.json',report);
}
