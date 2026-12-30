// DIST=site CAD=/path/to/cad node scripts/revolve9.mjs FRESH_DIR
// Keep Studio's actual Save and STEP downloads for the independent readers.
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
const cli = (...args) => JSON.parse(execFileSync(CAD,['--json',...args],{timeout:30000}));
const fixture = fileURLToPath(new URL('../examples/sketch/bushing.json',import.meta.url));
const bushing = read(fixture);
const wall = r => [[4,0],[10,0],[10,5],[r,5],[r,20],[4,20]];
const spindle = [[0,0],[0,20]];
const volume = (r,angle) => Math.PI*((100-16)*5+(r*r-16)*15)*Math.abs(angle)/360;
const batch = (...edits) => ({batch:{edits}});
const formula = (id,text) => batch({formula:{id,text}});

// Keep the authored seeds at R7 even when the solution moves to R8.
function design(radius,angle) {
  const doc = structuredClone(bushing);
  const {parameters,history} = doc.parameters;
  parameters.find(p => p.id==='radius').expr.literal.value = radius;
  parameters.find(p => p.id==='sweep').expr.literal.value = Math.abs(angle);
  history.find(f => f.id==='bushing').op.revolve.direction = angle<0 ? 'negative' : 'positive';
  return doc;
}

const server = await serve(DIST);
const {page:p,browser,errors} = await session({noGpu:true});
const url = server.root+'/cad-studio/?parts&debug';
const report = {pass:false,browser:browser.version(),errors,states:[],refusals:[],
  downloads:{},backups:{},outputs:{},timing:{budget_ms:250,samples:[],median_ms:null}};
const byId = id => p.locator('#'+id);
const click = id => byId(id).click();
const engine = () => p.locator('main').evaluate(el => JSON.parse(el.dataset.engine));
const history = () => p.locator('.inputs').evaluate(({dataset:d}) => ({
  revision:+d.revision,undo:+d.undo,redo:+d.redo,command:JSON.parse(d.command || 'null'),
}));
const saved = () => p.waitForFunction(() => document.querySelector('#save-status')?.textContent==='Saved locally');
const shot = name => p.screenshot({path:file(name+'.png')});
let current, project, downloads = 0;
p.on('download',() => downloads++);
p.on('dialog',d => {
  const text = d.message();
  if (d.type()==='prompt' && ['Project name','First document'].includes(text))
    return d.accept(d.defaultValue());
  if (d.type()==='confirm' && /^(Replace this generator|Save locally in this profile|Discard these sketch changes)/.test(text))
    return d.accept();
  errors.push(`Unexpected ${d.type()}: ${text}`);
  return d.dismiss();
});

// A staged proposal can leave the old preview ready. Require the exact job,
// document revision, receipt and source before inspecting the result.
async function ready() {
  const {job,h,doc} = current;
  await p.waitForFunction(({job,revision}) => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
    return document.querySelector('.inputs')?.dataset.revision===String(revision) &&
      e.revision===job && e.accepted===job && e.manifest?.revision===job && e.can_export &&
      e.manifest.configuration.model==='solid-part' && document.querySelector('#export:enabled') &&
      document.querySelector('#prepare:enabled') && document.querySelector('#save:enabled') &&
      !document.querySelector('header[inert]');
  },{job,revision:h.revision},{timeout:20000});
  assert.deepEqual(await history(),h);
  const {manifest} = await engine();
  assert.deepEqual(manifest.configuration,doc);
  return manifest;
}

async function accepted(name,radius,angle,action=null,job=current.job+1,doc=design(radius,angle)) {
  const prev = current?.h;
  const h = action ? {
    revision:prev.revision+1,undo:prev.undo+(action==='undo' ? -1 : 1),
    redo:action==='undo' ? prev.redo+1 : action==='redo' ? prev.redo-1 : 0,
    command:{expected_revision:prev.revision,action},
  } : {revision:0,undo:0,redo:0,command:null};
  current = {name,radius,angle,job,doc,h};
  const {parts} = await ready();
  assert.equal(parts.length,1);
  const {id,reference,volume_mm3,bounds} = parts[0];
  assert.equal(id,'root');
  assert.equal(reference,false);
  assert(Math.abs(volume_mm3-volume(radius,angle))<=.001,`${name}: ${volume_mm3} mm³`);
  // Volume alone cannot distinguish the two quarter turns about +Z.
  if (Math.abs(angle)===90) {
    const [[x0,y0],[x1,y1]] = bounds;
    assert(Math.abs(x0)<.001 && Math.abs(x1-10)<.001,`${name}: X bounds ${x0}, ${x1}`);
    const [lo,hi] = angle>0 ? [0,10] : [-10,0];
    assert(Math.abs(y0-lo)<.001 && Math.abs(y1-hi)<.001,`${name}: Y bounds ${y0}, ${y1}`);
  }
  if (project && action) {
    project.documents[0].revision++;
    project.documents[0].design = doc;
  }
  report.states.push({name,job,...h,radius,angle,volume_mm3,bounds});
}

