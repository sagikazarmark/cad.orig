// DIST=site CAD=/path/to/cad node scripts/driving9.mjs FRESH_DIR
// Exercise the real Studio controls; replay their receipts against the import.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {serve, session} from './browser05.mjs';

const dir = process.argv[2], {DIST, CAD} = process.env;
assert(dir && DIST && CAD, 'Supply DIST, CAD and a fresh results directory');
mkdirSync(dir, {recursive:true});
assert.deepEqual(readdirSync(dir), [], 'Use a fresh results directory');
const file = name => join(dir, name);
const read = path => JSON.parse(readFileSync(path, 'utf8'));
const write = (name, data) => writeFileSync(file(name), JSON.stringify(data,null,2)+'\n', {flag:'wx'});
const cli = (...args) => JSON.parse(execFileSync(CAD, ['--json', ...args], {timeout:30000}));
const mm = value => ({literal:{value,unit:'mm'}});
const offset = (operator, n) => ({binary:{operator,left:{ref:{id:'width'}},right:mm(n)}});
const source = read(new URL('../examples/sketch/plate.json',import.meta.url));
source.parameters.history = source.parameters.history.filter(f => f.id==='block');
for (const [id,expr] of Object.entries({height:mm(50),plus:offset('add',1),diameter:mm(8),
  xoff:offset('sub',12),yoff:mm(15),radius:mm(4)})) {
  source.parameters.parameters.push({id,symbol:id,label:id,expr});
}
write('source.json', source);

const server = await serve(DIST);
const {page:p,browser,errors} = await session({noGpu:true,replaceDesign:true});
const report = {pass:false,browser:browser.version(),errors,shots:[],solves:[],refusals:[],
  drags:[],designs:{},timing:{budget_ms:250,samples:[]}};
const commands = [];
const byId = id => p.locator('#'+id);
const click = id => byId(id).click();
const settle = () => p.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
const engine = () => p.locator('main').evaluate(el => JSON.parse(el.dataset.engine));
const history = () => p.locator('.inputs').evaluate(({dataset:d}) => ({
  revision:+d.revision,undo:+d.undo,redo:+d.redo,command:JSON.parse(d.command || 'null'),
}));
const sketchFeature = doc => doc.parameters.history.find(f => f.op.sketch);
const batch = edit => ({batch:{edits:[edit]}});
const ready = () => p.waitForFunction(() => {
  const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
  return e.can_export && e.accepted===e.revision && e.manifest.revision===e.revision &&
    e.manifest.configuration.model==='solid-part';
});
async function shot(name) {
  await settle();
  await p.screenshot({path:file(name+'.png')});
  report.shots.push(name);
}
async function open(name) {
  await p.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');
  await ready();
  await byId('import').setInputFiles(file(name+'.json'));
  await byId('row-xoff').waitFor();
  await ready();
  assert.deepEqual((await engine()).manifest.configuration, read(file(name+'.json')));
  assert.deepEqual(await history(), {revision:0,undo:0,redo:0,command:null});
}
async function snapshot() {
  await ready();
  const {revision,accepted,manifest} = await engine();
  return {revision,accepted,manifest,history:await history()};
}
async function unpublished(before) {
  await settle();
  const {revision,accepted,manifest,can_export} = await engine();
  assert.equal(can_export,false);
  assert.deepEqual({revision,accepted,manifest,history:await history()},before);
  for (const id of ['prepare','export']) assert(await byId(id).isDisabled(), id+' during draft');
  assert(await byId('save').evaluate(el => el.disabled || !!el.closest('[inert]')), 'Save during draft');
}
async function receipt(before, action) {
  const {revision,undo,redo} = before.history;
  const command = {expected_revision:revision,action};
  assert.equal(revision,commands.length);
  const after = await history();
  assert.deepEqual(after, {revision:revision+1,undo:undo+(action==='undo' ? -1 : 1),
    redo:action==='undo' ? redo+1 : action==='redo' ? redo-1 : 0,command});
  assert.equal((await engine()).revision,before.revision+1);
  commands.push(after.command);
}
async function download(name) {
  await ready();
  const {manifest} = await engine();
  const [dl] = await Promise.all([p.waitForEvent('download'),click('save')]);
  const path = file(name+'.json');
  await dl.saveAs(path);
  const doc = read(path);
  assert.deepEqual(doc,manifest.configuration);
  assert.equal(manifest.parts.length,1);
  assert(Math.abs(manifest.parts[0].volume_mm3-1000)<=.001, 'Control cube changed');
  assert.equal(cli('validate',path).valid,true);
  const {plan,kernel_calls} = cli('solid','explain',path);
  assert.equal(kernel_calls,0);
  assert.deepEqual(plan.active,['block']);
  const feature = sketchFeature(doc);
  assert.deepEqual(plan.sketches,feature ? {[feature.id]:feature.op.sketch} : {});
  assert.deepEqual(Object.keys(plan.solutions),Object.keys(plan.sketches));
  report.designs[name] = {revision:manifest.revision,signature:plan.signature,solutions:plan.solutions};
  return doc;
}

