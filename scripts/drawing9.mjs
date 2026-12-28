// DIST=site CAD=/path/to/cad node scripts/drawing9.mjs FRESH_DIR
// Use the browser's real downloads as input to the CLI and the other readers.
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
const server = await serve(DIST);
const {page:p, browser, errors} = await session({noGpu:true, replaceDesign:true});
const report = {pass:false, browser:browser.version(), errors, shots:[], designs:{}, axes:{}, contours:[], interruptions:[]};
const studio = '/cad-studio/?parts&debug';
const byId = id => p.locator('#'+id);
const click = id => byId(id).click();
const canvas = byId('drawing-plane');
const settle = () => p.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
const ready = () => p.waitForFunction(() => {
  const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
  return e.can_export && e.accepted === e.revision && e.manifest.configuration.model === 'solid-part';
});
const history = () => p.locator('.inputs').evaluate(el => {
  const {revision, undo, redo, command} = el.dataset;
  return {revision:+revision, undo:+undo, redo:+redo, command:JSON.parse(command || 'null')};
});
async function shot(name) {
  await settle();
  await p.screenshot({path:file(name+'.png')});
  report.shots.push(name);
}
async function open() {
  await p.goto(server.root+studio+'&model=solid-part');
  await ready();
  await byId('new-sketch').waitFor();
  assert.deepEqual(await history(), {revision:0, undo:0, redo:0, command:null});
}
async function save(name, debug=true) {
  if (debug) await ready();
  const [dl] = await Promise.all([p.waitForEvent('download'), click('save')]);
  const path = file(name+'.json');
  await dl.saveAs(path);
  const doc = JSON.parse(readFileSync(path, 'utf8'));
  if (debug) {
    const m = await p.locator('main').evaluate(el => JSON.parse(el.dataset.engine).manifest);
    assert.deepEqual(doc, m.configuration);
    assert.equal(m.parts.length, 1);
    if (doc.parameters.root.id === 'block') assert(Math.abs(m.parts[0].volume_mm3-1000) < .001);
  }
  const cli = (...args) => JSON.parse(execFileSync(CAD, ['--json', ...args, path], {timeout:30000}));
  assert.equal(cli('validate').valid, true);
  const {plan, kernel_calls} = cli('solid','explain');
  assert.equal(kernel_calls, 0);
  assert.deepEqual(plan.active, [doc.parameters.root.id]);
  const sketches = doc.parameters.history.filter(f => f.op.sketch);
  assert.deepEqual(plan.sketches, Object.fromEntries(sketches.map(f => [f.id, f.op.sketch])));
  report.designs[name] = {active:plan.active, sketches:Object.keys(plan.sketches), signature:plan.signature};
  return doc;
}
function feature(doc, plane) {
  const {history, root} = doc.parameters;
  assert.equal(history.length, 2);
  assert(history.some(f => f.id === root.id && f.op.box));
  const f = history.find(f => f.op.sketch);
  assert.equal(f.op.sketch.plane, plane);
  return f;
}