async function download(id,name,suggested) {
  assert(!Object.hasOwn(report.downloads,name),name);
  const [dl] = await Promise.all([p.waitForEvent('download'),click(id)]);
  suggested=checkName(dl,suggested);
  await dl.saveAs(file(name));
  report.downloads[name] = suggested;
  return file(name);
}
async function backup(name) {
  await ready();
  await saved();
  await click('projects');
  const target = name+'.cadproject.json';
  const copy = read(await download('backup',target,backupName));
  await click('close-projects');
  if (!project) {
    assert.equal(copy.documents.length,1);
    assert.equal(copy.active,copy.documents[0].id);
    assert.equal(copy.documents[0].revision,1);
    assert.deepEqual(copy.documents[0].design,current.doc);
    project = copy;
  } else {
    assert.deepEqual(copy,project,name);
  }
  report.backups[name] = {file:target,revision:copy.documents[0].revision,job:current.job};
}
async function save(name) {
  await ready();
  const {doc,radius,angle} = current;
  const expected=project ? new RegExp(`^bushing---r${project.documents[0].revision}-[a-f0-9]{8}\\.json$`) :
    name==='final' ? '8-90.json' : 'solid-part.json';
  const path = await download('save',name+'.json',expected);
  assert.deepEqual(read(path),doc);
  assert.equal(cli('validate',path).valid,true);
  const {plan,kernel_calls} = cli('solid','explain',path);
  assert.equal(kernel_calls,0);
  const root = doc.parameters.root.id;
  assert.equal(plan.active.at(-1),root);
  const {volume_mm3,...resolved} = plan.revolves[root];
  assert.deepEqual(resolved,{bore:4,flange:10,upper:radius,bottom:0,shoulder:5,top:20,angle});
  assert(Math.abs(volume_mm3-volume(radius,angle))<=.001);
  const drawn = root==='f1';
  const s = plan.solutions[drawn ? 's1' : 'section'];
  assert.equal(s.freedom,drawn ? 16 : 0);
  assert(s.residual_mm>=0 && s.residual_mm<=1e-7);
  assert.deepEqual(s.redundant,[]);
  assert.deepEqual(s.sketch.points.map(({u,v}) => [u,v]),
    drawn ? [...wall(radius),...spindle] : [...spindle,...wall(radius)]);
  return name+'.json';
}
async function step(name) {
  await ready();
  assert.equal(await byId('target').inputValue(),'*');
  await byId('format').selectOption('step');
  const path = await download('export',name+'.step',directName('solid-part',current.job,'step'));
  const bytes = readFileSync(path);
  assert(bytes.toString('ascii',0,32).includes('ISO-10303-21;'));
  assert(bytes.subarray(-64).toString('ascii').includes('END-ISO-10303-21;'));
  await ready();
  return name+'.step';
}
async function output() {
  const key = `${current.radius}-${current.angle}`;
  report.outputs[key] = {design:await save(key),step:await step(key)};
}

async function chooseProfile(source,profile,axis) {
  assert.equal(await byId('port-0').inputValue(),source);
  assert.equal(await byId('direction').inputValue(),'positive');
  assert.equal(await byId('dim-angle').inputValue(),'360deg');
  assert.equal(await byId('profile').inputValue(),profile);
  assert.equal(await byId('revolve-axis').inputValue(),'');
  assert.deepEqual(await byId('revolve-axis').evaluate(el =>
    [...el.options].filter(o => o.value && !o.disabled).map(o => o.value)),[axis]);
  assert(await byId('part-apply').isDisabled());
  await byId('revolve-axis').selectOption(axis);
  assert.equal(await byId('profile').inputValue(),profile);
  assert.equal(await byId('revolve-axis').inputValue(),axis);
  await p.locator('#part-apply:enabled').waitFor();
}