// Independent drawing coordinates, in directed order around the plate.
const points = (w,h=50) => [[0,0],[w,0],[w,h],[0,h],[w-12,15]];
function checkSolution(name,doc,w,rules,redundant=[]) {
  const {id,op:{sketch}} = sketchFeature(doc);
  const s = report.designs[name].solutions[id];
  const loose = !rules.some(c => c.rule.diameter);
  assert.equal(s.freedom,loose ? 3 : 0);
  assert.deepEqual(s.redundant,redundant);
  assert(Number.isFinite(s.residual_mm) && s.residual_mm>=0 && s.residual_mm<=1e-7);
  const locked = [false,false];
  assert.deepEqual(s.free,{sp1:locked,sp2:locked,sp3:locked,sp4:locked,sp5:[loose,loose],sc1:[loose,false]});
  assert.equal(sketch.plane,'xy');
  assert.deepEqual(sketch.constraints,rules);
  assert.deepEqual(sketch.lines,[1,2,3,4].map(i => ({
    id:'sl'+i,start:'sp'+i,end:'sp'+(i%4+1),construction:false,
  })));
  assert.deepEqual(sketch.circles,[{id:'sc1',center:'sp5',radius:4,construction:false}]);
  const expected = width => points(width).map(([u,v],i) => ({id:'sp'+(i+1),u,v}));
  assert.deepEqual(sketch.points,expected(80),'Parameter edit rewrote the seeds');
  assert.deepEqual(s.sketch,{...sketch,points:expected(w)});
}
async function begin(id) {
  if (id) await click('row-'+id);
  await click(id ? 'edit-sketch' : 'new-sketch');
  await p.locator('dialog#drawing:modal').waitFor();
  await byId('drawing-plane').waitFor();
  assert.equal(await byId('sketch-plane').inputValue(),'xy');
}
async function close(action) {
  await click('draw-'+action);
  await byId('drawing').waitFor({state:'hidden'});
  await ready();
}
async function finish(before,name,rules,redundant=[]) {
  await unpublished(before);
  await close('finish');
  const doc = await download(name);
  const feature = sketchFeature(doc);
  const {id,op} = feature;
  assert.deepEqual(doc,{...source,parameters:{...source.parameters,history:[...source.parameters.history,feature]}});
  const edit = sketchFeature(before.manifest.configuration) ? {properties:{id,op}} : {insert:{feature}};
  await receipt(before,batch(edit));
  checkSolution(name,doc,80,rules,redundant);
  return doc;
}
async function step(action,name,expected) {
  const before = await snapshot();
  await click('part-'+action);
  await p.locator(`.inputs[data-revision="${before.history.revision+1}"]`).waitFor();
  assert.deepEqual(await download(name),expected);
  await receipt(before,action);
}
async function solve(freedom,code='solved') {
  const attr = freedom===null ? ':not([data-freedom])' : `[data-freedom="${freedom}"]`;
  const status = p.locator(`#draw-solve[data-code="${code}"]${attr}`);
  await status.waitFor();
  const text = await status.innerText();
  assert(text.trim());
  assert.equal(await byId('draw-finish').isDisabled(),freedom===null);
  report.solves.push({code,freedom,text});
}
async function draw(tool,values) {
  await click('draw-'+tool);
  const keys = tool==='circle' ? ['u','v','radius'] : ['u','v','u2','v2'];
  for (const [i,key] of keys.entries()) await byId('draw-'+key).fill(String(values[i]));
  await click('draw-add');
}
const ids = () => p.locator('#drawing [id^="rule-remove-"]').evaluateAll(
  buttons => buttons.map(b => b.id.slice('rule-remove-'.length)));
