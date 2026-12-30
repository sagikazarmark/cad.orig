// DIST=dist node scripts/plan-history7.mjs RESULTS_DIR
import assert from 'node:assert/strict';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir, 'Usage: node scripts/plan-history7.mjs RESULTS_DIR');
mkdirSync(dir, {recursive:true});
const server = await serve(process.env.DIST || 'dist', {'Cache-Control':'no-store'});
const report = {cases:[]};
const button = (root, name) => root.getByRole('button', {name, exact:true});
const planButton = (p, name) => button(p.locator('#workspace'), name);
const settle = p => p.evaluate(() => probe.settle());
const history = p => p.locator('.inputs').evaluate(({dataset:d}) => [+d.revision, +d.undo, +d.redo]);
const labels = p => p.locator('#workspace .prep-row:visible > span:first-child:visible').allInnerTexts();
const poses = p => p.locator('#bed .prep-copy').evaluateAll(nodes =>
  nodes.map(n => [n.id, n.getAttribute('style'), n.querySelector('strong').innerText]));
const status = p => p.locator('#workspace .prepare-tools [role=status]').innerText();
const standalone = 'Design: Standalone · unsaved';

async function accepted(p, after = 0) {
  await p.waitForFunction(after => {
    const e = probe.engine();
    return e?.failure || (e?.can_export && e.accepted > after && e.revision === e.accepted &&
      probe.frames()[0]?.revision === e.accepted);
  }, after);
  const e = await p.evaluate(() => probe.engine());
  assert(!e.failure, e.status);
  assert.equal(e.manifest.revision, e.accepted);
  return e.manifest;
}

async function shortcut(p, redo = false) {
  await p.keyboard.press(redo ? 'Control+Shift+z' : 'Control+z');
  await settle(p);
}

async function grid(p, result, arranged) {
  // c and d share one recipe. Duplicate c, so indexing labels by either
  // definition or copy number cannot produce all three correct labels.
  const original = result.labels;
  const bins = result.app === 'customizer'
    ? ['Bin a', 'Bin b', 'Bin c', 'Bin d']
    : ['A', 'B', 'C', 'D'];
  assert.deepEqual(original.slice(1), bins.map((bin, i) => `#${i+2} · ${bin}`));
  const bedLabels = await p.locator('#bed .prep-copy span').allInnerTexts();
  assert.deepEqual(bedLabels.slice(1), bins);
  await p.locator('.prep-row').nth(3).click();
  await planButton(p, 'Duplicate').click();
  await p.locator('.placement-status').getByText(/1 copy awaiting placement/).waitFor();
  result.duplicate = await labels(p);
  assert.deepEqual(result.duplicate, [...original, `#6 · ${bins[2]}`]);
  await p.locator('.placement-fields h2').filter({hasText:`Copy #6 · ${bins[2]}`}).waitFor();
  await shortcut(p);
  assert.deepEqual(await labels(p), original);
  await shortcut(p, true);
  assert.deepEqual(await labels(p), result.duplicate);
  await shortcut(p);
  assert.deepEqual(await labels(p), original);
  assert.deepEqual(await poses(p), arranged);

  // Leave the duplicate on the redo stack. Escape must restore the live
  // position before pointerup and preserve both sides of the history.
  const copy = p.locator('#copy-4');
  await copy.scrollIntoViewIfNeeded();
  const box = await copy.boundingBox();
  const x = box.x + box.width / 2, y = box.y + box.height / 2;
  await p.mouse.move(x, y);
  await p.mouse.down();
  try {
    await p.mouse.move(x - 24, y - 24, {steps:5});
    await settle(p);
    const moved = await copy.boundingBox();
    result.drag = {before:arranged[3], held:(await poses(p))[3],
      delta:[moved.x - box.x, moved.y - box.y],
      focus:await p.evaluate(() => document.activeElement.id || document.activeElement.tagName)};
    assert(result.drag.delta.every(d => d < -10), 'Expected a visible drag up and left');
    assert.notEqual(result.drag.held[1], result.drag.before[1], 'Copy did not move while held');
    assert(await p.isDisabled('#plan-undo'));
    await p.keyboard.press('Escape');
    await settle(p);
    const canceled = await poses(p);
    result.drag.canceled = canceled[3];
    assert.deepEqual(canceled, arranged, 'Escape must restore the positions before release');
  } finally {
    await p.mouse.up();
  }
  await settle(p);
  assert.deepEqual(await poses(p), arranged);
  assert(await planButton(p, 'Redo').isEnabled(), 'Canceled drag cleared redo');
  const gap = p.locator('#workspace').getByLabel('Gap',{exact:true});
  await gap.focus();
  await gap.press('Control+a');
  await p.keyboard.type('8');
  await p.locator('#save-plan:disabled').waitFor();
  await shortcut(p);
  assert.equal(await gap.inputValue(),'5','A field owns its native undo');
  assert.deepEqual(await poses(p),arranged);
  await gap.press('Escape');
  await planButton(p,'Redo').and(p.locator(':enabled')).waitFor();
  await p.locator('.prep-row').nth(3).click();
}

