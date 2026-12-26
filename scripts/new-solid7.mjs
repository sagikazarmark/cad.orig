// DIST=dist node scripts/new-solid7.mjs FRESH_DIR
import assert from 'node:assert/strict';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir, 'Usage: node scripts/new-solid7.mjs FRESH_DIR');
mkdirSync(dir, {recursive:true});
const fixture = 'examples/solid/plate.json';
const plate = JSON.parse(readFileSync(fixture, 'utf8'));
const replacement = 'Applying a new part replaces the solid part in this tab. Cancel to download its JSON first.';
const server = await serve(process.env.DIST || 'dist', {'Cache-Control':'no-store'});
const studio = '/cad-studio/?parts&debug';
const report = {cases:[]};
const button = (root, name) => root.getByRole('button', {name, exact:true});
const history = p => p.locator('.inputs').evaluate(({dataset:d}) => [+d.revision, +d.undo, +d.redo]);
const settle = p => p.evaluate(() => probe.settle());

async function ready(p, model, after = 0) {
  await p.waitForFunction(([model, after]) => {
    const e = probe.engine();
    return e?.failure || (e?.can_export && e.accepted > after && e.revision === e.accepted &&
      e.manifest.configuration.model === model && probe.frames()[0]?.revision === e.accepted &&
      document.querySelector('#export:enabled'));
  }, [model, after]);
  const e = await p.evaluate(() => probe.engine());
  assert(!e.failure, e.status);
  assert.equal(await p.inputValue('#model'), model);
  return e.manifest;
}

async function escapeChooser(p, result) {
  await p.locator('.new-solid').waitFor();
  assert.equal(await p.inputValue('#model'), result.model);
  // Allow the mount focus callback to run. No click, Tab or locator.press to supply focus.
  await settle(p);
  result.focus = await p.evaluate(() => document.activeElement.id || document.activeElement.tagName);
  assert.equal(await p.locator('main #find-operation:focus').count(), 1, `Focus: ${result.focus}`);
  await p.keyboard.press('Escape');
  await p.locator('.new-solid').waitFor({state:'detached'});
  const restored = await ready(p, result.model);
  assert.equal(await p.locator('header[inert], #create').count(), 0);
  if (result.model === plate.model) {
    await p.locator('main.modeling #find-operation').waitFor();
    assert.deepEqual(await history(p), [0,0,0]);
    assert.equal(restored.configuration.parameters.root.id, 'block');
    assert.equal(restored.configuration.parameters.parameters[0].expr.literal.value, 10);
  } else {
    assert.equal(await p.locator('main.modeling, #find-operation, .inputs .parameter-form').count(), 0);
    await p.getByText(/^Read-only preview\./).waitFor();
  }
  assert(await p.isEnabled('#new-part'));
  return restored.configuration;
}

async function importPlate(p) {
  const start = await ready(p, 'nuc-rackmount');
  await p.setInputFiles('#import', fixture);
  const imported = await ready(p, plate.model, start.revision);
  assert.deepEqual(imported.configuration, plate);
  assert.deepEqual(await history(p), [0,0,0]);
  return imported.revision;
}

async function replace(p, result) {
  const before = result.confirmations.length;
  await p.click('#new-part');
  assert.deepEqual(result.confirmations.slice(before), [replacement]);
  await p.locator('.new-solid').waitFor();
}

async function apply(p, result, shape, previous) {
  await replace(p, result);
  await button(p, shape).click();
  await p.click('#part-apply');
  const {configuration:{parameters:part}} = await ready(p, plate.model, previous);
  await settle(p);
  assert.equal(part.history.length, 1);
  assert.deepEqual(Object.keys(part.history[0].op), [shape.toLowerCase()]);
  assert.equal(part.root.id, part.history[0].id);
  result.after = {
    history:await history(p),
    markers:await p.locator('[data-marker]').evaluateAll(nodes => nodes.map(n => n.dataset.marker)),
    inspection:await p.locator('.inspection-display input:checked').evaluateAll(nodes => nodes.map(n => n.id)),
  };
  assert.deepEqual(result.after, {history:[0,0,0], markers:[], inspection:[]});
  assert.equal(await p.locator('#row-holes, [data-tool-frame], #distance, .stage strong').count(), 0);
  assert.equal(await p.getAttribute('#measure', 'aria-pressed'), 'false');
  for (const id of ['#preview-draft', '#fine', '#isolate']) assert.equal(await p.isChecked(id), false, id);
  for (const id of ['#part-undo', '#part-redo']) assert(await p.isDisabled(id), id);
}

async function replaceUnedited(p, result) {
  const revision = await importPlate(p);
  // Keep the output mesh visible: Fine and Isolate suppress tool axes.
  await p.click('.inspection-display summary');
  await p.check('#preview-draft');
  await p.click('#measure');
  await p.click('details:has([data-tool-frame]) > summary');
  result.frame = 'holes.tool/array/1/1';
  await p.click(`[data-tool-frame="${result.frame}"]`);
  const marker = p.locator(`[data-marker="${result.frame}"]`);
  await marker.waitFor();
  await p.locator('[data-marker="A"]').waitFor();
  result.before = await history(p);
  assert.deepEqual(result.before, [0,0,0]);
  await replace(p, result);
  await p.click('#part-cancel');
  assert.deepEqual((await ready(p, plate.model)).configuration, plate);
  await marker.waitFor();
  result.restored = await marker.getAttribute('data-marker');
  assert.equal(result.restored, result.frame);
  assert.deepEqual(await history(p), result.before);
  assert(await p.isChecked('#preview-draft'));
  await apply(p, result, 'Box', revision);
}

