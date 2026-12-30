// DIST=path/to/isolated/site node scripts/tasks8.mjs FRESH_DIR
// M8.0: drive standalone controls. ?debug supplies the accepted job and drawn revision.
import assert from 'node:assert/strict';
import {mkdirSync, readdirSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {chromium} from 'playwright';
import {args, diagnostics, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir && process.env.DIST, 'Usage: DIST=isolated/site node scripts/tasks8.mjs FRESH_DIR');
const dist = resolve(process.env.DIST);
assert.deepEqual(readdirSync(dist).sort(), ['cad', 'customizer'], 'Serve only Customizer and its worker');
mkdirSync(dir, {recursive:true});
assert.deepEqual(readdirSync(dir), [], 'Use a fresh evidence directory');
const report = {dist, args, cases:[]};
const server = await serve(dist, {'Cache-Control':'no-store'});
const button = (p, name) => p.getByRole('button', {name, exact:true});
const field = (p, path) => p.locator(`.parameter-form input[name="${path}"]`);
const commands = 'main.modeling, #new-part, #find-operation, #part-apply, #part-undo, #part-redo, ' +
  '#edit-component, #assembly-snapshot, [aria-label="Add operation"]';

async function guard(p, row) {
  const context = p.context(), errors = row.errors;
  await context.route('**/*', route => {
    const req = route.request(), url = new URL(req.url());
    row.requests.push(url.pathname + url.search);
    if (url.origin === server.root && req.method() === 'GET' &&
        /^\/(customizer\/|cad\/cad_worker(_bg\.wasm|\.js)$)/.test(url.pathname)) return route.continue();
    errors.push(`Unexpected request: ${req.method()} ${url}`);
    return route.abort();
  });
  await context.routeWebSocket('**/*', socket => {
    errors.push(`Unexpected socket: ${socket.url()}`);
    return socket.close();
  });
  context.on('requestfailed', req => errors.push(`${req.failure()?.errorText} ${req.url()}`));
  context.on('response', r => { if (!r.ok()) errors.push(`${r.status()} ${r.url()}`); });
  p.on('pageerror', e => errors.push(String(e)));
  p.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
  p.on('download', d => errors.push(`Unexpected download: ${d.suggestedFilename()}`));
  p.on('dialog', d => {
    if (d.type() === 'confirm' && d.message() === 'Discard unsaved plan changes?') return d.accept();
    errors.push(`Unexpected dialog: ${d.message()}`);
    return d.dismiss();
  });
  await p.addInitScript(() => Object.defineProperty(navigator, 'gpu', {value:undefined}));
  await p.addInitScript(observe);
}

async function accepted(p, model, after = 0) {
  await p.waitForFunction(after => {
    const e = probe.engine();
    return e?.can_export && e.accepted > after && e.accepted === e.revision &&
      probe.frames()[0]?.revision === e.accepted && document.querySelector('#export:enabled');
  }, after);
  const m = await p.evaluate(() => probe.engine().manifest);
  assert.equal(m.configuration.model, model);
  assert.equal(await p.inputValue('#model'), model);
  assert.equal(await p.textContent('#save-status'), 'Session only');
  assert(await p.isEnabled('#prepare'));
  assert.equal(await p.locator(commands).count(), 0);
  return m;
}

// Observe the offered actions, including any future search, measurement or
// variant entry points. Only assert the behavior of the exercised tasks.
async function capture(p, row, name) {
  await p.evaluate(() => probe.settle());
  const screen = `${row.view}-${name}.png`;
  const panel = await p.locator('#workspace').count() ? '#workspace' : 'main';
  const state = await p.evaluate(() => {
    const {revision, accepted, can_export, manifest} = probe.engine();
    const {configuration, parts, instances, diagnostics, prototype_parts, gridfinity} = manifest;
    const actions = document.querySelectorAll('#save,#export,#bundle,#prepare,#prototype,#export-plate,#export-plates');
    return {revision, accepted, can_export, drawn:probe.frames()[0]?.revision,
      configuration, parts, instances, diagnostics, prototype_parts, gridfinity,
      enabled:Object.fromEntries([...actions].map(el => [el.id, !el.disabled])),
      pageWidth:document.documentElement.scrollWidth};
  });
  row.steps[name] = {...state, screen, ui:await p.locator(panel).ariaSnapshot()};
  await p.screenshot({path:join(dir, screen), fullPage:panel === 'main'});
  assert(state.pageWidth <= row.viewport.width, `Horizontal overflow at ${screen}`);
  assert.equal(await p.locator(commands).count(), 0);
  return row.steps[name];
}

async function repair(p, row, initial, path, bad, code, correction, value) {
  const input = field(p, path);
  await input.fill(String(bad));
  const finding = p.locator(`[data-path="${path}"] [data-finding="${code}"][data-blocking=true]`).first();
  await finding.waitFor();
  await p.waitForFunction(() => probe.engine()?.failure === 'InvalidParameters');
  assert.equal(await input.getAttribute('aria-invalid'), 'true');
  assert.equal(await input.inputValue(), String(bad));
  const blocked = await capture(p, row, `${row.model}-invalid`);
  blocked.finding = {path, code, bad, message:await finding.innerText()};
  assert.equal(blocked.can_export, false);
  assert.equal(blocked.accepted, initial.revision);
  assert.equal(blocked.drawn, initial.revision);
  assert.deepEqual(blocked.configuration, initial.configuration);
  for (const id of ['save', 'export', 'bundle', 'prepare']) assert.equal(blocked.enabled[id], false, id);
  const edit = field(p, correction);
  await edit.fill(String(value));
  await edit.press('Tab');
  const fixed = await accepted(p, row.model, blocked.revision);
  await finding.waitFor({state:'hidden'});
  assert.deepEqual(fixed.configuration.parameters, {...initial.configuration.parameters,
    [path.slice(1)]:bad, [correction.slice(1)]:value});
  return fixed;
}

async function washer(p, row) {
  const home = await accepted(p, 'nuc-rackmount');
  await p.click('#create');
  const family = p.locator('details:has(#create-washer)');
  if (!await family.evaluate(el => el.open)) await family.locator('summary').click();
  await p.locator('#create-washer').scrollIntoViewIfNeeded();
  const discovery = await capture(p, row, 'discovery');
  discovery.menu = await p.locator('#model option:enabled').allTextContents();
  discovery.search = await p.locator('input[type=search], [role=searchbox]').count();
  await p.click('#create-washer');
  const initial = await accepted(p, row.model, home.revision);
  assert.deepEqual(initial.configuration.parameters, {outside_diameter:12, bore:5.4, thickness:2});
  assert.equal(await field(p, '/bore').inputValue(), '5.4');
  const fixed = await repair(p, row, initial, '/bore', 11, 'washer.wall', '/bore', 6.6);
  assert.deepEqual(fixed.parts.map(part => part.id), ['washer']);
  assert.equal(fixed.instances.length, 1);
  assert(Math.abs(fixed.parts[0].volume_mm3 - Math.PI * (6**2 - 3.3**2) * 2) < 0.001);
  await capture(p, row, 'washer-repaired');
}

async function enclosure(p, row) {
  const initial = await accepted(p, row.model);
  const {width, depth, height, vent_count, vent_width} = initial.configuration.parameters;
  assert.deepEqual([width, depth, height, vent_count, vent_width], [96, 64, 32, 9, 3]);
  // Twelve slots plus eleven gaps span 69 mm; widen the box without losing the draft.
  const fixed = await repair(p, row, initial, '/vent_count', 12, 'enclosure.vent_span', '/width', 112);
  assert.deepEqual(fixed.parts.map(part => part.id), ['base', 'lid']);
  assert.deepEqual(fixed.instances.map(i => i.part), [0, 1]);
  assert.deepEqual(fixed.instances[1].pose.translation, [0, 0, 29.6]);
  await p.click('[data-part="lid"]');
  await p.locator('[data-part="lid"][aria-pressed=true]').waitFor();
  assert.equal(await p.innerText('[data-part="lid"] small'), '112.0 × 64.0 × 5.4 mm');
  const lid = await capture(p, row, 'enclosure-lid');
  lid.measure = await p.getByRole('button', {name:/measure/i}).allInnerTexts();
  assert.deepEqual(lid.measure, ['Measure']);
  assert.equal(await p.innerText('#nominal-fit'),'Design 112 × 64 × 32 mm · lid gap 0.25 mm per side');
  await p.click('#projects');
  await p.locator('#library').waitFor();
  const projects = await capture(p, row, 'standalone-projects');
  projects.variant = await p.getByRole('button', {name:/variant|duplicate|compare/i}).allInnerTexts();
}

async function prepare(p, row, name, count, restricted = false) {
  await p.click('#prepare');
  await p.click('#arrange');
  const workspace = p.locator('#workspace');
  const result = restricted ? /Oversize restricted rack study · use Fit coupon/ : `Placement checked · ${count} on this plate`;
  await workspace.getByText(result).first().scrollIntoViewIfNeeded();
  const step = await capture(p, row, name);
  assert.equal(await p.locator('main[inert]').count(), 1);
  step.copies = await workspace.locator('.prep-row').allInnerTexts();
  step.placed = await workspace.locator('#bed .prep-copy span').allInnerTexts();
  assert.equal(step.copies.length, count);
  assert.equal(step.placed.length, restricted ? 0 : count);
  for (const id of ['export-plate', 'export-plates']) assert.equal(step.enabled[id], !restricted, id);
  return step;
}

async function grid(p, row) {
  const m = await accepted(p, row.model);
  await p.locator('#grid-editor').waitFor();
  assert.deepEqual(m.gridfinity.dimensions_mm, [126, 84, 26.8]);
  assert.deepEqual(m.instances.map(i => [i.id, m.parts[i.part].id]), [
    ['plate','plate'], ['a','bin-1'], ['b','bin-2'], ['c','bin-3'], ['d','bin-3']]);
  await capture(p, row, 'gridfinity');
  const plate = await prepare(p, row, 'gridfinity-prepare', 5);
  assert.deepEqual(plate.placed, ['plate / plate', 'Bin a', 'Bin b', 'Bin c', 'Bin d']);
}

async function rack(p, row) {
  const study = await accepted(p, row.model);
  assert.equal(study.configuration.parameters.coupon, false);
  assert.equal(study.instances.length, 9);
  assert.equal(study.instances.filter(i => !study.parts[i.part].reference).length, 5);
  const warnings = study.diagnostics.filter(d => d.warning && d.code === 'subrack.study' && d.path === '');
  assert(warnings.some(d => d.message.includes('420 mm rail exceeds A1')));
  assert(warnings.some(d => d.message.includes('No load or retention qualification')));
  await p.locator('.manufacture').getByText(/Field exceeds A1.*Fit coupon/).scrollIntoViewIfNeeded();
  assert.equal(await p.locator('#prototype:enabled, #format option[value=prototype]:enabled').count(), 0);
  await capture(p, row, 'rack-field');
  await prepare(p, row, 'rack-blocked', 5, true);
  await button(p.locator('#workspace'), '← Design').click();
  await button(p, 'Fit coupon').click();
  const coupon = await accepted(p, row.model, study.revision);
  assert.deepEqual(coupon.configuration.parameters, {...study.configuration.parameters, coupon:true});
  assert.deepEqual(coupon.prototype_parts, ['key', 'slide', 'rail-gauge', 'head']);
  assert(coupon.diagnostics.some(d => d.warning && d.message.includes('P1-derived screen only')));
  await p.locator('#prototype:enabled').scrollIntoViewIfNeeded();
  await capture(p, row, 'rack-coupon');
  const plate = await prepare(p, row, 'coupon-prepare', 4);
  assert.deepEqual(plate.placed, ['key / key', 'slide / slide', 'rail-gauge / gauge', 'head / head']);
}

let browser;
async function run(view, viewport, model, task) {
  const row = {model, view, viewport, steps:{}, requests:[], errors:[]};
  report.cases.push(row);
  const p = await browser.newPage({viewport, serviceWorkers:'block'});
  p.setDefaultTimeout(30000);
  try {
    await guard(p, row);
    await p.goto(server.root + '/customizer/?debug' + (model === 'washer' ? '' : `&model=${model}`));
    await task(p, row);
    row.renderer = await diagnostics(p);
    assert.deepEqual(p.workers().map(w => w.url()), [server.root + '/customizer/engine-worker.js']);
    for (const asset of ['/customizer/engine-worker.js', '/cad/cad_worker.js', '/cad/cad_worker_bg.wasm'])
      assert.equal(row.requests.filter(path => path === asset).length, 1, asset);
    const {traffic, violations} = await p.evaluate(() => ({traffic:probe.traffic, violations:probe.violations}));
    row.traffic = traffic;
    assert.deepEqual(violations, []);
    const jobs = new Set(Object.values(row.steps).map(step => step.accepted));
    assert.deepEqual(traffic.filter(t => t.kind === 'build').map(t => t.revision), [...jobs]);
    assert(traffic.every(t => ['start','build'].includes(t.kind) || (t.kind === 'export' && t.ext === 'stock')));
    assert.deepEqual(row.errors, []);
    console.log('PASS', view, model);
  } catch (e) {
    row.failure = e.stack;
    row.last = await p.locator('footer output, [role=alert], [data-finding]').allTextContents().catch(() => []);
    await p.screenshot({path:join(dir, `${view}-${model}-failure.png`)}).catch(() => {});
    console.error('FAIL', view, model, row.last, row.errors, e);
  } finally {
    await p.close();
  }
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args, headless:process.env.HEADED !== '1'});
  report.chromium = browser.version();
  for (const [view, viewport] of Object.entries({desktop:{width:1440,height:960}, phone:{width:390,height:844}})) {
    for (const [model, task] of Object.entries({washer, enclosure, 'gridfinity-layout':grid, 'modular-subrack':rack}))
      await run(view, viewport, model, task);
  }
  assert.deepEqual(report.cases.filter(c => c.failure).map(c => [c.view, c.model]), [], 'See tasks8.json');
} finally {
  await browser?.close();
  server.close();
  writeFileSync(join(dir, 'tasks8.json'), JSON.stringify(report, null, 2)+'\n', {flag:'wx'});
}
