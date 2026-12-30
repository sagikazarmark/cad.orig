// DIST=site CAD=/path/to/cad node scripts/profiles9.mjs FRESH_DIR
// All designs and manufacturing files come from Studio downloads. The native
// CLI checks the saved sketches; independent readers can use profiles9.json.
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
const cli = (...args) => JSON.parse(execFileSync(CAD,['--json',...args],{timeout:30000}));
const fixture = fileURLToPath(new URL('../examples/sketch/mount.json',import.meta.url));
const mount = read(fixture);
const mm = value => ({literal:{value,unit:'mm'}});
const depth = (id,symbol,value) => ({id,symbol,label:symbol,expr:mm(value)});
const solid = id => ({id,role:'solid'});
const sketch = id => ({id,role:'sketch'});
const feature = (id,label,op) => ({id,label,suppressed:false,op});
const rectangle = w => [[0,0],[w,0],[w,50],[0,50]];
const area = 16*Math.PI;
const volume = (kind,w) => w*50*6 + area*({plate:0,boss:3,through:-6,blind:-3}[kind]);

const server = await serve(DIST);
const {page:p,browser,errors} = await session({noGpu:true});
const url = server.root+'/cad-studio/?parts&debug';
const report = {pass:false,browser:browser.version(),errors,states:[],refusals:[],
  downloads:{},backups:{},outputs:{}};
const byId = id => p.locator('#'+id);
const click = id => byId(id).click();
const button = name => p.getByRole('button',{name,exact:true});
const engine = () => p.locator('main').evaluate(el => JSON.parse(el.dataset.engine));
const history = () => p.locator('.inputs').evaluate(({dataset:d}) => ({
  revision:+d.revision,undo:+d.undo,redo:+d.redo,command:JSON.parse(d.command || 'null'),
}));
const saved = () => p.waitForFunction(() => document.querySelector('#save-status')?.textContent==='Saved locally');
const shot = name => p.screenshot({path:file(name+'.png')});
let project, current;
let downloads = 0;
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

// Apply may still be staging while the old job is ready. Both counters must
// reach their exact destinations, including on undo, redo and document opens.
async function ready() {
  const {job,revision,design} = current;
  await p.waitForFunction(({job,revision}) => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
    return document.querySelector('.inputs')?.dataset.revision===String(revision) &&
      e.revision===job && e.accepted===job && e.manifest?.revision===job && e.can_export &&
      e.manifest.configuration.model==='solid-part' && document.querySelector('#export:enabled') &&
      document.querySelector('#prepare:enabled') && document.querySelector('#save:enabled') &&
      !document.querySelector('header[inert]');
  },{job,revision},{timeout:20000});
  const {manifest} = await engine();
  assert.deepEqual(manifest.configuration,design);
  assert.equal(manifest.parts.length,1);
  assert.equal(manifest.parts[0].id,'root');
  assert.equal(manifest.parts[0].reference,false);
  return manifest;
}

async function accepted(name,design,expectedVolume,action=null,job=current.job+1) {
  const prev = current;
  current = {job,design,revision:action ? prev.revision+1 : 0};
  const manifest = await ready();
  const h = await history();
  const undo = action ? prev.undo+(action==='undo' ? -1 : 1) : 0;
  const redo = action==='undo' ? prev.redo+1 : action==='redo' ? prev.redo-1 : 0;
  assert.deepEqual(h,{revision:current.revision,undo,redo,
    command:action ? {expected_revision:prev.revision,action} : null});
  Object.assign(current,h);
  const actual = manifest.parts[0].volume_mm3;
  assert(Math.abs(actual-expectedVolume)<=0.001,`${name}: ${actual} vs ${expectedVolume} mm³`);
  if (project && action) {
    project.documents[0].revision++;
    project.documents[0].design = design;
  }
  report.states.push({name,job,...h,root:design.parameters.root.id,volume_mm3:actual});
}