async function prepare(p, result, design, count) {
  const start = await p.evaluate(() => probe.traffic.length);
  await p.click('#prepare');
  await p.locator('#bed').waitFor();
  assert(await p.locator('main').evaluate(el => el.inert));
  assert.equal(await status(p), `${standalone} · Temporary plan`);
  assert(await p.isDisabled('#plan-undo'));
  assert(await planButton(p, 'Redo').isDisabled());
  result.labels = await labels(p);
  assert.equal(result.labels.length, count);
  assert.deepEqual(await poses(p), []);
  await p.click('#arrange');
  await p.locator(`#copy-${count}`).waitFor();
  const arranged = await poses(p);
  assert.deepEqual(arranged.map(([id]) => id), result.labels.map((_, i) => `copy-${i+1}`));
  assert.equal(await status(p), `${standalone} · Plan unsaved`);
  assert.match(await p.innerText('#keep-plan'), /create a session project/);
  assert.match(await p.innerText('#fit-check'), /Test close fits.*STEP excludes plate edits/);
  for (const row of await p.locator('#workspace .prep-row').allInnerTexts())
    assert.match(row, /P1 · (0|90|180|270)°$/);
  assert.deepEqual(await labels(p), result.labels);
  if (result.model === 'gridfinity-layout') await grid(p, result, arranged);

  // One undo reaches the empty bed, even after the canceled Gridfinity drag.
  await shortcut(p);
  assert.deepEqual(await poses(p), []);
  assert.equal(await status(p), `${standalone} · Temporary plan`);
  assert(await p.isDisabled('#plan-undo'));
  assert(await planButton(p, 'Redo').isEnabled());
  await shortcut(p, true);
  assert.deepEqual(await poses(p), arranged);
  assert.deepEqual(await labels(p), result.labels);
  assert.equal(await status(p), `${standalone} · Plan unsaved`);
  assert(await p.isEnabled('#plan-undo'));

  await planButton(p, '← Design').click();
  await p.locator('#workspace').waitFor({state:'detached'});
  await p.locator('main:not([inert]) #prepare:enabled').waitFor();
  await settle(p);
  result.focus = await p.evaluate(() => document.activeElement.id || document.activeElement.tagName);
  result.status = await p.textContent('footer output');
  assert.equal(result.status, `${result.parts ? 'Build: ' : ''}Ready · build ${design.revision}`);
  assert.equal(await p.textContent('#save-status'), 'Session only');
  assert.equal(result.discards, 1);
  assert.deepEqual(await accepted(p), design);
  result.requests = await p.evaluate(start => probe.traffic.slice(start).map(t => [t.kind, t.ext]), start);
  assert.deepEqual(result.requests, [['export', 'stock']]);
}

async function readOnly(p) {
  await p.getByText('Read-only preview. You can inspect, prepare and export this solid.',
    {exact:true}).waitFor();
  assert.equal(await p.locator('main.modeling, #new-part, .part-row, #part-apply, #part-undo, #part-redo, #find-operation, .inputs .parameter-form').count(), 0);
}

async function gridMode(p, app) {
  if (app === 'customizer') {
    await p.locator('#grid-editor').waitFor();
  } else {
    await p.getByText(/^Read-only preview\./).waitFor();
    assert.equal(await p.locator('#grid-editor, #cell-1-1, .inputs .parameter-form').count(), 0);
    assert.equal(await button(p, 'Open as editable assembly').count(), 0);
  }
}