async function line(a,b,construction=false) {
  await click('draw-line');
  await byId('draw-construction').setChecked(construction);
  for (const [i,value] of [...a,...b].entries())
    await byId('draw-'+['u','v','u2','v2'][i]).fill(String(value));
  await click('draw-add');
}
async function blank() {
  await p.goto(url+'&new');
  await click('new-sketch');
  await p.locator('dialog#drawing:modal').waitFor();
  await byId('sketch-plane').selectOption('xz');
  await p.locator('#drawing-plane[data-axis-u="X"][data-axis-v="Z"][data-normal="-Y"]').waitFor();
  const points = wall(7);
  for (const [i,a] of points.entries()) await line(a,points[(i+1)%6]);
  await p.locator('#draw-contour[data-code="closed"]').waitFor();
  assert.match(await byId('draw-contour').innerText(),/Revolve: .*construction line.*\+Z/);
  await line(...spindle,true);
  await p.locator('#draw-solve[data-code="solved"][data-freedom="16"]').waitFor();
  await p.locator('#draw-contour[data-code="closed"]').waitFor();
  assert.match(await byId('draw-contour').innerText(),/Ready to revolve/);
  await click('draw-fit');
  await shot('section');
  await click('draw-finish');
  await byId('drawing').waitFor({state:'hidden'});
  await click('add-revolve');
  assert(await byId('port-0').isDisabled());
  await chooseProfile('s1','sr1','sl7');
  for (const submit of ['click','enter']) {
    await byId('dim-angle').fill('45deg');
    if (submit==='click') await click('part-apply');
    else {
      await byId('dim-angle').press('Enter');
      if (await p.locator('#review-edit:focus').count()) await byId('part-apply').press('Enter');
    }
    await p.locator('#part-error:focus').waitFor({timeout:3000});
    const alert = byId('part-error');
    assert.match(await alert.innerText(),/revolve.angle.*90.*360/);
    assert(await alert.evaluate(el=>{
      const {x,y,width,height} = el.getBoundingClientRect();
      return el.contains(document.elementFromPoint(x+width/2,y+height/2));
    }));
    assert.equal((await engine()).revision,0);
    assert.equal(await byId('dim-angle').inputValue(),'45deg');
    await byId('dim-angle').fill('360deg');
    await alert.waitFor({state:'detached'});
  }
  await p.locator('.new-solid [role=status]').filter({hasText:/sr1.*\+360°.*\+Z.*sl7/}).waitFor();
  assert.equal((await engine()).revision,0);
  assert.equal(await byId('export').count(),0);
  await shot('staged');
  await click('part-apply');
  const lines = [1,2,3,4,5,6].map(i => ({
    id:'sl'+i,start:'sp'+i,end:'sp'+(i%6+1),construction:false,
  }));
  const sketch = {plane:'xz',points:[...points,...spindle].map(([u,v],i) => ({id:'sp'+(i+1),u,v})),
    lines:[...lines,{id:'sl7',start:'sp7',end:'sp8',construction:true}],
    circles:[],constraints:[],profiles:[{id:'sr1',edges:lines.map(l => l.id)}]};
  const revolve = {sketch:{id:'s1',role:'sketch'},profile:'sr1',axis:'sl7',angle:'p1',direction:'positive'};
  const doc = {...bushing,parameters:{
    parameters:[{id:'p1',symbol:'angle',label:'angle',expr:{literal:{value:360,unit:'deg'}}}],
    history:[{id:'s1',label:'Sketch 1',suppressed:false,op:{sketch}},
      {id:'f1',label:'Revolve 1',suppressed:false,op:{revolve}}],
    root:{id:'f1',role:'solid'},
  }};
  await accepted('first revolve',7,360,null,1,doc);
  await save('first');
}