// Reach each control by Tab in the keyboard run, including entry and Finish.
async function tabTo(id) {
  await byId(id).waitFor();
  for (let i=0; i<130; i++) {
    if (await p.evaluate(id => document.activeElement?.id === id, id)) return;
    await p.keyboard.press('Tab');
  }
  throw Error('Unreachable by Tab: '+id);
}
async function enter(id) {
  await tabTo(id);
  await p.keyboard.press('Enter');
}
async function contour(code) {
  const status = p.locator(`#draw-contour[data-code="${code}"]`);
  await status.waitFor();
  report.contours.push({code, text:await status.innerText()});
}
async function orientation(plane) {
  await settle();
  assert.equal(await byId('sketch-plane').inputValue(), plane);
  const axes = await canvas.evaluate(({dataset:d}) => [d.axisU,d.axisV,d.normal]);
  assert.deepEqual(axes, {xy:['X','Y','+Z'], xz:['X','Z','-Y'], yz:['Y','Z','+X']}[plane]);
  report.axes[plane] = axes;
}
async function begin(plane, id=null, activate=click) {
  if (id) await click('row-'+id);
  await activate(id ? 'edit-sketch' : 'new-sketch');
  await p.locator('dialog#drawing:modal').waitFor();
  if (!id) {
    if (activate === click) await byId('sketch-plane').selectOption(plane);
    await contour('contour.empty');
  }
  await canvas.waitFor();
  await orientation(plane);
}
async function numeric(tool, values, activate=click) {
  await activate('draw-'+tool);
  const keys = tool === 'circle' ? ['u','v','radius'] : ['u','v','u2','v2'];
  for (const [i,key] of keys.entries()) {
    const id = 'draw-'+key, text = String(values[i]);
    if (activate === click) await byId(id).fill(text);
    else {
      await tabTo(id);
      await p.keyboard.press('Control+a');
      await p.keyboard.type(text);
      assert.equal(await byId(id).inputValue(), text);
    }
  }
  await activate('draw-add');
}
async function close(action, activate=click) {
  await activate('draw-'+action);
  await byId('drawing').waitFor({state:'hidden'});
}
async function finish(name, plane, kind='insert', activate=click) {
  const before = await history();
  await close('finish', activate);
  const doc = await save(name);
  const f = feature(doc, plane);
  const edit = kind === 'insert' ? {insert:{feature:f}} : {properties:{id:f.id, op:f.op}};
  assert.deepEqual(await history(), {revision:before.revision+1, undo:before.undo+1, redo:0,
    command:{expected_revision:before.revision, action:{batch:{edits:[edit]}}}});
  return doc;
}
async function partStep(action, name, expected) {
  const {revision} = await history();
  await click('part-'+action);
  await p.locator(`.inputs[data-revision="${revision+1}"]`).waitFor();
  assert.deepEqual((await history()).command, {expected_revision:revision, action});
  assert.deepEqual(await save(name), expected);
}

// Canvas data and pointer events both use CSS pixels. Compute the projection
// from the current view for each gesture, including after layout changes.
async function view() {
  await settle();
  const v = await canvas.evaluate(el => {
    const {x,y,width:w,height:h} = el.getBoundingClientRect();
    const {u,v,scale} = el.dataset;
    return {x:x+w/2, y:y+h/2, w,h, u:+u, v:+v, scale:+scale};
  });
  assert(v.scale > 0 && Object.values(v).every(Number.isFinite));
  return v;
}
function pixel(a,u,v) {
  const x = Math.round(a.x+(u-a.u)*a.scale), y = Math.round(a.y-(v-a.v)*a.scale);
  assert(Math.abs(x-a.x)<a.w/2 && Math.abs(y-a.y)<a.h/2, `Off canvas: ${u},${v}`);
  return [x,y];
}
const offset = ([x,y],dx,dy) => [x+dx,y+dy];
async function drag(from,to,hold=false) {
  await p.mouse.move(...from);
  await p.mouse.down();
  await p.mouse.move(...to, {steps:5});
  if (!hold) await p.mouse.up();
}
function position(s,id) {
  const {u,v} = s.points.find(q => q.id===id);
  return [u,v];
}
function profile(s, edges) {
  assert.deepEqual(s.profiles.map(p => p.edges), [edges.map(e => e.id)]);
}
const rect = [-18,-12,23,15];
async function rectangle() {
  await open();
  const original = await save('original');
  await begin('xy');
  await click('draw-rectangle');
  const a = await view(), [u,v,u2,v2] = rect;
  const start = pixel(a,u,v), end = pixel(a,u2,v2);
  report.rectangle = {view:a, rect, start, end};
  await drag(start,end);
  await contour('closed');
  report.rectangle.selected = await byId('draw-selection').inputValue();
  await shot('pointer-xy');
  await click('draw-delete');
  await contour('contour.open');
  await click('draw-undo');
  await contour('closed');
  await click('draw-redo');
  await contour('contour.open');
  await click('draw-undo');
  assert.equal((await history()).revision, 0);
  const doc = await finish('pointer-xy','xy');
  const s = feature(doc,'xy').op.sketch;
  assert.equal(s.lines.length, 4);
  assert.equal(s.circles.length, 0);
  assert.deepEqual(s.points.map(q => [q.u,q.v]).sort(), [[u,v],[u2,v],[u2,v2],[u,v2]].sort());
  assert(s.lines.some(l => l.id===report.rectangle.selected));
  profile(s,s.lines);
  await partStep('undo','undo',original);
  await partStep('redo','redo',doc);
  await open();
  await begin('xy',null,enter);
  await numeric('rectangle',rect,enter);
  await contour('closed');
  await shot('keyboard-xy');
  assert.deepEqual(await finish('keyboard-xy','xy','insert',enter), doc);
  return doc;
}

