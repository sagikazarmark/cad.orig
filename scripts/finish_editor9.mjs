// DIST=site CAD=/path/to/cad node scripts/finish_editor9.mjs FRESH_DIR
// finish_editor9.json.outputs lists the Studio STEP downloads. Dimensions are
// in mm; zero setback means the part has only the fillet.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {serve, session} from './browser05.mjs';

const dir = process.argv[2], {DIST,CAD} = process.env;
assert(dir && DIST && CAD,'Supply DIST, CAD and a fresh results directory');
mkdirSync(dir,{recursive:true});
assert.deepEqual(readdirSync(dir),[],'Use a fresh results directory');
const file = name => join(dir,name);
const read = path => JSON.parse(readFileSync(path,'utf8'));
const write = (name,data) => writeFileSync(file(name),JSON.stringify(data,null,2)+'\n',{flag:'wx'});
const cli = (...args) => JSON.parse(execFileSync(CAD,['--json',...args],{timeout:30000}));
const fixture = fileURLToPath(new URL('../examples/sketch/mount.json',import.meta.url));
const mount = read(fixture);
const solid = id => ({id,role:'solid'});
const mm = value => ({literal:{value,unit:'mm'}});
const batch = edit => ({batch:{edits:[edit]}});
const lineage = {extrusion:'plate',sketch:'outline',profile:'rim',
  corners:['a','b','c','d'],sides:['ab','bc','cd','da'],
  cut:{feature:'pocket',sketch:'bore',profile:'cutout',circle:'hole',center:'center',direction:'negative'}};
const reference = edge => ({lineage,member:{edge}});
const fillet = {edge:'a',selection:'s1',id:'f1',target:'pocket',label:'Fillet',key:'radius',pid:'p1',size:3};
const chamfer = {edge:'c',selection:'s2',id:'f2',target:'f1',label:'Chamfer',key:'setback',pid:'p2',size:2};
const radiusFormula = {binary:{operator:'div',left:{ref:{id:'width'}},right:{literal:{value:20,unit:'scalar'}}}};
const parameter = (doc,id) => doc.parameters.parameters.find(p => p.id===id);
function dimensions(doc) {
  const width = parameter(doc,'width').expr.literal.value, root = doc.parameters.root.id;
  const radius = root==='pocket' ? 0 : (parameter(doc,'p1').expr.literal?.value ?? width/20);
  const setback = root==='f2' ? parameter(doc,'p2').expr.literal.value : 0;
  return {width,radius,setback};
}