async function add(rule,freedom,code) {
  const [[kind,r]] = Object.entries(rule);
  const before = await ids();
  await byId('rule-kind').selectOption(r.axis ? 'distance_'+r.axis : kind);
  await byId('rule-a').selectOption(r.point ?? r.line ?? r.circle ?? r.start);
  if (r.end) await byId('rule-b').selectOption(r.end);
  if (r.value) await byId('rule-value').selectOption(r.value);
  await click('rule-add');
  await solve(freedom,code);
  const after = await ids();
  const added = after.filter(id => !before.includes(id));
  assert.equal(added.length,1);
  assert.equal(after.length,before.length+1);
  const [id] = added;
  await byId('rule-pick-'+id).waitFor();
  return {id,rule};
}
async function remove(c,freedom,code) {
  await click('rule-remove-'+c.id);
  await byId('rule-remove-'+c.id).waitFor({state:'detached'});
  await solve(freedom,code);
}
async function pick(c,...targets) {
  await click('rule-pick-'+c.id);
  await settle();
  const selected = await byId('draw-selection').inputValue();
  assert(targets.includes(selected),`Rule ${c.id} selected ${selected}, expected ${targets}`);
}
async function entity(id,...expected) {
  await byId('draw-selection').selectOption(id);
  await settle();
  const keys = id==='sc1' ? ['radius'] : ['u','v'];
  const fields = await Promise.all(keys.map(k => byId('draw-'+k).inputValue()));
  assert(fields.every(v => v.trim()));
  assert.deepEqual(fields.map(Number),expected,id);
  const label = await byId('draw-selection').locator('option:checked').textContent();
  assert(label.includes(id) && label.includes(expected.join(', ')),label);
}
async function geometry(width,height=50,circle=true) {
  const coords = points(width,height);
  if (!circle) coords.pop();
  for (const [i,xy] of coords.entries()) await entity('sp'+(i+1),...xy);
  if (circle) await entity('sc1',4);
}
async function refusal(name,target) {
  const alert = p.locator('#drawing [role="alert"]').first();
  await alert.waitFor();
  await alert.scrollIntoViewIfNeeded();
  const text = await alert.innerText();
  assert(text.includes(target),text);
  report.refusals.push({name,text});
  await shot(name);
}
async function drag(from,to,interrupt=false) {
  await click('draw-select');
  await click('draw-fit');
  await settle();
  const view = await byId('drawing-plane').evaluate(el => {
    const {x,y,width:w,height:h} = el.getBoundingClientRect();
    const {u,v,scale} = el.dataset;
    return {x:x+w/2,y:y+h/2,w,h,u:+u,v:+v,scale:+scale};
  });
  const pixel = ([u,v]) => {
    const x = Math.round(view.x+(u-view.u)*view.scale), y = Math.round(view.y-(v-view.v)*view.scale);
    assert(view.scale>0 && Math.abs(x-view.x)<view.w/2 && Math.abs(y-view.y)<view.h/2);
    return [x,y];
  };
  report.drags.push({view,from,to,interrupt});
  await p.mouse.move(...pixel(from));
  await p.mouse.down();
  await p.mouse.move(...pixel(to),{steps:6});
  if (interrupt) {
    await p.keyboard.press('Control+z');
    await solve(0);
  }
  await p.mouse.up();
  await settle();
  if (interrupt) {
    assert.equal(await byId('draw-selection').inputValue(),'');
    assert.equal(await p.locator('#drawing [role="alert"]').count(),0);
    assert(await byId('draw-redo').isEnabled(),'Late pointer release changed the restored draft');
  }
}