async function download(id,name,suggested) {
  assert(!Object.hasOwn(report.downloads,name),name);
  const [dl] = await Promise.all([p.waitForEvent('download'),click(id)]);
  suggested=checkName(dl,suggested);
  await dl.saveAs(file(name));
  report.downloads[name] = suggested;
  return file(name);
}
async function save(name) {
  await ready();
  const expected=project ? new RegExp(`^mount---r${project.documents[0].revision}-[a-f0-9]{8}\\.json$`) :
    name==='reopened' ? 'through-100.json' : 'solid-part.json';
  const path = await download('save',name+'.json',expected);
  assert.deepEqual(read(path),current.design);
  assert.equal(cli('validate',path).valid,true);
  const {plan,kernel_calls} = cli('solid','explain',path);
  assert.equal(kernel_calls,0);
  assert.equal(plan.active.at(-1),current.design.parameters.root.id);
  return plan;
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
    assert.deepEqual(copy.documents[0].design,current.design);
    project = copy;
  } else {
    assert.deepEqual(copy,project,name);
  }
  report.backups[name] = {file:target,revision:copy.documents[0].revision,job:current.job};
}

// Only Tab, typing and native keyboard activation in the blank-part tour.
async function tabTo(id) {
  await byId(id).waitFor();
  for (let i=0;i<130;i++) {
    if (await p.evaluate(id => document.activeElement?.id===id,id)) return;
    await p.keyboard.press('Tab');
  }
  throw Error('Unreachable by Tab: '+id);
}
async function enter(id) {
  await tabTo(id);
  await p.keyboard.press('Enter');
}
async function type(id,value) {
  await tabTo(id);
  await p.keyboard.press('Control+a');
  await p.keyboard.type(String(value));
  assert.equal(await byId(id).inputValue(),String(value));
}
async function choose(id,value) {
  await tabTo(id);
  const index = await byId(id).evaluate((el,v) => [...el.options].findIndex(o => !o.disabled && o.value===v),value);
  assert(index>=0,`${id}: ${value} unavailable`);
  await p.keyboard.press('Space');
  await p.keyboard.press('Home');
  for (let i=0;i<index;i++) await p.keyboard.press('ArrowDown');
  await p.keyboard.press('Enter');
  assert.equal(await byId(id).inputValue(),value);
}
async function draw(tool,fields,freedom) {
  await enter('new-sketch');
  await p.locator('dialog#drawing:modal').waitFor();
  await byId('drawing-plane').waitFor();
  assert.equal(await byId('sketch-plane').inputValue(),'xy');
  await enter('draw-'+tool);
  for (const [k,v] of Object.entries(fields)) await type('draw-'+k,v);
  await enter('draw-add');
  await p.locator('#draw-contour[data-code="closed"]').waitFor();
  await p.locator(`#draw-solve[data-code="solved"][data-freedom="${freedom}"]`).waitFor();
  await enter('draw-finish');
  await byId('drawing').waitFor({state:'hidden'});
}
const batch = (...edits) => ({batch:{edits}});
const formula = (id,text) => batch({formula:{id,text}});
async function blank() {
  await p.goto(url+'&new');
  await draw('rectangle',{u:0,v:0,u2:80,v2:50},4);
  await byId('add-extrude').waitFor();
  assert.equal((await engine()).revision,0);
  assert.equal(await byId('export').count(),0);
  await enter('add-extrude');
  assert(await byId('port-0').isDisabled());
  assert.equal(await byId('port-0').inputValue(),'s1');
  assert.equal(await byId('profile').inputValue(),'sr1');
  assert(await byId('part-apply').isEnabled());
  await type('dim-depth','6mm');
  await p.locator('.new-solid [role=status]').filter({hasText:'6 mm along +Z'}).waitFor();
  await shot('staged');
  await enter('part-apply');
  const outline = feature('s1','Sketch 1',{sketch:{
    plane:'xy',points:rectangle(80).map(([u,v],i) => ({id:'sp'+(i+1),u,v})),
    lines:[1,2,3,4].map(i => ({id:'sl'+i,start:'sp'+i,end:'sp'+(i%4+1),construction:false})),
    circles:[],constraints:[1,2,3,4].map(i=>({id:`sk${i}`,rule:{[i%2?'horizontal':'vertical']:{line:`sl${i}`}}})),
    profiles:[{id:'sr1',edges:['sl1','sl2','sl3','sl4']}],
  }});
  const plate = feature('f1','Extrude 1',{extrude:{
    sketch:sketch('s1'),profile:'sr1',direction:'positive',depth:'p1',
  }});
  const stock = {...mount,parameters:{parameters:[depth('p1','depth',6)],history:[outline,plate],root:solid('f1')}};
  await accepted('first solid',stock,24000,null,1);
  await draw('circle',{u:68,v:15,radius:4},3);
  const bore = feature('s2','Sketch 2',{sketch:{
    plane:'xy',points:[{id:'sp5',u:68,v:15}],lines:[],constraints:[],
    circles:[{id:'sc1',center:'sp5',radius:4,construction:false}],profiles:[{id:'sr2',edges:['sc1']}],
  }});
  const drawn = structuredClone(stock);
  drawn.parameters.history.push(bore);
  await accepted('circle',drawn,24000,batch({insert:{feature:bore}}));
  await enter('sketch-pocket');
  assert.equal(await byId('port-0').inputValue(),'f1');
  assert.equal(await byId('port-1').inputValue(),'s2');
  assert.equal(await byId('direction').inputValue(),'negative');
  assert.equal(await byId('pocket-depth').inputValue(),'blind');
  await choose('profile','sr2');
  await type('dim-depth','2mm');
  await choose('pocket-depth','through_all');
  await byId('dim-depth').waitFor({state:'detached'});
  await choose('pocket-depth','blind');
  assert.equal(await byId('dim-depth').inputValue(),'2mm');
  await enter('part-apply');
  const cut = feature('f2','Pocket 2',{pocket:{
    target:solid('f1'),sketch:sketch('s2'),profile:'sr2',direction:'negative',depth:{blind:'p2'},
  }});
  const parameter = depth('p2','depth2',2);
  const blind = structuredClone(drawn);
  blind.parameters.parameters.push(parameter);
  blind.parameters.history.push(cut);
  blind.parameters.root = solid('f2');
  await accepted('blind 2',blind,24000-2*area,batch({add:{parameter}},{insert:{feature:cut}},{root:{source:solid('f2')}}));
  await type('dim-depth','3mm');
  await enter('part-apply');
  const deeper = structuredClone(blind);
  deeper.parameters.parameters[1].expr = mm(3);
  await accepted('blind 3',deeper,volume('blind',80),formula('p2','3mm'));
  await choose('pocket-depth','through_all');
  await byId('dim-depth').waitFor({state:'detached'});
  await enter('part-apply');
  const through = structuredClone(deeper);
  const op = through.parameters.history[3].op;
  op.pocket.depth = 'through_all';
  await accepted('through',through,volume('through',80),batch({properties:{id:'f2',op}}));
  await enter('part-undo');
  await accepted('undo extent',deeper,volume('blind',80),'undo');
  assert.equal(await byId('pocket-depth').inputValue(),'blind');
  await enter('part-redo');
  await accepted('redo extent',through,volume('through',80),'redo');
  assert.equal(await byId('pocket-depth').inputValue(),'through_all');
  await shot('keyboard');
  await save('keyboard');
}