// Intercept only a matching, real validation result. The retained build worker
// stays separate, so losing it while the modal is open can invalidate the input.
function intercept() {
  const gate = window.gate = {jobs:[],stopped:[]};
  let serial = 0, owner;
  gate.failOwner = () => owner.dispatchEvent(new ErrorEvent('error',
    {message:'injected retained worker failure',cancelable:true}));
  window.Worker = class extends Worker {
    constructor(...args) {
      super(...args);
      this.id = ++serial;
      this.addEventListener('message',event => {
        const job = this.hold, data = event.data;
        if (!event.isTrusted || !job || data.epoch!==job.epoch ||
            data.revision!==job.revision || data.request!==job.request) return;
        event.stopImmediatePropagation();
        this.hold = null;
        gate.held = {...job,owner:owner.id,bytes:data.bytes.byteLength,
          configuration:JSON.parse(JSON.parse(data.meta).manifest).configuration};
        gate.failCheck = () => this.dispatchEvent(new ErrorEvent('error',
          {message:'injected finish check failure',cancelable:true}));
        gate.release = () => {
          delete gate.release;
          delete gate.failCheck;
          delete gate.held;
          this.dispatchEvent(new MessageEvent('message',{data}));
        };
      },true);
    }
    postMessage(data,...rest) {
      const {kind,epoch,revision,request} = data;
      const job = {worker:this.id,kind,epoch,revision,request};
      gate.jobs.push(job);
      if (kind==='build') owner = this;
      if (kind==='display-v1' && gate.arm) {
        this.hold = job;
        gate.arm = false;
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
const {page:p,browser,errors} = await session({noGpu:true,replaceDesign:true});
const report = {pass:false,browser:browser.version(),errors,states:[],events:[],shots:[],downloads:{},outputs:{}};
const id = name => p.locator('#'+name);
const click = name => id(name).click();
const engine = () => p.locator('main').evaluate(el => JSON.parse(el.dataset.engine));
const history = () => p.locator('.inputs').evaluate(({dataset:d}) => ({
  revision:+d.revision,undo:+d.undo,redo:+d.redo,command:JSON.parse(d.command || 'null'),
}));
const view = p.locator('.stage section[aria-label="Main view"]');
const line = view.locator("svg line[stroke='#ffedac']");
const caption = view.locator('span').filter({hasText:/^Edge [ac]$/});
const settle = () => p.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))));
let current, downloads = 0;
p.on('download',() => downloads++);
async function shot(name) {
  await settle();
  await p.screenshot({path:file(name+'.png'),animations:'disabled'});
  report.shots.push(name+'.png');
}
async function clearEdge() {
  await line.waitFor({state:'detached'});
  await caption.waitFor({state:'detached'});
}
async function built(job) {
  await p.waitForFunction(job => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
    const frame = JSON.parse(document.querySelector('.stage section')?.dataset.frame || '{}');
    return e.revision===job && e.accepted===job && e.manifest?.revision===job && e.can_export &&
      frame.revision===job && document.querySelector('#export:enabled') &&
      document.querySelector('#save:enabled') && document.querySelector('#prepare:enabled') &&
      !document.querySelector('header[inert], #profile-check, #part-apply, #pick-choice');
  },job);
  await clearEdge();
  return (await engine()).manifest;
}
async function ready() {
  assert.deepEqual(await built(current.job),current.manifest);
  assert.deepEqual(await history(),current.h);
}
async function draft() {
  await settle();
  const e = await engine();
  assert.equal(e.can_export,false);
  assert.equal(e.revision,current.job);
  assert.equal(e.accepted,current.job);
  assert.deepEqual(e.manifest,current.manifest);
  assert.deepEqual(await history(),current.h);
  for (const control of ['prepare','export','part-undo','part-redo'])
    assert(await id(control).isDisabled(),control+' during draft');
  assert.equal(downloads,Object.keys(report.downloads).length);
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
  assert.equal(manifest.parts.length,1);
  const {width,radius,setback} = dimensions(doc);
  const {id:part,reference,volume_mm3,bounds} = manifest.parts[0];
  assert.equal(part,'root');
  assert.equal(reference,false);
  const volume = 6*(width*50-16*Math.PI-radius**2*(1-Math.PI/4)-setback**2/2);
  assert(Math.abs(volume_mm3-volume)<=.001,`${name}: ${volume_mm3} vs ${volume} mm³`);

  // Check every pre-command digest against native compilation, including
  // states revisited by undo/redo. A chamfer is terminal (no live pick map).
  const snapshot = `state-${report.states.length}.json`;
  write(snapshot,manifest.configuration);
  const {plan,kernel_calls} = cli('solid','explain',file(snapshot));
  assert.equal(kernel_calls,0);
  assert.match(plan.source,/^[a-f0-9]{64}$/);
  assert.equal(manifest.selection_source,setback ? undefined : plan.source);
  assert.equal(plan.active.at(-1),doc.parameters.root.id);
  assert.deepEqual(plan.selectable.pocket,{lineage,lo:[0,0,0],hi:[width,50,6],
    bore:{center:[width-12,15],radius:4}});
  const picks = doc.parameters.history.filter(f => f.op.selection);
  assert.deepEqual(plan.selections ?? {},Object.fromEntries(picks.map(f => [f.id,f.op.selection.reference])));
  if (radius) {
    const result = plan.finishes[doc.parameters.root.id];
    assert.deepEqual(result.map,plan.selectable.pocket);
    assert.equal(result.radius,radius);
    assert.equal(result.setback,setback || null);
    assert(Math.abs(result.volume_mm3-volume)<=.001);
  }
  const {source,signature} = plan;
  if (action) assert.notEqual(source,current.source,name);
  current = {job,doc,h,manifest,source,signature};
  report.states.push({name,job,...h,snapshot,source,signature,width,radius,setback,volume_mm3,bounds});
}
async function travel(action,doc) {
  await click('part-'+action);
  await accepted(action,doc,action);
}
async function download(control,name,suggested) {
  assert(!Object.hasOwn(report.downloads,name),name);
  const [dl] = await Promise.all([p.waitForEvent('download'),click(control)]);
  assert.equal(dl.suggestedFilename(),suggested);
  await dl.saveAs(file(name));
  report.downloads[name] = suggested;
  return file(name);
}
async function output(name) {
  await ready();
  const {job,doc,source,signature,manifest} = current;
  const design = name+'.json', step = name+'.step';
  const path = await download('save',design,'solid-part.json');
  assert.deepEqual(read(path),doc);
  assert.equal(cli('validate',path).valid,true);
  assert.equal(cli('solid','explain',path).plan.source,source);
  await id('target').selectOption('root');
  await id('format').selectOption('step');
  const bytes = readFileSync(await download('export',step,`solid-part-root-r${job}.step`));
  assert(bytes.toString('ascii',0,32).includes('ISO-10303-21;'));
  assert(bytes.subarray(-64).toString('ascii').includes('END-ISO-10303-21;'));
  report.outputs[name] = {design,step,...dimensions(doc),job,source,signature,volume_mm3:manifest.parts[0].volume_mm3};
  await ready();
}