async function reopen(doc) {
  await p.setViewportSize({width:1496,height:936});
  await p.reload();
  await ready();
  const {id,op:{sketch:s}} = feature(doc,'xy');
  await byId('import').setInputFiles(file('pointer-xy.json'));
  await byId('row-'+id).waitFor();
  assert.deepEqual(await save('reopened'), doc);
  const before = await history();
  await begin('xy',id);
  await contour('closed');
  const initialFit = await view();
  await click('draw-fit');
  const a = await view();
  assert.deepEqual(initialFit,a);
  const [u,v,u2,v2] = rect, mid = (u+u2)/2;
  assert.deepEqual([a.u,a.v],[mid,(v+v2)/2]);
  await shot('reopened');
  await p.mouse.move(...pixel(a,a.u,a.v));
  await p.mouse.wheel(0,-150);
  await p.waitForFunction(s => +document.querySelector('#drawing-plane').dataset.scale > s, a.scale);
  const zoom = await view();
  await click('draw-pan');
  const center = pixel(zoom,zoom.u,zoom.v);
  await drag(center,offset(center,62,38));
  const pan = await view();
  assert(Math.abs((zoom.u-pan.u)*pan.scale-62) < 1);
  assert(Math.abs((pan.v-zoom.v)*pan.scale-38) < 1);
  await click('draw-fit');
  const fit = await view();
  assert.deepEqual(fit,a);
  report.views = {a,zoom,pan,fit};
  // After translating the drawing, a click on the old bottom edge must miss.
  const old = pixel(fit,mid,v);
  await click('draw-pan');
  await drag(center,offset(center,0,-50));
  const moved = await view();
  assert.equal(pixel(moved,mid,v)[1],old[1]-50);
  await click('draw-select');
  await p.mouse.click(...old);
  await settle();
  assert(await byId('draw-delete').isDisabled());
  await p.mouse.click(...pixel(moved,mid,v));
  await p.locator('#draw-delete:enabled').waitFor();
  const bottom = s.lines.find(l => [l.start,l.end].every(id => position(s,id)[1]===v));
  assert.equal(await byId('draw-selection').inputValue(),bottom.id);
  await click('draw-delete');
  await contour('contour.open');
  // Hold a pick across a draft revision. Its late release must not select
  // anything in the restored scene, even though this edge is still present.
  await p.mouse.move(...pixel(await view(),u,(v+v2)/2));
  await p.mouse.down();
  await p.keyboard.press('Control+z');
  await contour('closed');
  await p.mouse.up();
  await settle();
  assert.equal(await byId('draw-selection').inputValue(),'');
  assert(await byId('draw-delete').isDisabled());
  report.interruptions.push('undo while picking');
  await p.keyboard.press('Control+Shift+z');
  await contour('contour.open');
  await close('cancel');
  assert.deepEqual(await history(), before);
  assert.deepEqual(await save('cancel'), doc);
}