async function replaceEdited(p, result) {
  let revision = await importPlate(p);
  // Populate both stacks independently of the revision-zero marker regression.
  for (const width of [102,104]) {
    await p.click('#row-width');
    await p.fill('#part-text', `${width}mm`);
    await p.click('#part-apply');
    revision = (await ready(p, plate.model, revision)).revision;
  }
  await p.click('#part-undo');
  revision = (await ready(p, plate.model, revision)).revision;
  result.before = await history(p);
  assert.deepEqual(result.before, [3,1,1]);
  await p.click('#row-tool');
  await p.click('.inspection-display summary');
  await p.check('#fine');
  await p.check('#isolate');
  await p.getByText('Isolated Tool · display only', {exact:true}).waitFor();
  assert(await p.isChecked('#fine'));
  await apply(p, result, 'Cylinder', revision);
}

async function promote(p, result) {
  const original = await ready(p, plate.model);
  assert.equal(await p.locator('#assembly-snapshot').count(), 0);
  await p.click('#prepare');
  const workspace = p.locator('#workspace');
  const status = workspace.locator('.prepare-tools [role=status]');
  await workspace.locator('#arrange:enabled').waitFor();
  assert.equal(await status.innerText(), 'Standalone · unsaved');
  await p.click('#arrange');
  await p.locator('#copy-1').waitFor();
  await button(workspace, 'Keep in session').click();
  await workspace.locator('.prepare-tools').getByText('Session only', {exact:true}).waitFor();
  await button(workspace, '← Design').click();
  await workspace.waitFor({state:'detached'});
  // Observe the existing editor before any interaction can cause another render.
  result.snapshotReady = await p.locator('main:not([inert]) #assembly-snapshot:enabled').isVisible();
  assert(result.snapshotReady, 'Missing snapshot action on return to Design');
  await p.click('#assembly-snapshot');
  const assembly = await ready(p, 'assembly', original.revision);
  await p.click('#projects');
  const [backup] = await Promise.all([p.waitForEvent('download'), p.click('#backup')]);
  const project = JSON.parse(readFileSync(await backup.path(), 'utf8'));
  assert.equal(project.project_version, 2);
  result.models = project.documents.map(doc => doc.design.model);
  assert.deepEqual(result.models, [plate.model, 'assembly']);
  const [solid, snapshot] = project.documents;
  assert.equal(project.active, snapshot.id);
  assert.deepEqual(solid.design, original.configuration);
  assert.equal(solid.plan.document, solid.id);
  assert.equal(solid.plan.revision, solid.revision);
  result.copies = solid.plan.copies.map(({id, plate}) => ({id, plate}));
  assert.deepEqual(result.copies, [{id:1, plate:1}]);
  assert.deepEqual(snapshot.design, assembly.configuration);
  const {definitions, instances} = snapshot.design.parameters;
  assert.equal(definitions.length, 1);
  assert.deepEqual(definitions[0].component, solid.design);
  assert.equal(instances.length, 1);
  assert.equal(instances[0].definition, definitions[0].id);
}

let browser;
async function check(name, query, expected, run) {
  const result = {name, route:studio + query, errors:[], confirmations:[]};
  report.cases.push(result);
  const p = await browser.newPage({viewport:{width:1440, height:960}});
  p.setDefaultTimeout(20000);
  p.on('pageerror', e => result.errors.push(String(e)));
  p.on('console', m => { if (m.type() === 'error') result.errors.push(m.text()); });
  p.on('response', r => { if (r.status() >= 400) result.errors.push(`${r.status()} ${r.url()}`); });
  p.on('dialog', d => {
    if (d.type() === 'confirm' && d.message() === replacement && result.confirmations.length < expected) {
      result.confirmations.push(d.message());
      return d.accept();
    }
    result.errors.push(`Unexpected ${d.type()}: ${d.message()}`);
    return d.dismiss();
  });
  try {
    await p.addInitScript(() => Object.defineProperty(navigator, 'gpu', {value:undefined}));
    await p.addInitScript(observe);
    await p.goto(server.root + result.route);
    await run(p, result);
    assert.deepEqual(result.errors, []);
    assert.deepEqual(result.confirmations, Array(expected).fill(replacement));
    console.log('PASS', name);
  } catch (error) {
    result.failure = error.stack;
    console.error('FAIL', name, result.errors, error);
  } finally {
    await p.close();
  }
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args});
  report.browser = browser.version();
  await check('New Part route → Escape', '&new', 0, async (p, result) => {
    result.model = plate.model;
    await escapeChooser(p, result);
  });
  await check('New Part over rack → Escape', '&new&model=nuc-rackmount', 0, async (p, result) => {
    result.model = 'nuc-rackmount';
    await escapeChooser(p, result);
  });
  await check('Washer → New Part → Escape', '&model=washer', 0, async (p, result) => {
    result.model = 'washer';
    const original = await ready(p, result.model);
    await p.click('#new-part');
    assert.deepEqual(await escapeChooser(p, result), original.configuration);
  });
  await check('Plate at revision zero → Cancel → Box', '&model=nuc-rackmount', 2, replaceUnedited);
  await check('Plate with undo, redo and inspection → Cylinder', '&model=nuc-rackmount', 1, replaceEdited);
  await check('Standalone solid → session plan → assembly snapshot', '&model=solid-part', 0, promote);
  assert.deepEqual(report.cases.filter(c => c.failure).map(c => c.name), [], 'See new-solid7.json');
} finally {
  await browser?.close();
  server.close();
  writeFileSync(join(dir, 'new-solid7.json'), JSON.stringify(report, null, 2)+'\n', {flag:'wx'});
}