async function pick(edge,replace=false) {
  await click(replace ? 'reselect' : 'select-edge');
  await p.locator('#pick-choice[data-member=""]').waitFor();
  assert(await id('part-apply').isDisabled());
  await click('pick-edge-'+edge);
  await p.locator(`#pick-choice[data-member="${edge}"]`).waitFor();
  assert.equal(await id('pick-edge-'+edge).getAttribute('aria-pressed'),'true');
  await draft();
}
async function saveEdge(f) {
  const {selection:key,edge} = f, label = 'Selection '+key.slice(1);
  const selection = {target:solid('pocket'),reference:reference(edge)};
  const doc = structuredClone(current.doc);
  doc.parameters.history.push({id:key,label,suppressed:false,op:{selection}});
  await pick(edge);
  await click('part-apply');
  await accepted('select '+edge,doc,batch({select:{source:current.source,id:key,label,...selection}}));
  await p.locator(`#saved-selection[data-member="${edge}"][data-target="pocket"]`).waitFor();
  assert.equal(await id('row-'+key).getAttribute('aria-pressed'),'true');
}
async function details(f) {
  const {edge,target,selection,label} = f;
  const text = await p.locator(`#finish-edge[data-member="${edge}"][data-target="${target}"]`).innerText();
  assert(text.includes(`Edge ${edge} on ${target} · selection ${selection}`),text);
  assert.equal(await id('part-label').inputValue(),label);
}
async function highlight(f) {
  await details(f);
  await draft();
  await caption.waitFor();
  assert.equal(await caption.innerText(),'Edge '+f.edge);
  assert.equal(await caption.evaluate(el => getComputedStyle(el).pointerEvents),'none');
  assert.equal(await view.locator('button[title^="Edge "]').count(),0);
  // A projected vertical SVG line has zero bounding-box width even with
  // a painted stroke. Check its rendered SVG, stroke and endpoints.
  await line.waitFor({state:'attached'});
  assert.equal(await line.count(),1);
  assert(await line.evaluate(el => {
    const style = getComputedStyle(el);
    const box = el.ownerSVGElement.getBoundingClientRect();
    return box.width>0 && box.height>0 && el.checkVisibility({opacityProperty:true,visibilityProperty:true})
      && parseFloat(style.strokeWidth)>=2 && style.stroke!=='none' && Number(style.strokeOpacity)>0;
  }));
  const mark = await line.evaluate(el => {
    const {width,height} = el.ownerSVGElement.viewBox.baseVal;
    const {revision,bounds,triangles} = JSON.parse(el.closest('[data-frame]').dataset.frame);
    const xy = ['x1','y1','x2','y2'].map(k => el[k].baseVal.value);
    return {revision,bounds,triangles,width,height,xy};
  });
  assert.equal(mark.revision,current.job);
  assert(mark.triangles>0);
  // Default fitted orthographic isometric view: right=(1,1,0)/sqrt(2),
  // up=(-1,1,2)/sqrt(6). Both projected endpoints must be on this input.
  const {width:w} = dimensions(current.doc);
  const bounds = mark.bounds.flat();
  assert([0,0,0,w,50,6].every((v,i) => Math.abs(bounds[i]-v)<.01),`Input bounds: ${bounds}`);
  const sign = f.edge==='a' ? -1 : 1;
  const scale = Math.min(mark.width,mark.height)/(1.07*Math.hypot(w,50,6));
  const x = mark.width/2 + scale*sign*(w+50)/Math.sqrt(8);
  const y = mark.height/2 + scale*sign*(w-50)/Math.sqrt(24);
  const dz = scale*6/Math.sqrt(6);
  const expected = [x,y+dz,x,y-dz];
  assert(mark.xy.every((v,i) => Math.abs(v-expected[i])<1),`${f.edge}: ${mark.xy} vs ${expected}`);
  const label = await caption.boundingBox();
  const segment = await line.evaluate(el=>el.getBoundingClientRect().toJSON());
  assert(label.y+label.height < segment.top || label.y > segment.bottom ||
    label.x+label.width < segment.left || label.x > segment.right,'Caption covers selected edge');
  return mark;
}
async function start(f) {
  const button = id('finish-from-'+f.selection);
  assert((await button.innerText()).includes(`${f.label} · Edge ${f.edge}`));
  await button.click();
  const mark = await highlight(f);
  await checkFocus(f);
  assert.equal(await id('dim-'+f.key).inputValue(),f.size+'mm');
  assert(await id('part-apply').isEnabled());
  assert.equal(current.doc.parameters.root.id,f.target);
  report.events.push({name:'highlight '+f.edge,source:current.source,mark});
}
async function checkFocus(f) {
  const field = id('dim-'+f.key);
  await p.waitForFunction(key=>document.activeElement?.id==='dim-'+key,f.key);
  const box = await field.evaluate(input=>{
    const b = input.getBoundingClientRect();
    const actions = document.querySelector('#part-apply').parentElement.getBoundingClientRect();
    const x = b.left+b.width/2;
    return {top:b.top,bottom:b.bottom,actions:actions.top,
      visible:[b.top+3,b.bottom-3].every(y=>document.elementFromPoint(x,y)===input)};
  });
  assert(box.visible && box.bottom < box.actions,`Obscured ${f.key}: ${JSON.stringify(box)}`);
  return box;
}
function proposal(f) {
  const {id,label,pid,key,edge,target,selection,size} = f;
  const parameter = {id:pid,label:key,symbol:key,expr:mm(size)};
  const op = {[label.toLowerCase()]:{target:solid(target),selection:{id:selection,role:'selection'},
    expected:reference(edge),[key]:pid}};
  const doc = structuredClone(current.doc);
  doc.parameters.parameters.push(parameter);
  doc.parameters.history.push({id,label,op,suppressed:false});
  doc.parameters.root = solid(id);
  return {doc,action:batch({finish:{source:current.source,id,label,op,parameter}})};
}
async function finish(f) {
  const {doc,action} = proposal(f);
  await click('part-apply');
  await accepted(f.label,doc,action);
  await details(f);
  assert.match(await id('row-'+f.id).innerText(),/Output/);
  assert.equal(await id('finish-from-'+f.selection).count(),0);
  return doc;
}
async function refused(name,pattern) {
  const alert = id('part-error').filter({hasText:pattern});
  await alert.waitFor();
  await draft();
  report.events.push({name,job:current.job,text:await alert.innerText(),...current.h});
  await shot(name);
}
async function excessive(f) {
  await start(f);
  await shot('edge-'+f.edge);
  const jobs = await p.evaluate(() => gate.jobs.length);
  await id('dim-'+f.key).fill('500mm');
  await click('part-apply');
  await refused('excessive-'+f.key,/finish\.size/);
  assert.equal(await id('dim-'+f.key).inputValue(),'500mm');
  await highlight(f);
  assert.equal(await p.evaluate(() => gate.jobs.length),jobs);
  await click('part-cancel');
  await ready();
}
async function interrupt(f,mode) {
  await p.evaluate(() => { gate.arm = true; });
  await click('part-apply');
  await p.waitForFunction(() => !!gate.held);
  const {configuration,...check} = await p.evaluate(() => gate.held);
  assert.deepEqual(configuration,proposal(f).doc);
  assert.notEqual(check.worker,check.owner);
  assert(check.bytes>0);
  await p.locator('dialog#profile-check:modal').waitFor();
  await highlight(f);
  report.events.push({name:mode,check,job:current.job});
  if (mode==='cancel-check') await shot('checking-fillet');
  if (mode==='owner-failure') {
    const epoch = (await engine()).epoch;
    await p.evaluate(() => gate.failOwner());
    await p.waitForFunction(() => JSON.parse(document.querySelector('main').dataset.engine).failure==='Worker');
    await p.evaluate(() => gate.release());
    await id('profile-check').waitFor({state:'detached'});
    await p.locator('#part-apply:disabled').waitFor();
    await clearEdge();
    await refused(mode,/part changed/i);
    await click('part-cancel');
    await p.locator('#restart:enabled').waitFor();
    for (const name of ['finish-from-'+f.selection,'prepare','export']) assert(await id(name).isDisabled(),name);
    await click('restart');
    const job = current.job+1, manifest = await built(job);
    assert.deepEqual(manifest.configuration,current.doc);
    assert.equal(manifest.selection_source,current.source);
    assert.equal((await engine()).epoch,epoch+1);
    current = {...current,job,manifest};
    await ready();
    return;
  }
  if (mode==='cancel-check') await p.keyboard.press('Escape');
  else await p.evaluate(() => gate.failCheck());
  await id('profile-check').waitFor({state:'detached'});
  const pattern = mode==='cancel-check' ? /Check cancelled/ : /Worker failed: injected finish check failure/;
  await refused(mode,pattern);
  assert(await p.evaluate(w => gate.stopped.includes(w),check.worker));
  assert(!await p.evaluate(w => gate.stopped.includes(w),check.owner));
  // A late successful reply must not publish the proposal or dismiss the error.
  await p.evaluate(() => gate.release());
  await highlight(f);
  assert.match(await id('part-error').innerText(),pattern);
  assert(await id('part-apply').isEnabled());
}
async function formula(pid,text,expr,f) {
  const doc = structuredClone(current.doc);
  parameter(doc,pid).expr = expr;
  await click('row-'+(f ? f.id : pid));
  if (f) await details(f);
  await id(f ? 'dim-'+f.key : 'part-text').fill(text);
  await draft();
  await clearEdge();
  await click('part-apply');
  await accepted(`${pid} = ${text}`,doc,batch({formula:{id:pid,text}}));
  return doc;
}