async function exercise(p, result) {
  const {app, model, parts} = result;
  result.url = `${server.root}/${app}/?debug&model=${model}${parts ? '&parts' : ''}`;
  await p.goto(result.url);
  let original = await accepted(p);
  assert.equal(original.configuration.model, model);
  assert.equal(await p.inputValue('#model'), model);
  result.workers = p.workers().map(worker => worker.url());
  assert.deepEqual(result.workers, [`${server.root}/${app}/engine-worker.js`]);
  assert.equal(await p.locator('#create').count(), Number(app === 'customizer'));
  assert.equal(await p.locator('#new-part').count(), Number(parts));
  if (model === 'gridfinity-layout') {
    await gridMode(p, app);
    await prepare(p, result, original, 5);
    await gridMode(p, app);
    return;
  }
  if (model === 'solid-part' && !parts) {
    await readOnly(p);
    await prepare(p, result, original, 1);
    await readOnly(p);
    return;
  }

  if (parts) {
    assert.deepEqual(await history(p), [0,0,0]);
    await p.click('#row-size');
    await p.fill('#part-text', '12mm');
    await p.click('#part-apply');
  } else {
    const fixture = 'examples/attached.json';
    await p.setInputFiles('#import', fixture);
    original = await accepted(p, original.revision);
    assert.deepEqual(original.configuration, JSON.parse(readFileSync(fixture)));
    assert(await button(p, 'Undo').isDisabled());
    await p.click('[data-instance="base"]');
    await p.fill('input[name=x]', '5');
    await button(p, 'Apply').click();
  }
  const edited = await accepted(p, original.revision);
  if (parts) {
    assert.equal(edited.configuration.parameters.parameters[0].expr.literal.value, 12);
    assert(Math.abs(edited.parts[0].volume_mm3 - 12**3) < .001);
    result.history = await history(p);
    assert.deepEqual(result.history, [1,1,0]);
  } else {
    const expected = structuredClone(original.configuration);
    expected.parameters.instances[0].translation[0] = 5;
    assert.deepEqual(edited.configuration, expected);
    assert.equal(edited.instances.length, 4);
    assert.deepEqual(edited.parts.filter(part => part.reference).map(part => part.id), ['clearance']);
  }
  await prepare(p, result, edited, parts ? 1 : 3);
  if (parts) {
    assert.deepEqual(await history(p), result.history);
  } else {
    assert.deepEqual(result.labels, ['#1 · Mounting plate', '#2 · Left spacer', '#3 · Right spacer']);
  }
  await button(p, 'Undo').click();
  const restored = await accepted(p, edited.revision);
  assert.deepEqual(restored.configuration, original.configuration);
  assert(await button(p, 'Undo').isDisabled());
  assert(await button(p, 'Redo').isEnabled());
  result.revisions = [original.revision, edited.revision, restored.revision];
}

let browser;
try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args});
  report.browser = browser.version();
  for (const [app, model, parts] of [
    ['customizer','gridfinity-layout',false],
    ['cad-studio','solid-part',true],
    ['cad-studio','solid-part',false],
    ['customizer','assembly',false],
    ['customizer','solid-part',false],
    ['cad-studio','assembly',false],
    ['cad-studio','gridfinity-layout',false],
  ]) {
    const p = await browser.newPage({viewport:{width:1440, height:960}});
    const result = {app, model, parts, errors:[], discards:0};
    report.cases.push(result);
    p.setDefaultTimeout(20000);
    p.on('pageerror', e => result.errors.push(String(e)));
    p.on('console', m => { if (m.type() === 'error') result.errors.push(m.text()); });
    p.on('response', r => { if (r.status() >= 400) result.errors.push(`${r.status()} ${r.url()}`); });
    p.on('dialog', d => {
      if (d.type() === 'confirm' && d.message() === 'Discard unsaved plan changes?') {
        result.discards++;
        return d.accept();
      }
      result.errors.push(`Unexpected ${d.type()}: ${d.message()}`);
      return d.dismiss();
    });
    await p.addInitScript(() => Object.defineProperty(navigator, 'gpu', {value:undefined}));
    await p.addInitScript(observe);
    try {
      await exercise(p, result);
      assert.deepEqual(result.errors, []);
      assert.equal(result.focus, 'prepare', 'Return focus to #prepare');
      console.log('PASS', app, model, {parts, focus:result.focus});
    } catch (error) {
      result.failure = error.stack;
      console.error('FAIL', app, model, {parts}, result.errors, error);
    } finally {
      await p.close();
    }
  }
  assert.equal(report.cases.filter(c => c.failure).length, 0, 'See plan-history.json for failures');
} finally {
  await browser?.close();
  server.close();
  writeFileSync(join(dir, 'plan-history.json'), JSON.stringify(report, null, 2)+'\n', {flag:'wx'});
}
