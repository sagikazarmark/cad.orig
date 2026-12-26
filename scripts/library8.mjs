// DIST=isolated/site node scripts/library8.mjs FRESH_DIR
// M8.1: standalone discovery and switching. Compare actual accepted and drawn
// jobs with the frozen public catalog, independently of the chooser's DOM.
import assert from 'node:assert/strict';
import {mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {isDeepStrictEqual} from 'node:util';
import {chromium} from 'playwright';
import {args, diagnostics, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir && process.env.DIST, 'Usage: DIST=isolated/site node scripts/library8.mjs FRESH_DIR');
const dist = resolve(process.env.DIST);
assert.deepEqual(readdirSync(dist).sort(), ['cad', 'customizer']);
mkdirSync(dir, {recursive:true});
assert.deepEqual(readdirSync(dir), [], 'Use a fresh evidence directory');
const fixture = 'crates/cad-documents/tests/baseline7/catalog.json';
const catalog = JSON.parse(readFileSync(fixture, 'utf8'));
const offered = catalog.filter(s => s.id !== 'solid-part');
const nuc = 'nuc-rackmount', grid = 'gridfinity-layout', rack = 'modular-subrack';
const library = '#component-library', search = '#component-search';
const commands = 'main.modeling, #new-part, #find-operation, #part-apply, #part-undo, #part-redo, ' +
  '#edit-component, #assembly-snapshot, [aria-label="Add operation"]';
const report = {dist, fixture, args, cases:[]};
const server = await serve(dist, {'Cache-Control':'no-store'});

function design(model, preset, edits = {}) {
  const {version, defaults, presets} = catalog.find(s => s.id === model);
  const patch = preset ? presets.find(([label]) => label === preset)[1] : {};
  return {format_version:1, model, model_version:version, parameters:{...defaults, ...patch, ...edits}};
}

async function guard(p, row) {
  const ctx = p.context(), errors = row.errors;
  await ctx.route('**/*', route => {
    const req = route.request(), url = new URL(req.url());
    row.requests.push(url.pathname + url.search);
    if (url.origin === server.root && req.method() === 'GET' &&
        /^\/(customizer\/|cad\/cad_worker(_bg\.wasm|\.js)$)/.test(url.pathname)) return route.continue();
    errors.push(`Unexpected request: ${req.method()} ${url}`);
    return route.abort();
  });
  await ctx.routeWebSocket('**/*', socket => {
    errors.push(`Unexpected socket: ${socket.url()}`);
    return socket.close();
  });
  ctx.on('requestfailed', r => errors.push(`${r.failure()?.errorText} ${r.url()}`));
  ctx.on('response', r => { if (!r.ok()) errors.push(`${r.status()} ${r.url()}`); });
  ctx.on('weberror', e => errors.push(String(e.error())));
  ctx.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
  p.on('download', d => errors.push(`Unexpected download: ${d.suggestedFilename()}`));
  p.on('dialog', d => {
    row.dismissed.push(d.message());
    if (!row.cancel || d.type() !== 'confirm' || !d.message().startsWith('Replace this generator'))
      errors.push(`Unexpected ${d.type()}: ${d.message()}`);
    return d.dismiss();
  });
  await p.addInitScript(observe);
  await p.addInitScript(() => {
    Object.defineProperty(navigator, 'gpu', {value:undefined});
    window.taps = [];
    addEventListener('pointerdown', e => {
      if (e.isTrusted && e.pointerType === 'touch') {
        const el = e.target.closest('button, summary, input');
        taps.push(el?.id || el?.dataset.bay || el?.textContent.trim() || e.target.tagName);
      }
    }, true);
  });
}

async function layout(p) {
  await p.evaluate(() => probe.settle());
  const widths = await p.locator('html, #component-library, #grid-editor, #rack').evaluateAll(nodes =>
    nodes.map(el => [el.id || 'page', el.scrollWidth, el.clientWidth]));
  for (const [id, width, available] of widths) assert(width <= available, `${id}: ${width} > ${available}px`);
  assert.equal(await p.evaluate(() => innerWidth), p.viewportSize().width);
  assert.equal(await p.locator(commands).count(), 0);
  return widths;
}

async function shot(p, row, name) {
  const screen = `${row.name}-${name}.png`;
  const widths = await layout(p);
  await p.screenshot({path:join(dir, screen)});
  row.screens.push({screen, widths, focus:await p.evaluate(() => document.activeElement.id)});
}

async function unobscured(p, selector) {
  const bounds = await p.locator(selector).evaluate(el => {
    const {x,y,width,height} = el.getBoundingClientRect();
    return {top:y,bottom:y+height,visible:[y+2,y+height-2].every(at =>
      el.contains(document.elementFromPoint(x+width/2,at)))};
  });
  assert(bounds.visible,`${selector} obscured: ${JSON.stringify(bounds)}`);
}

async function accepted(p, row, expected, label) {
  const after = row.jobs.at(-1)?.revision || 0;
  await p.waitForFunction(after => {
    const e = probe.engine();
    return e?.can_export && e.accepted > after && e.revision === e.accepted &&
      probe.frames()[0]?.revision === e.accepted && document.querySelector('#export:enabled');
  }, after);
  const {configuration, revision, parts} = await p.evaluate(() => probe.engine().manifest);
  assert.deepEqual(configuration, expected, label);
  const id = expected.model;
  const defaults = design(id).parameters;
  const changes = Object.fromEntries(Object.entries(configuration.parameters)
    .filter(([key, value]) => !isDeepStrictEqual(value, defaults[key])));
  row.jobs.push({label, revision, model:id, changes, parts:parts.map(part => part.id)});
  assert.equal(await p.inputValue('#model'), id);
  assert.equal(await p.textContent('#save-status'), 'Session only');
  assert.equal(await p.locator('#grid-editor').count(), Number(id === grid));
  assert.equal(await p.locator('#rack').count(), Number(id === rack));
  if (id === 'solid-part') await p.getByText(/^Read-only preview\./).waitFor();
  else if (id === 'assembly') await p.locator('input[name=name]').waitFor();
  else if (![grid, rack].includes(id)) await p.locator(`.inputs .parameter-form[data-model="${id}"]`).waitFor();
  if (row.jobs.length > 1 || !row.missing) await p.locator(library).waitFor({state:'hidden'});
  await layout(p);
}

async function results(p, query, ids) {
  await p.locator(`${search}:focus`).waitFor();
  assert.equal(await p.inputValue(search), query);
  assert.equal(await p.getAttribute('#create', 'aria-expanded'), 'true');
  const choices = p.locator(`${library} [id^=create-]`);
  await p.evaluate(() => probe.settle());
  assert.deepEqual(await choices.evaluateAll(nodes => nodes.map(n => n.id.slice(7)).sort()), [...ids].sort());
  const count = await p.innerText('#component-count');
  if (!ids.length) assert.match(count, /no results/i);
  else assert.equal(count, `${ids.length} component${ids.length === 1 ? '' : 's'}`);
  const open = await p.locator(`${library} details[open] > summary`).allInnerTexts();
  const families = offered.filter(s => ids.includes(s.id)).map(s => s.family);
  assert.deepEqual(open.sort(), query ? [...new Set(families)].sort() : ['Gridfinity']);
  if (query) for (const id of ids) assert(await p.isVisible(`#create-${id}`), id);
  await layout(p);
}

async function keyboard(p, row) {
  await p.locator('#create').press('Enter');
  const ids = offered.map(s => s.id);
  await results(p, '', ids);
  await unobscured(p,'#back-to-design');
  assert.equal(await p.locator(`${library} [id^=resume-]`).count(), 0);
  row.groups = await p.locator(`${library} details`).evaluateAll(groups => groups.map(group => ({
    family:group.querySelector('summary').textContent.trim(),
    ids:[...group.querySelectorAll('[id^=create-]')].map(b => b.id.slice(7)).sort(),
  })));
  assert.deepEqual(row.groups, [...new Set(offered.map(s => s.family))].sort().map(family => ({
    family, ids:offered.filter(s => s.family === family).map(s => s.id).sort(),
  })));
  row.presets = {};
  for (const {id, name, presets} of offered) {
    assert((await p.textContent(`#description-${id}`)).trim(), id);
    assert((await p.getAttribute(`#create-${id}`, 'aria-label')).includes(name), id);
    assert.equal(await p.getAttribute(`#create-${id}`, 'aria-describedby'), `description-${id}`);
    const select = p.locator(`select#start-${id}`);
    assert.equal(await select.count(), Number(presets.length > 0), id);
    if (!presets.length) continue;
    assert.equal(await select.inputValue(), 'default');
    row.presets[id] = await select.locator('option:enabled').allTextContents();
    assert.deepEqual(row.presets[id], ['Defaults', ...presets.map(([label]) => label)], id);
  }
  await shot(p, row, 'families');
  await p.keyboard.type('RaCk');
  await results(p, 'RaCk', [nuc, rack]);
  await shot(p, row, 'matches');
  await p.keyboard.type('-missing');
  await results(p, 'RaCk-missing', []);
  await shot(p, row, 'empty');
  await p.keyboard.press('Tab');
  await p.locator('#clear-search:focus').waitFor();
  await p.keyboard.press('Enter');
  await results(p, '', ids);
  await p.keyboard.type('solid-part');
  await results(p, 'solid-part', []);
  await p.keyboard.press('Escape');
  await p.locator('#create:focus').waitFor();
  assert.equal(await p.locator(library).count(), 0);
  await p.keyboard.press('Enter');
  await p.locator(`${search}:focus`).waitFor();
  await p.keyboard.type('flat wash');
  await results(p, 'flat wash', ['washer']);
  // Traverse the disclosure and any intervening controls entirely by keyboard.
  row.tabOrder = [];
  for (let i = 0; i < 6; i++) {
    await p.keyboard.press('Tab');
    const focus = await p.evaluate(() => document.activeElement.id || document.activeElement.tagName);
    row.tabOrder.push(focus);
    if (focus === 'create-washer') break;
  }
  assert.equal(row.tabOrder.at(-1), 'create-washer');
  await p.keyboard.press('Enter');
  await accepted(p, row, design('washer'), 'Keyboard start');
  assert.equal(await p.getByLabel('Bore (mm)', {exact:true}).inputValue(), '5.4');
}

async function choose(p, id, preset) {
  await p.click('#create');
  await p.locator(`${search}:focus`).waitFor();
  await p.keyboard.type(id);
  await results(p, id, [id]);
  if (preset) await p.selectOption(`#start-${id}`, {label:preset});
}

async function replacement(p, row) {
  const target = design('enclosure', null, {width:112});
  const source = design('gridfinity-bin', 'Double', {height:4});
  const width = p.locator('.parameter-form input[name="/width"]');
  await width.fill('112');
  await width.press('Tab');
  await accepted(p, row, target, 'Edited destination');
  await choose(p, source.model);
  const start = p.locator('#start-gridfinity-bin');
  await start.press('ArrowDown');
  // With appearance:base-select ArrowDown opens the picker. Move from
  // the first option and commit the focused choice before reading its value.
  const picker = await start.evaluate(el => el.matches(':open'));
  await p.keyboard.press('Home');
  await p.keyboard.press('ArrowDown');
  await p.keyboard.press('ArrowDown');
  if (picker) await p.keyboard.press('Enter');
  assert.equal(await start.locator('option:checked').textContent(), 'Double');
  await shot(p, row, 'double');
  await p.click('#create-gridfinity-bin');
  await accepted(p, row, design(source.model, 'Double'), 'Double preset');
  const height = p.locator('.parameter-form input[name="/height"]');
  await height.fill('4');
  await height.press('Tab');
  await accepted(p, row, source, 'Edited source');
  await choose(p, target.model, 'Pocket');
  await p.locator('#resume-enclosure').waitFor();
  await shot(p, row, 'replace-or-resume');
  row.cancel = true;
  await p.click('#create-enclosure');
  await p.locator(library).waitFor({state:'hidden'});
  row.cancel = false;
  assert.equal(row.dismissed.length, 1);
  await layout(p);
  const e = await p.evaluate(() => probe.engine());
  assert.equal(e.revision, row.jobs.at(-1).revision);
  assert.equal(e.accepted, e.revision);
  assert.deepEqual(e.manifest.configuration, source);
  assert.equal(await p.inputValue('#model'), source.model);
  assert.equal(await height.inputValue(), '4');
  assert(await p.isEnabled('#export'));
  await choose(p, target.model);
  await p.click('#resume-enclosure');
  await accepted(p, row, target, 'Resumed destination after cancel');
  assert.equal(Number(await width.inputValue()), 112);
  await p.selectOption('#model', source.model);
  await accepted(p, row, source, 'Returned to edited source');
  assert.equal(await height.inputValue(), '4');
}

async function coupons(p, row) {
  await choose(p, 'assembly');
  await p.click('#create-assembly');
  await accepted(p, row, design('assembly'), 'Shared assembly defaults');
  for (const [id, label, parts] of [[nuc, 'M3 recess coupon', ['coupon']],
    [rack, 'Fit coupon', ['key', 'slide', 'rail-gauge', 'head']]]) {
    await choose(p, id, label);
    await p.click(`#create-${id}`);
    await accepted(p, row, design(id, label), label);
    assert.deepEqual(row.jobs.at(-1).parts, parts);
    assert.equal(await p.locator('#prototype:enabled').count(), Number(id === rack));
  }
  assert.equal(await p.locator('#rack [data-bay]').count(), 0);
  await shot(p, row, 'fit');
}

async function touch(p, row) {
  assert(await p.evaluate(() => navigator.maxTouchPoints > 0));
  assert((await p.innerText('#missing-model[role=alert]')).includes(row.missing));
  assert.equal(await p.inputValue(search), row.missing);
  assert.match(await p.innerText('#component-count'), /no results/i);
  assert.equal(await p.locator(`${library} [id^=create-]`).count(), 0);
  await unobscured(p,'#missing-model');
  await unobscured(p,'#back-to-design');
  await unobscured(p,search);
  await shot(p, row, 'unavailable');
  await p.tap('#clear-search');
  await results(p, '', offered.map(s => s.id));
  assert.equal(await p.locator('#missing-model').count(), 0);
  await p.tap('#back-to-design');
  await p.locator(library).waitFor({state:'hidden'});
  assert.equal(await p.inputValue('#model'), nuc);
  await p.tap('#create');
  await p.locator(`${search}:focus`).waitFor();
  await shot(p, row, 'library');
  await p.tap(search);
  await p.keyboard.type('layout');
  await results(p, 'layout', [grid]);
  await p.tap('#create-gridfinity-layout');
  await accepted(p, row, design(grid), 'Layout defaults');
  assert.match(await p.innerText('#grid-editor'), /6\/6 occupied/);
  await p.tap('#cell-2-1');
  await p.locator('#cell-2-0[aria-pressed=true]').waitFor();
  row.selectedCells = await p.locator('#grid-editor [id^=cell-][aria-pressed=true]')
    .evaluateAll(nodes => nodes.map(n => n.getAttribute('aria-label')).sort());
  assert.deepEqual(row.selectedCells, ['Cell 2,0: b', 'Cell 2,1: b']);
  await p.locator('#grid-editor').getByRole('button', {name:'Remove', exact:true}).tap();
  const reduced = design(grid);
  reduced.parameters.bins = reduced.parameters.bins.filter(b => b.id !== 'b');
  await accepted(p, row, reduced, 'Removed two-cell bin');
  assert.match(await p.innerText('#grid-editor'), /4\/6 occupied/);
  await p.locator('#cell-2-1').evaluate(el => el.scrollIntoView({block:'center'}));
  await shot(p, row, 'occupancy');
  await p.tap('#create');
  await p.locator(`${search}:focus`).waitFor();
  await p.tap(`${library} details:has(#create-modular-subrack) > summary`);
  await p.tap('#create-modular-subrack');
  await accepted(p, row, design(rack), 'Field defaults');
  assert.equal(await p.locator('#prototype').count(), 0);
  await p.tap('#rack [data-bay=b]');
  await p.locator('#rack [data-bay=b][aria-pressed=true]').waitFor();
  row.bay = {slot:await p.inputValue('#bay-slot'), device:await p.inputValue('#device')};
  assert.deepEqual(row.bay, {slot:'5', device:'Wide26'});
  await shot(p, row, 'bay-b');
  row.taps = await p.evaluate(() => taps);
  for (const id of ['clear-search', 'back-to-design', 'create', 'component-search', 'create-gridfinity-layout',
    'cell-2-1', 'Remove', 'Rack', 'create-modular-subrack', 'b']) assert(row.taps.includes(id), id);
}

let browser;
async function run(name, model, task) {
  const hasTouch = task === touch;
  const missing = model && !catalog.some(s => s.id === model) ? model : undefined;
  const viewport = hasTouch ? {width:390,height:844} : {width:1440,height:960};
  const route = '/customizer/?debug' + (model ? `&model=${model}` : '');
  const row = {name, route, missing, hasTouch, viewport, jobs:[], screens:[], requests:[], dismissed:[], errors:[]};
  report.cases.push(row);
  const p = await browser.newPage({viewport, hasTouch, serviceWorkers:'block'});
  p.setDefaultTimeout(30000);
  try {
    await guard(p, row);
    await p.goto(server.root + route);
    await accepted(p, row, design(missing || !model ? nuc : model), 'Initial');
    assert.deepEqual(await p.locator('#model option:enabled').evaluateAll(opts => opts.map(o => o.value)),
      catalog.map(s => s.id));
    await task(p, row);
    row.renderer = await diagnostics(p);
    assert.equal(p.url(), server.root + route);
    assert.deepEqual(p.workers().map(w => w.url()), [server.root + '/customizer/engine-worker.js']);
    for (const path of ['/customizer/engine-worker.js', '/cad/cad_worker.js', '/cad/cad_worker_bg.wasm'])
      assert.equal(row.requests.filter(r => r === path).length, 1, path);
    const {traffic, violations} = await p.evaluate(() => ({traffic:probe.traffic, violations:probe.violations}));
    row.builds = traffic.filter(t => t.kind === 'build').map(t => t.revision);
    assert.deepEqual(row.builds, row.jobs.map(j => j.revision), 'Unexpected builds during discovery or cancellation');
    assert.deepEqual(violations, []);
    assert.deepEqual(await p.locator('[role=alert]').allTextContents(), []);
    assert.deepEqual(row.errors, []);
    console.log('PASS', name, row.jobs.map(j => j.label).join(' → '));
  } catch (e) {
    row.failure = e.stack;
    row.last = await p.locator('footer output, [role=alert], #component-count, :focus').allTextContents().catch(() => []);
    await p.screenshot({path:join(dir, `${name}-failure.png`)}).catch(() => {});
    console.error('FAIL', name, row.last, row.errors, e);
  } finally {
    await p.close();
  }
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args, headless:process.env.HEADED !== '1'});
  report.chromium = browser.version();
  await run('keyboard', null, keyboard);
  await run('replacement', 'enclosure', replacement);
  await run('coupons', 'solid-part', coupons);
  await run('touch', 'subrack-part', touch);
  assert.deepEqual(report.cases.filter(c => c.failure || c.errors.length).map(c => c.name), [], 'See library8.json');
} finally {
  await browser?.close();
  server.close();
  writeFileSync(join(dir, 'library8.json'), JSON.stringify(report, null, 2)+'\n', {flag:'wx'});
}