async function artifact(name,format,target) {
  const suffix = format==='manifest' ? 'manifest.json' : format;
  const filename = `${name}.${suffix}`;
  await ready();
  assert(await byId('target').isHidden());
  await byId('format').selectOption(format);
  assert.equal(await byId('target').inputValue(),target);
  assert.equal(await byId('format').inputValue(),format);
  const path = await download('export',filename,directName('solid-part',current.job,format,target==='root'?'-root':''));
  await ready();
  const bytes = readFileSync(path);
  if (format==='step') {
    assert(bytes.toString('ascii',0,32).includes('ISO-10303-21;'));
    assert(bytes.subarray(-64).toString('ascii').includes('END-ISO-10303-21;'));
  } else if (format==='3mf') {
    assert.equal(bytes.readUInt32LE(0),0x04034b50);
  } else {
    const m = read(path);
    assert.equal(m.revision,current.job);
    assert.deepEqual(m.configuration,current.design);
    assert.deepEqual(m.export.build.map(item => item.part),['root']);
    assert.equal(m.export.units['3mf'],'mm');
  }
  return filename;
}

async function output(kind,width) {
  const name = `${kind}-${width}`, root = current.design.parameters.root.id;
  const plan = await save(name);
  const {outline,bore} = plan.solutions;
  for (const s of [outline,bore]) {
    assert.equal(s.freedom,0);
    assert(s.residual_mm>=0 && s.residual_mm<=1e-7);
    assert.deepEqual(s.redundant,[]);
  }
  assert.deepEqual(outline.sketch.points.map(({u,v}) => [u,v]),rectangle(width));
  const center = [width-12,15];
  assert.deepEqual(bore.sketch.points.map(({u,v}) => [u,v]),[[0,0],center]);
  assert.equal(bore.sketch.circles[0].radius,4);
  const extrusion = plan.extrusions[root];
  assert.deepEqual(extrusion.stock,{boundary:{rectangle:{lo:[0,0],hi:[width,50]}},range:[0,6]});
  const range = {through:[-1,7],blind:[3,7],boss:[3,9]}[kind];
  assert.deepEqual(extrusion.tool,range ? {boundary:{circle:{center,radius:4}},range} : null);
  assert(Math.abs(extrusion.volume_mm3-volume(kind,width))<=0.001);
  const row = {kind,width,root,job:current.job,design:name+'.json',volume_mm3:volume(kind,width)};
  row.step = await artifact(name,'step','*');
  if (kind==='plate' || kind==='through') {
    row.print = await artifact(name,'3mf','*');
    row.repeat = await artifact(name+'-repeat','3mf','*');
    assert(readFileSync(file(row.repeat)).equals(readFileSync(file(row.print))));
    row.manifest = await artifact(name,'manifest','*');
  }
  report.outputs[name] = row;
}