async function inspect() {
  await click('row-bushing');
  assert.equal(await byId('port-0').inputValue(),'section');
  assert.equal(await byId('profile').inputValue(),'wall');
  assert.equal(await byId('revolve-axis').inputValue(),'spindle');
  assert.equal(await byId('direction').inputValue(),current.angle<0 ? 'negative' : 'positive');
  const text = await byId('dim-angle').inputValue();
  assert.match(text,/^\d+(?:\.0+)?deg$/);
  assert.equal(Number(text.slice(0,-3)),Math.abs(current.angle));
}
async function sweep(angle) {
  await inspect();
  const text = angle+'deg';
  await byId('dim-angle').fill(text);
  await click('part-apply');
  await accepted('sweep '+text,current.radius,angle,formula('sweep',text));
}
async function direction(angle) {
  await inspect();
  const {radius} = current;
  const op = design(radius,angle).parameters.history.find(f => f.id==='bushing').op;
  await byId('direction').selectOption(op.revolve.direction);
  await click('part-apply');
  await accepted('turn '+angle,radius,angle,batch({properties:{id:'bushing',op}}));
}
async function travel(action,radius,angle) {
  await click('part-'+action);
  await accepted(`${action} R${radius} ${angle}`,radius,angle,action);
}

// Measure from the real field input through Apply to the worker's accepted
// preview of this radius. Row selection and file checks are outside the timer.
async function resize(radius,timed=false) {
  assert.notEqual(current.radius,radius);
  await click('row-radius');
  if (timed) await byId('part-text').evaluate((input,{revision,radius}) => {
    const main = document.querySelector('main');
    window.radiusSample = null;
    input.addEventListener('input',() => {
      const start = performance.now();
      const observer = new MutationObserver(() => {
        const e = JSON.parse(main.dataset.engine);
        if (!e.can_export || e.revision!==revision || e.accepted!==revision || e.manifest?.revision!==revision) return;
        const param = e.manifest.configuration.parameters.parameters.find(p => p.id==='radius');
        if (param.expr.literal.value!==radius) return;
        window.radiusSample = {radius,revision,ms:performance.now()-start};
        observer.disconnect();
      });
      observer.observe(main,{attributes:true,attributeFilter:['data-engine']});
    },{once:true,capture:true});
  },{revision:current.job+1,radius});
  const text = radius+'mm';
  await byId('part-text').fill(text);
  await click('part-apply');
  await accepted('radius '+text,radius,current.angle,formula('radius',text));
  if (timed) {
    const sample = await p.evaluate(() => window.radiusSample);
    assert(sample && sample.ms>0);
    return sample;
  }
}

async function refusal(scope,code,manifest) {
  const alert = p.locator(scope+' [role=alert]').filter({hasText:code}).first();
  await alert.waitFor();
  await p.waitForFunction(({scope,code}) => {
    const el = [...document.querySelectorAll(scope+' [role=alert]')].find(e=>e.innerText.includes(code));
    if (!el) return false;
    const {x,y,width,height} = el.getBoundingClientRect();
    return el.contains(document.elementFromPoint(x+width/2,y+height/2));
  },{scope,code},{timeout:3000});
  const text = await alert.innerText();
  report.refusals.push({code,text,job:current.job,...current.h});
  await shot(code+'-'+report.refusals.length);
  assert(text.includes('Stepped bushing'),text);
  assert.deepEqual(await history(),current.h);
  const e = await engine();
  assert.equal(e.can_export,false);
  assert.equal(e.revision,current.job);
  assert.equal(e.accepted,current.job);
  assert.deepEqual(e.manifest,manifest);
  for (const id of ['prepare','export']) assert(await byId(id).isDisabled(),id);
  assert(await byId('save').evaluate(el => el.disabled || !!el.closest('[inert]')));
  return text;
}
async function removeAxis(manifest) {
  await click('row-section');
  await click('edit-sketch');
  await p.locator('dialog#drawing:modal').waitFor();
  assert.equal(await byId('sketch-plane').inputValue(),'xz');
  await byId('draw-selection').selectOption('spindle');
  await click('draw-delete');
  await p.locator('#draw-selection option[value="spindle"]').waitFor({state:'detached'});
  await p.locator('#draw-contour[data-code="closed"]').waitFor();
  await p.locator('#draw-solve[data-code="solved"][data-freedom="0"]').waitFor();
  await p.locator('.drawing-properties').evaluate(el=>{el.scrollTop=el.scrollHeight;});
  await click('draw-finish');
  const text = await refusal('#drawing','revolve.axis',manifest);
  assert(await byId('draw-error').evaluate(el=>el===document.activeElement));
  assert.match(text,/spindle/);
  assert.match(text,/restore|select another/i);
  assert.match(text,/construction/i);
  assert.match(text,/\+Z/);
  assert.equal(await p.locator('#draw-selection option[value="spindle"]').count(),0);
  assert(await byId('draw-undo').isEnabled());
}
async function refusals() {
  assert(current.h.undo>0 && current.h.redo>0);
  await backup('before-refusals');
  const manifest = await ready();
  await removeAxis(manifest);
  await click('draw-cancel');
  await byId('drawing').waitFor({state:'hidden'});
  assert.deepEqual(await ready(),manifest);
  await backup('after-axis-cancel');
  await save('after-axis-cancel');
  await step('after-axis-cancel');

  await inspect();
  await byId('dim-angle').fill('45deg');
  await click('part-apply');
  const text = await refusal('#part-output','revolve.angle',manifest);
  await p.locator('#part-error:focus').waitFor({timeout:3000});
  assert.match(text,/90.*360/);
  assert.equal(await byId('dim-angle').inputValue(),'45deg');
  await click('part-cancel');
  assert.deepEqual(await ready(),manifest);
  await backup('after-angle-cancel');
  await step('after-angle-cancel');

  // Repair in the retained drawing. Restoring the identical sketch must be
  // a no-op, even with R8 solved from R7 seeds and redo still available.
  await removeAxis(manifest);
  await click('draw-undo');
  await byId('draw-selection').selectOption('spindle');
  assert.equal(await p.locator('#drawing [role=alert]').count(),0);
  await click('draw-finish');
  await byId('drawing').waitFor({state:'hidden'});
  assert.deepEqual(await ready(),manifest);
  await backup('after-repair');
}