const span = (start,end,axis,value) => ({distance:{start,end,axis,value}});
const widthRule = span('sp1','sp2','u','width');
const conflict = span('sp1','sp2','u','plus');
async function plate() {
  const before = await snapshot();
  await begin();
  await draw('rectangle',[0,0,80,50]);
  await solve(8);
  const rules = [
    await add({fixed:{point:'sp1'}},6),
    await add({horizontal:{line:'sl1'}},5),
    await add({vertical:{line:'sl2'}},4),
    await add({horizontal:{line:'sl3'}},3),
    await add({vertical:{line:'sl4'}},2),
    await add(widthRule,1),
  ];
  await pick(rules[1],'sl1');
  await click('draw-delete');
  await refusal('referenced-line','sl1');
  // Only V is free. The diagonal drag moves both top endpoints down.
  await drag([80,50],[72,40]);
  await solve(1);
  assert.equal(await byId('draw-selection').inputValue(),'sp3');
  assert(!await byId('draw-u').isEditable());
  assert(await byId('draw-v').isEditable());
  await geometry(80,40,false);
  await shot('free-height');
  await click('draw-undo');
  await geometry(80,50,false);
  await click('draw-redo');
  await geometry(80,40,false);
  await click('draw-undo');
  const height = await add(span('sp2','sp3','v','height'),0);
  rules.push(height);
  await pick(rules[0],'sp1');
  await drag([0,0],[9,7]);
  await refusal('fixed-point','sp1');
  await geometry(80,50,false);
  await click('draw-undo');
  await solve(1); // The refused drag consumed no undo slot.
  await click('draw-redo');
  await solve(0);
  const duplicate = await add(widthRule,0,'redundant');
  assert.match(await byId('rule-pick-'+duplicate.id).innerText(),/redundant/i);
  await shot('redundant');
  const bad = await add(conflict,null,'sketch.conflict');
  const diagnostic = await byId('draw-solve').innerText();
  for (const c of [rules[5],bad]) assert(diagnostic.includes(c.id),diagnostic);
  assert.match(diagnostic,/residual 1 mm/);
  await unpublished(before);
  await pick(bad,'sp1','sp2');
  await shot('conflict');
  await click('draw-undo');
  await solve(0,'redundant');
  await click('draw-redo');
  await solve(null,'sketch.conflict');
  await remove(bad,0,'redundant');
  await remove(duplicate,0);
  await geometry(80,50,false);
  await draw('circle',[68,15,4]);
  await solve(3);
  await shot('free-circle');
  const loose = await finish(before,'free-circle',rules);
  await step('undo','undo-insert',source);
  await step('redo','redo-insert',loose);
  return {loose,rules,height};
}
async function driveCircle(loose,rules) {
  const before = await snapshot();
  await begin(sketchFeature(loose).id);
  await solve(3);
  await add({coincident:{start:'sp1',end:'sp5'}},1);
  await entity('sp5',0,0);
  await click('draw-undo');
  await solve(3);
  await entity('sp5',68,15);
  await byId('draw-u').fill('60');
  await click('draw-add');
  await entity('sp5',60,15);
  await click('draw-undo');
  await entity('sc1',4);
  await byId('draw-radius').fill('6');
  await click('draw-add');
  await entity('sc1',6);
  await click('draw-undo');
  await entity('sc1',4);
  rules.push(await add(span('sp1','sp5','u','xoff'),2));
  rules.push(await add(span('sp1','sp5','v','yoff'),1));
  const diameter = await add({diameter:{circle:'sc1',value:'diameter'}},0);
  rules.push(diameter);
  await pick(diameter,'sc1');
  await entity('sc1',4);
  assert(!await byId('draw-radius').isEditable());
  assert(await byId('draw-add').isDisabled());
  await byId('draw-radius').scrollIntoViewIfNeeded();
  await shot('driven-radius');
  const radius = await add({radius:{circle:'sc1',value:'radius'}},0,'redundant');
  const both = await finish(before,'both-dimensions',[...rules,radius],[radius.id]);
  await step('undo','undo-drive',loose);
  await step('redo','redo-drive',both);
  const committed = await snapshot();
  await begin(sketchFeature(both).id);
  await solve(0,'redundant');
  await remove(radius,0);
  await geometry(80);
  await shot('driven');
  return finish(committed,'driven',rules);
}