async function lines() {
  await open();
  await begin('xz');
  await click('draw-line');
  const a = await view(), start = pixel(a,0,0);
  const end = pixel(a,24,8);
  await drag(offset(start,-4,2),end);
  await contour('contour.open');
  await shot('open-xz');
  const openDoc = await finish('open-xz','xz');
  const {id,op:{sketch:s}} = feature(openDoc,'xz');
  assert.equal(s.lines.length,1);
  assert.deepEqual(s.profiles,[]);
  assert.deepEqual(position(s,s.lines[0].start),[0,0]);
  assert.deepEqual(position(s,s.lines[0].end),[24,8]);
  await begin('xz',id);
  await contour('contour.open');
  await click('draw-fit');
  await click('draw-line');
  const fit = await view(), c = pixel(fit,12,8);
  await drag(offset(pixel(fit,24,8),-4,2),c);
  await contour('contour.open');
  await click('draw-line');
  await drag(offset(c,3,-4),offset(pixel(fit,0,0),2,4));
  await contour('closed');
  const selected = await byId('draw-selection').inputValue();
  await shot('snapped-xz');
  const closed = await finish('snapped-xz','xz','properties');
  const triangle = feature(closed,'xz').op.sketch;
  assert.equal(triangle.points.length,3);
  assert.equal(triangle.lines.length,3);
  assert.deepEqual(triangle.lines[0],s.lines[0]);
  assert.equal(selected,triangle.lines.at(-1).id);
  profile(triangle,triangle.lines);
  for (const q of triangle.points) {
    assert.equal(triangle.lines.filter(l => l.start===q.id || l.end===q.id).length,2);
  }
  await partStep('undo','undo-closure',openDoc);
  await partStep('redo','redo-closure',closed);
}

async function interruptions() {
  await open();
  await begin('xy');
  await click('draw-circle');
  for (const event of ['pointercancel','resize','blur']) {
    const a = await view(), from = pixel(a,0,0);
    await canvas.evaluate(el => el.addEventListener('pointerdown', e => {
      window.testPointer = e.pointerId;
    }, {once:true}));
    await drag(from, offset(from,80,-60), true);
    const held = () => canvas.evaluate(el => el.hasPointerCapture(window.testPointer));
    assert(await held(), 'Drawing must capture the active pointer');
    if (event === 'resize') await p.setViewportSize({width:1360,height:824});
    if (event === 'blur') await p.evaluate(() => window.dispatchEvent(new Event('blur')));
    if (event === 'pointercancel') await canvas.dispatchEvent(event, {
      pointerId:await p.evaluate(() => window.testPointer), pointerType:'mouse', isPrimary:true,
    });
    await settle();
    assert(!await held(), 'Capture retained after '+event);
    await p.mouse.up();
    await settle();
    await contour('contour.empty');
    assert(await byId('draw-undo').isDisabled());
    report.interruptions.push(event);
  }
  await byId('sketch-plane').selectOption('yz');
  await orientation('yz');
  const a = await view();
  await drag(pixel(a,-10,-8),pixel(a,-4,0));
  await contour('closed');
  await shot('circle-yz');
  const doc = await finish('circle-yz','yz');
  const s = feature(doc,'yz').op.sketch;
  assert.equal(s.circles.length,1);
  assert.deepEqual(position(s,s.circles[0].center),[-10,-8]);
  assert.equal(s.circles[0].radius,10);
  profile(s,s.circles);
}

async function invalidContours() {
  await open();
  const before = await history();
  for (const [reason,segments] of [
    ['intersection', [[0,0,24,16],[24,16,0,16],[0,16,24,0],[24,0,0,0]]],
    ['branch', [[0,0,15,0],[15,0,15,10],[15,0,25,0]]],
    ['degenerate', [[0,0,10,0],[10,0,20,0],[20,0,0,0]]],
    ['multiple', [[0,0,16],[0,0,7]]],
  ]) {
    await begin('xy');
    for (const values of segments) await numeric(values.length===3 ? 'circle' : 'line', values);
    await contour('contour.'+reason);
    await shot(reason);
    await close('cancel');
    assert.deepEqual(await history(), before);
  }
}