async function constrained() {
  await byId('import').setInputFiles(fixture);
  await accepted('import bushing',7,360);
  await click('projects');
  await p.getByRole('button',{name:'New local project',exact:true}).click();
  await p.getByRole('button',{name:'Save locally',exact:true}).click();
  await saved();
  await accepted('local bushing',7,360);
  await backup('initial');
  await click('row-section');
  await click('sketch-revolve');
  await chooseProfile('section','wall','spindle');
  await click('part-cancel');
  await output();
  await sweep(90);
  await output();
  await direction(-90);
  await save('negative');
  await shot('negative');
  await travel('undo',7,90);
  await travel('redo',7,-90);
  await direction(90);
  await resize(8);
  await output();
  await sweep(360);
  await output();
  await travel('undo',8,90);
  await refusals();
  // Verify the contents of both stacks after the refused edits.
  await travel('undo',7,90);
  await travel('redo',8,90);
  await travel('redo',8,360);
  await backup('recovered');

  // Cold restore opens the default job, then the active local document.
  await p.goto(url);
  await saved();
  await accepted('restored project',8,360,null,2);
  await inspect();
  await backup('restored');
  await save('restored');

  // Reopen the downloaded quarter turn independently of local storage.
  project = null;
  await p.goto(url+'&model=solid-part');
  await p.waitForFunction(() => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
    return e.can_export && e.revision===1 && e.accepted===1 && e.manifest?.revision===1;
  });
  await byId('import').setInputFiles(file(report.outputs['8-90'].design));
  await accepted('reopened JSON',8,90,null,2);
  await inspect();
  const t = report.timing;
  t.warmup = await resize(7,true);
  for (let i=0;i<11;i++) t.samples.push(await resize(i%2 ? 7 : 8,true));
  t.median_ms = t.samples.map(s => s.ms).sort((a,b) => a-b)[5];
  await save('final');
  assert(t.median_ms<=t.budget_ms,`Radius preview median ${t.median_ms} ms exceeds ${t.budget_ms} ms`);
}

try {
  await blank();
  await constrained();
  assert.deepEqual(Object.keys(report.outputs).sort(),['7-360','7-90','8-360','8-90']);
  assert.equal(downloads,Object.keys(report.downloads).length);
  assert.deepEqual(errors,[]);
  report.pass = true;
  console.log('M9.5 revolve passed',report.browser,report.timing.median_ms,'ms median',dir);
} catch (error) {
  report.failure = String(error.stack);
  report.url = p.url();
  report.text = await p.locator('body').innerText({timeout:2000}).catch(() => '');
  report.expected = current;
  report.engine = await engine().catch(() => null);
  await p.screenshot({path:file('error.png'),timeout:3000}).catch(() => {});
  throw error;
} finally {
  await browser.close();
  server.close();
  writeFileSync(file('revolve9.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
}