// Measure the input event through acceptance of this exact edit, including
// the real Apply click. Exclude row selection, downloads and CLI checks.
async function resize(doc,width) {
  const before = await snapshot();
  const expected = structuredClone(doc);
  expected.parameters.parameters.find(p => p.id==='width').expr = mm(width);
  await click('row-width');
  await byId('part-text').evaluate((input,{revision,width}) => {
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
  },{revision:before.revision+1,width});
  await byId('part-text').fill(width+'mm');
  await click('part-apply');
  await p.waitForFunction(() => window.widthSample!==null);
  const sample = await p.evaluate(() => window.widthSample);
  assert.deepEqual((await engine()).manifest.configuration,expected);
  await receipt(before,batch({formula:{id:'width',text:width+'mm'}}));
  return sample;
}
async function widths(doc,rules,height) {
  report.initialEdit = await resize(doc,100);
  const wide = await download('wide');
  checkSolution('wide',wide,100,rules);
  const before = await snapshot();
  await begin(sketchFeature(wide).id);
  await solve(0);
  await geometry(100);
  await shot('wide');
  // The width is 100 but the authored seeds still describe an 80 mm plate.
  // Removing a new conflicting constraint must not materialize that solution.
  const transient = await add(conflict,null,'sketch.conflict');
  await remove(transient,0);
  await close('finish');
  assert.deepEqual(await snapshot(),before);
  assert.deepEqual(await download('repair-no-change'),wide);
  await begin(sketchFeature(wide).id);
  await solve(0);
  await remove(height,1);
  await drag([100,50],[100,39],true);
  await geometry(100);
  await add(conflict,null,'sketch.conflict');
  await unpublished(before);
  await close('cancel');
  assert.deepEqual(await snapshot(),before);
  assert.deepEqual(await download('cancel'),wide);
  await click('row-width');
  await byId('part-text').fill('0mm');
  await click('part-apply');
  const alert = p.locator('[role="alert"]').filter({hasText:'sketch.branch'}).first();
  await alert.waitFor();
  report.refusals.push({name:'branch',text:await alert.innerText()});
  await unpublished(before);
  await shot('branch');
  await click('part-cancel');
  assert.deepEqual(await snapshot(),before);
  assert.deepEqual(await download('after-refusal'),wide);
  await step('undo','undo-width',doc);
  await step('redo','redo-width',wide);

  const t = report.timing;
  t.warmup = await resize(doc,80);
  for (let i=0;i<11;i++) t.samples.push(await resize(doc,i%2 ? 80 : 100));
  t.median_ms = t.samples.map(s => s.ms).sort((a,b) => a-b)[5];
  assert.deepEqual(await download('final'),wide);
  checkSolution('final',wide,100,rules);
  write('commands.json',commands);
  const replay = cli('solid','replay',file('commands.json'),'--source',file('source.json'),'--out',file('replay'));
  assert.equal(replay.accepted,commands.length);
  assert.deepEqual(read(file('replay/design.json')),wide);
  report.replayed = replay.accepted;
  await open('final');
  await begin(sketchFeature(wide).id);
  await solve(0);
  await geometry(100);
  await shot('reopened');
  await close('cancel');
  assert.deepEqual(await download('reopened'),wide);
  assert(t.median_ms<=t.budget_ms,`Width preview median ${t.median_ms} ms exceeds ${t.budget_ms} ms`);
}

try {
  await open('source');
  const {loose,rules,height} = await plate();
  const driven = await driveCircle(loose,rules);
  await widths(driven,rules,height);
  assert.deepEqual(errors,[]);
  report.pass = true;
  console.log('M9.3 driving passed',report.browser,report.timing.median_ms,'ms median',dir);
} catch (e) {
  report.failure = String(e.stack);
  report.url = p.url();
  report.text = await p.locator('body').innerText({timeout:2000}).catch(() => '');
  await p.screenshot({path:file('error.png'),timeout:3000}).catch(() => {});
  throw e;
} finally {
  await browser.close();
  server.close();
  write('driving9.json',report);
}