async function resize(width,kind,timing) {
  const doc = structuredClone(current.design);
  doc.parameters.parameters.find(x => x.id==='width').expr = mm(width);
  await click('row-width');
  if (timing) await byId('part-text').evaluate((input,{revision,width}) => {
    const main = document.querySelector('main');
    window.widthSample = null;
    input.addEventListener('input',() => {
      const start = performance.now();
      const observer = new MutationObserver(() => {
        const e = JSON.parse(main.dataset.engine);
        if (!e.can_export || e.revision!==revision || e.accepted!==revision || e.manifest.revision!==revision) return;
        const param = e.manifest.configuration.parameters.parameters.find(p => p.id==='width');
        if (param.expr.literal.value!==width) return;
        window.widthSample = {width,revision,ms:performance.now()-start};
        observer.disconnect();
      });
      observer.observe(main,{attributes:true,attributeFilter:['data-engine']});
    },{once:true,capture:true});
  },{revision:current.job+1,width});
  await byId('part-text').fill(width+'mm');
  await click('part-apply');
  await accepted(`${kind} ${width}`,doc,volume(kind,width),formula('width',width+'mm'));
  if (timing) {
    const sample = await p.evaluate(() => window.widthSample);
    assert(sample && sample.ms>0);
    timing.push(sample);
  }
  return doc;
}

async function refuse(row,input,value,code) {
  const manifest = await ready(), before = await history();
  assert(before.undo>0 && before.redo>0);
  await click('row-'+row);
  await byId(input).fill(value);
  await click('part-apply');
  const alert = p.locator('#part-output [role=alert]').filter({hasText:code}).first();
  await alert.waitFor();
  await p.waitForFunction(code => {
    const alert = [...document.querySelectorAll('#part-output [role=alert]')].find(el => el.innerText.includes(code));
    if (!alert) return false;
    const {x,y,width,height} = alert.getBoundingClientRect();
    return alert.contains(document.elementFromPoint(x+width/2,y+height/2));
  },code,{timeout:3000});
  report.refusals.push({code,text:await alert.innerText(),...before});
  assert.equal(await byId(input).inputValue(),value);
  const e = await engine();
  assert.equal(e.can_export,false);
  assert.equal(e.revision,current.job);
  assert.equal(e.accepted,current.job);
  assert.deepEqual(e.manifest,manifest);
  assert.deepEqual(await history(),before);
  for (const id of ['export','prepare']) assert(await byId(id).isDisabled(),id);
  assert(await byId('save').evaluate(el => el.disabled || !!el.closest('[inert]')));
  await shot(code);
  await click('part-cancel');
  assert.deepEqual(await ready(),manifest);
  assert.deepEqual(await history(),before);
  await backup('after-'+code);
}