async function repair() {
  const final = current;
  const pocket = structuredClone(final.doc);
  pocket.parameters.root = solid('pocket');
  const action = name => id('part-output').getByRole('button',{name,exact:true}).click();
  await click('row-pocket');
  await action('Set output');
  await accepted('expose input',pocket,batch({root:{source:solid('pocket')}}));
  await click('row-s1');
  await pick('b',true);
  await click('part-apply');
  await refused('consumed-edge',/finish\.reference/);
  await click('part-cancel');
  await ready();
  const undo = [final.doc,pocket];
  for (const key of ['f2','f1']) {
    const doc = structuredClone(current.doc);
    assert.equal(doc.parameters.history.pop().id,key);
    await click('row-'+key);
    await action('Delete');
    await accepted('remove '+key,doc,batch({delete:{id:key}}));
    undo.push(doc);
  }
  const doc = structuredClone(current.doc);
  const selection = doc.parameters.history.find(row => row.id==='s1').op.selection;
  selection.reference = reference('b');
  await click('row-s1');
  await pick('b',true);
  await click('part-apply');
  await accepted('repair selection',doc,batch({reselect:{id:'s1',source:current.source,...selection}}));
  await p.locator('#saved-selection[data-member="b"]').waitFor();
  assert.equal(await id('finish-from-s1').count(),0);
  await shot('repaired');
  for (const previous of undo.reverse()) await travel('undo',previous);
  assert.equal(current.source,final.source);
}
async function exercise() {
  await p.addInitScript(intercept);
  await p.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');
  await built(1);
  await id('import').setInputFiles(fixture);
  await accepted('import mount',mount,null,2);
  await id('find-operation').fill('chamfer');
  assert.equal(await p.getByText(/No matches\. Clear the search/).count(),0);
  await click('show-finishes');
  await p.waitForFunction(()=>document.activeElement?.id==='edge-finishes');
  await saveEdge(fillet);
  await saveEdge(chamfer);
  const selected = current.doc;
  await excessive(fillet);
  await start(fillet);
  await interrupt(fillet,'cancel-check');
  const rounded = await finish(fillet);
  await shot('fillet-applied');
  await output('fillet-80');
  await travel('undo',selected);
  await travel('redo',rounded);
  await formula('width','100mm',mm(100));
  await output('fillet-100');
  await start(chamfer);
  await shot('edge-c-100');
  await interrupt(chamfer,'owner-failure');
  await travel('undo',rounded);

  await excessive(chamfer);
  await start(chamfer);
  await interrupt(chamfer,'validator-failure');
  const both = await finish(chamfer);
  await shot('chamfer-applied');
  await output('both-80');
  await travel('undo',rounded);
  await travel('redo',both);
  await formula('width','100mm',mm(100));
  await output('both-100');
  await formula('p1','width / 20',radiusFormula,fillet);
  const wide = await formula('p2','3mm',mm(3),chamfer);
  await output('edited-100');
  await formula('width','80mm',mm(80));
  await output('edited-80');
  await travel('undo',wide);
  await repair();
  const commands = report.states.flatMap(s => s.command ? [s.command] : []);
  write('commands.json',commands);
  report.replay = cli('solid','replay',file('commands.json'),'--source',fixture,'--out',file('replay'));
  assert.equal(report.replay.accepted,commands.length);
  assert.deepEqual(read(file('replay/design.json')),wide);
  assert.equal(cli('solid','explain',file('replay/design.json')).plan.source,current.source);
  report.traffic = await p.evaluate(() => ({jobs:gate.jobs,stopped:gate.stopped}));

  // Reopen the actual Studio download with a fresh engine and empty undo stack.
  await p.reload();
  await built(1);
  await id('import').setInputFiles(file(report.outputs['edited-100'].design));
  await accepted('reopen edited part',wide,null,2);
  assert.equal(current.source,report.outputs['edited-100'].source);
  for (const f of [fillet,chamfer]) {
    await click('row-'+f.selection);
    await p.locator(`#saved-selection[data-member="${f.edge}"][data-target="pocket"]`).waitFor();
    await click('row-'+f.id);
    await details(f);
    await clearEdge();
    if (f===fillet) {
      assert.match(await id('dim-radius').inputValue(),/width\s*\/\s*20/);
      assert.match(await id('reading-radius').innerText(),/5 mm/);
    } else assert.match(await id('dim-setback').inputValue(),/^3(?:\.0+)?mm$/);
    await shot('reopened-'+f.key);
  }
  await output('reopened-100');
  // Open the accepted input in a new narrow view. Both the selected
  // edge and focused dimension should be visible before any scrolling.
  await p.setViewportSize({width:390,height:844});
  await p.reload();
  await built(1);
  await id('import').setInputFiles(file(report.outputs['fillet-80'].design));
  await built(2);
  await click('show-inspector');
  await click('finish-from-s2');
  await line.waitFor({state:'attached'});
  await settle();
  report.mobile=await checkFocus(chamfer);
  await shot('mobile-setback');
  await click('part-cancel');
  assert.deepEqual((await built(2)).configuration,rounded);
}

try {
  await exercise();
  assert.equal(downloads,Object.keys(report.downloads).length);
  assert.deepEqual(errors,[]);
  report.pass = true;
  console.log('M9.7 finish editor passed',report.browser,dir);
} catch (error) {
  report.failure = String(error.stack);
  report.url = p.url();
  report.expected = current;
  report.text = await p.locator('body').innerText({timeout:2000}).catch(() => '');
  report.engine = await engine().catch(() => null);
  report.history = await history().catch(() => null);
  report.gate = await p.evaluate(() => ({jobs:gate.jobs,held:gate.held,stopped:gate.stopped})).catch(() => null);
  await p.screenshot({path:file('error.png'),timeout:3000}).catch(() => {});
  throw error;
} finally {
  write('finish_editor9.json',report);
  await browser.close();
  server.close();
}