async function recovery() {
  const plate = JSON.parse(readFileSync('examples/sketch/plate.json'));
  const full = structuredClone(plate);
  for (let i=0; i<30; i++) full.parameters.history.push({...full.parameters.history[0],id:`box${i}`});
  await open();
  await byId('import').setInputFiles({name:'full.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(full))});
  await byId('row-outline').waitFor();
  await ready();
  const before = await history();
  await begin('xy');
  await numeric('circle',[0,0,9]);
  await contour('closed');
  await click('draw-finish');
  await p.locator('#drawing [role="alert"]').filter({hasText:'budget.source'}).waitFor();
  await contour('closed');
  assert.deepEqual(await history(),before);
  assert(await byId('prepare').isDisabled());
  await click('draw-undo');
  await contour('contour.empty');
  await close('cancel');
  assert.deepEqual(await save('after-refusal'),full);
  assert.deepEqual(await history(),before);
  report.interruptions.push('document limit: Finish refused, editable draft retained');
}

async function blank() {
  // A new part can conceal the live session and its selected parameter.
  await open();
  const source = await save('before-blank');
  await click('row-size');
  await click('new-part');
  await begin('xy');
  await numeric('rectangle',[0.2,0,0.3,1]);
  await contour('closed');
  await tabTo('draw-selection');
  await p.keyboard.press('Space');
  await p.keyboard.press('ArrowDown');
  await p.keyboard.press('Enter');
  await settle();
  assert.equal(await byId('draw-selection').inputValue(),'sl2');
  assert.equal(await p.evaluate(()=>document.activeElement?.id),'draw-selection');
  await p.keyboard.press('Delete');
  await contour('contour.open');
  await p.keyboard.press('Control+z');
  await contour('closed');
  await click('draw-line');
  const a = await view();
  await drag(pixel(a,-12,-12),pixel(a,12,12),true);
  await p.keyboard.down('Escape');
  await p.keyboard.down('Escape');
  await p.keyboard.up('Escape');
  await p.mouse.up();
  await settle();
  await contour('closed');
  await close('finish');
  await click('new-sketch');
  await contour('closed');
  await p.keyboard.down('Escape');
  await byId('drawing').waitFor({state:'hidden'});
  await p.keyboard.down('Escape');
  await p.keyboard.up('Escape');
  await settle();
  assert.equal(await byId('new-sketch').innerText(),'Edit staged sketch');
  await click('part-cancel');
  assert.deepEqual(await save('after-blank'),source);
  assert.deepEqual(await history(), {revision:0, undo:0, redo:0, command:null});
  report.interruptions.push('held Escape while dragging and leaving a staged sketch');
  await p.goto(server.root+studio+'&new');
  await begin('yz');
  await numeric('circle',[-3.125,7.25,4.875]);
  await contour('closed');
  await close('finish');
  await p.locator('.new-solid').waitFor();
  assert.equal(await p.locator('#export, .stage').count(),0);
  assert(await byId('prepare').isDisabled());
  await shot('staged');
  await p.getByRole('button',{name:'Box',exact:true}).click();
  await click('part-apply');
  const doc = await save('first-box');
  const s = feature(doc,'yz').op.sketch;
  assert.equal(s.circles.length,1);
  assert.deepEqual(position(s,s.circles[0].center),[-3.125,7.25]);
  assert.equal(s.circles[0].radius,4.875);
  await shot('published');
}

async function gates(doc) {
  for (const app of ['customizer','cad-studio']) {
    await p.goto(`${server.root}/${app}/`);
    await p.locator('#export:enabled').waitFor();
    const controls = p.locator('#new-sketch,#edit-sketch,#drawing,#drawing-plane,#new-part,.part-row');
    assert.equal(await controls.count(),0);
    const status = await p.locator('footer output').innerText();
    await byId('import').setInputFiles(file('pointer-xy.json'));
    await p.waitForFunction(old => document.querySelector('footer output')?.innerText !== old, status);
    await p.getByText(/^Read-only preview\. You can inspect/).waitFor();
    await p.locator('#export:enabled').waitFor();
    assert.equal(await controls.count(),0);
    assert.deepEqual(await save(app,false),doc);
  }
}

try {
  const doc = await rectangle();
  await reopen(doc);
  await lines();
  await interruptions();
  await invalidContours();
  await recovery();
  await blank();
  await gates(doc);
  assert.deepEqual(errors,[]);
  report.pass = true;
  console.log('M9.2 drawing passed', report.browser, dir);
} catch (e) {
  report.failure = String(e.stack);
  report.url = p.url();
  report.text = await p.locator('body').innerText({timeout:2000}).catch(() => '');
  await p.screenshot({path:file('error.png'),timeout:3000}).catch(() => {});
  throw e;
} finally {
  await browser.close();
  server.close();
  writeFileSync(file('drawing9.json'), JSON.stringify(report,null,2)+'\n', {flag:'wx'});
}