async function constrained() {
  await byId('import').setInputFiles(fixture);
  await accepted('import mount',mount,volume('through',80));
  await click('projects');
  await button('New local project').click();
  await button('Save locally').click();
  await saved();
  await accepted('local mount',mount,volume('through',80));
  await backup('mount-80');
  await output('through',80);
  const wide = await resize(100,'through');
  await output('through',100);
  await backup('mount-100');
  await shot('wide');

  // Cold restore starts the default model at r1, then opens the project at r2.
  await p.goto(url);
  await saved();
  await accepted('reopened project',wide,volume('through',100),null,2);
  await backup('reopened');
  await click('row-pocket');
  assert.equal(await byId('pocket-depth').inputValue(),'through_all');
  await byId('pocket-depth').selectOption('blind');
  await byId('dim-depth').fill('3mm');
  await click('part-apply');
  const blind = structuredClone(wide);
  const parameter = depth('p1','depth2',3);
  blind.parameters.parameters.push(parameter);
  const op = blind.parameters.history.find(f => f.id==='pocket').op;
  op.pocket.depth = {blind:'p1'};
  await accepted('blind 100',blind,volume('blind',100),batch({add:{parameter}},{properties:{id:'pocket',op}}));
  await output('blind',100);
  const narrow = await resize(80,'blind');
  await click('part-undo');
  await accepted('undo width',blind,volume('blind',100),'undo');
  await backup('before-refusals');
  await refuse('pocket','dim-depth','6mm','profile.floor');
  await refuse('dia','part-text','24mm','profile.clearance');
  // Check the contents of both stacks as well as their unchanged lengths.
  await click('part-undo');
  await accepted('undo after refusals',wide,volume('through',100),'undo');
  await click('part-redo');
  await accepted('redo blind depth',blind,volume('blind',100),'redo');
  await click('part-redo');
  await accepted('redo width',narrow,volume('blind',80),'redo');
  await backup('after-redo');
  await output('blind',80);

  await click('row-plate');
  await button('Set output').click();
  const plate = structuredClone(narrow);
  plate.parameters.root = solid('plate');
  await accepted('plate 80',plate,volume('plate',80),batch({root:{source:solid('plate')}}));
  // Selecting the inactive pocket must not redirect either export.
  await click('row-pocket');
  await output('plate',80);
  const stock = await resize(100,'plate');
  await output('plate',100);
  await click('row-bore');
  await click('sketch-additive');
  assert.equal(await byId('port-0').inputValue(),'plate');
  assert.equal(await byId('port-1').inputValue(),'bore');
  await byId('profile').selectOption('cutout');
  await byId('dim-depth').fill('depth2');
  await click('part-apply');
  const boss = structuredClone(stock);
  const added = feature('f1','Additive 1',{additive:{
    target:solid('plate'),sketch:sketch('bore'),profile:'cutout',direction:'positive',depth:'p1',
  }});
  boss.parameters.history.push(added);
  boss.parameters.root = solid('f1');
  await accepted('boss 100',boss,volume('boss',100),batch({insert:{feature:added}},{root:{source:solid('f1')}}));
  await output('boss',100);
  await resize(80,'boss');
  await output('boss',80);
  await backup('boss-80');

  // Reopen the actual design download independently of local project restore.
  await saved();
  await p.goto(url+'&model=solid-part');
  await p.waitForFunction(() => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
    return e.can_export && e.revision===1 && e.accepted===1 && e.manifest?.revision===1;
  });
  await byId('import').setInputFiles(file('through-100.json'));
  await accepted('reopened JSON',wide,volume('through',100),null,2);
  project = null;
  await save('reopened');
  const samples = [];
  await resize(80,'through',samples);
  const warmup = samples.shift();
  for (let i=0;i<11;i++) await resize(i%2 ? 80 : 100,'through',samples);
  const median_ms = samples.map(s => s.ms).sort((a,b) => a-b)[5];
  report.timing = {warmup,samples,median_ms};
  assert(median_ms<=250,`Plate preview median ${median_ms} ms exceeds 250 ms`);
}

try {
  await blank();
  await constrained();
  assert.equal(downloads,Object.keys(report.downloads).length);
  assert.deepEqual(errors,[]);
  report.pass = true;
  console.log('M9.4 profiles passed',report.browser,dir,report.outputs);
} catch (error) {
  report.failure = String(error.stack);
  report.url = p.url();
  report.text = await p.locator('body').innerText({timeout:2000}).catch(() => '');
  report.expected = current;
  report.engine = await p.evaluate(() => JSON.parse(document.querySelector('main')?.dataset.engine || 'null')).catch(() => null);
  await p.screenshot({path:file('error.png'),timeout:3000}).catch(() => {});
  throw error;
} finally {
  await browser.close();
  server.close();
  writeFileSync(file('profiles9.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
}
