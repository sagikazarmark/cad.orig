// DIST=dist node scripts/switch7.mjs RESULTS_DIR
// One page and one session-only project per app. Never reload between workspace visits.
import assert from 'node:assert/strict';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {diagnostics, serve, session} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir, 'Usage: node scripts/switch7.mjs RESULTS_DIR');
mkdirSync(dir, {recursive:true});
const fixture = name => JSON.parse(readFileSync(`examples/${name}.json`, 'utf8'));
const documents = [
  fixture('attached'), fixture('solid/plate'),
  {format_version:1, model:'washer', model_version:1,
    parameters:{outside_diameter:12, bore:5.4, thickness:2}},
  fixture('solid/plate'), fixture('gridfinity-layout'), fixture('gridfinity-layout'),
].map((design, i) => ({
  design, id:String(i+1).repeat(32), name:design.model, revision:1, trashed:false, origin:null,
}));
const [assembly, solid, washer, otherSolid, firstGrid, secondGrid] = documents;
firstGrid.name = 'S'.repeat(128);
secondGrid.name = 'W'.repeat(128);
secondGrid.origin = {kind:'variant', source:firstGrid.id, revision:firstGrid.revision};
const project = {project_version:1, id:'0'.repeat(32), name:'Switch', active:assembly.id, documents};
const server = await serve(process.env.DIST || 'dist');
const report = {app:'cad-studio', cycles:[], customizer:{app:'customizer'}};

// Chromium counts actual live registrations (including delegated handlers).
// Compare like-for-like mounts; leave add/remove, capture and once semantics intact.
async function listenerCounts(cdp) {
  const {result, exceptionDetails} = await cdp.send('Runtime.evaluate', {
    includeCommandLineAPI:true, returnByValue:true, expression:`(() => {
      const counts = {};
      for (const target of [window, document, ...document.querySelectorAll('*')]) {
        const scope = target === window ? 'window' : target === document ? 'document' : 'elements';
        for (const [type, handlers] of Object.entries(getEventListeners(target))) {
          if (!['keydown','keyup','keypress','beforeunload','visibilitychange'].includes(type)) continue;
          const key = scope + ':' + type;
          counts[key] = (counts[key] || 0) + handlers.length;
        }
      }
      return counts;
    })()`,
  });
  assert(!exceptionDetails, result.description);
  const counts = result.value;
  assert(counts['document:keydown'] || counts['elements:keydown'], 'Missing application key listeners');
  return counts;
}

async function run(result, input, exercise) {
  const {page:p, browser, errors} = await session({noGpu:true});
  const cad = result.app === 'cad-studio';
  const root = `${server.root}/${result.app}/`;
  Object.assign(result, {browser:browser.version(), errors, visits:[], workers:[], downloads:0});
  const button = name => p.getByRole('button', {name, exact:true});
  const settle = () => p.evaluate(() => probe.settle());
  const hit = index => p.waitForFunction(i => probe.frames()[0]?.hit?.instance === i, index);
  const pressed = selector => p.locator(selector).getAttribute('aria-pressed');
  const baselines = new Map();
  let cdp, primary, revision = 0;

  p.on('worker', worker => {
    const record = {path:new URL(worker.url()).pathname, closed:false};
    result.workers.push(record);
    worker.on('close', () => { record.closed = true; });
  });
  p.on('download', () => result.downloads++);
  p.on('dialog', d => {
    errors.push(`Unexpected ${d.type()}: ${d.message()}`);
    return d.dismiss();
  });

  async function listeners(workspace) {
    const counts = await listenerCounts(cdp);
    result.visits.push({workspace, revision, listeners:counts, workers:p.workers().length});
    if (!baselines.has(workspace)) baselines.set(workspace, counts);
    assert.deepEqual(counts, baselines.get(workspace), `${workspace} listener counts changed`);
  }

  async function accepted(doc) {
    await p.waitForFunction(previous => {
      const e = probe.engine();
      return e?.failure || (e?.can_export && e.accepted > previous && e.accepted === e.revision &&
        probe.frames()[0]?.revision === e.accepted && document.querySelector('#export:enabled'));
    }, revision);
    const e = await p.evaluate(() => probe.engine());
    assert(!e.failure, e.status);
    assert.equal(e.revision, ++revision, 'One build revision per open or command');
    assert.deepEqual(e.manifest.configuration, doc.design);
    assert.deepEqual(errors, []);
  }

  async function visit(doc, {importing = false, display} = {}) {
    await p.click('#projects');
    const row = `[data-document="${doc.id}"]`;
    if (importing) {
      await p.getByLabel('Open in session', {exact:true}).setInputFiles({
        name:'switch.cadproject.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(input)),
      });
    } else {
      await Promise.all([display?.waitForEvent('close'), p.click(`${row}[aria-pressed=false]`)]);
    }
    await p.locator(`${row}[aria-pressed=true]`).waitFor();
    assert.deepEqual(await p.locator('#library [data-requires]').evaluateAll(nodes =>
      nodes.map(n => [n.dataset.requires, n.textContent, n.id,
        n.parentElement.querySelector('[data-document]').getAttribute('aria-describedby')])),
    input.documents.map(({id, design}) => [id, `Requires ${design.model} v${design.model_version}`,
      `requires-${id}`, `requires-${id}`]));
    assert.deepEqual(await p.locator('#library [data-compare]').evaluateAll(nodes =>
      nodes.map(n => n.dataset.compare)), input.documents.filter(d => d.id !== doc.id &&
        d.design.model === doc.design.model && d.design.model_version === doc.design.model_version).map(d => d.id));
    if (doc === secondGrid) {
      await p.setViewportSize({width:320,height:760});
      await p.click(`[data-compare="${firstGrid.id}"]`);
      await p.locator('#comparison:focus').waitFor();
      assert.deepEqual(await p.locator('#comparison p').allTextContents(),
        [`${firstGrid.name} → ${secondGrid.name} · 0 parameter differences. Geometry unchecked.`]);
      assert.equal(await p.locator('#open-source').innerText(), `Open current source · ${firstGrid.name}`);
      const bounds = await p.locator('#library, #comparison, #open-source, [data-document]').evaluateAll(nodes =>
        nodes.map(n => [n.id, n.scrollWidth, n.clientWidth, n.scrollHeight, n.clientHeight]));
      assert(bounds.every(([id,w,width,h,height]) => w <= width && (id === 'library' || h <= height)),
        JSON.stringify(bounds));
      await p.setViewportSize({width:1440,height:960});
    }
    await p.click('#close-projects');
    await p.locator('#projects:focus').waitFor();
    await accepted(doc);
    await settle();
    assert.equal(p.workers().length, 1);
    assert.equal(p.workers()[0], primary, 'Main CAD worker replaced on switch');
    assert.equal(await p.inputValue('#switch-document'), doc.id);
    assert.equal(await p.getAttribute('main','data-model'),doc.design.model);
    assert.equal(await p.locator('#create').count(), Number(!cad));
    assert.equal(await p.locator('#new-part').count(), Number(cad));
    assert.match(await p.innerText('#projects'),/^Projects/);
    for (const id of ['save','bundle','prepare']) assert(await p.isEnabled('#'+id), id);
    assert.equal(await p.evaluate(() => probe.frames()[0].hit), null);
    assert.equal(await button('Clear selection').count(), 0);
    assert.equal(await p.locator('#distance, [data-marker], #workspace, #part-apply').count(), 0);
    assert.equal(await p.getByText('Fine mesh · display only').count(), 0);
    if (doc === assembly || doc.design.model === 'solid-part') assert.equal(await pressed('#measure'), 'false');
    await listeners(doc.design.model);

    const readOnly = cad && (doc === washer || doc === firstGrid || doc === secondGrid);
    if (readOnly) {
      await p.getByText(/^Read-only preview\./).waitFor();
      assert.equal(await p.locator('#grid-editor, #cell-1-1, .inputs .parameter-form').count(), 0);
      assert.equal(await p.getByLabel('Edit all identical bins').count(), 0);
      assert.equal(await button('Open as editable assembly').count(), 0);
    }
    if (doc === assembly || doc === washer || readOnly) {
      assert.equal(await p.locator('#find-operation, #part-undo, #part-redo').count(), 0);
      for (const key of ['/', 'Control+z', 'Control+Shift+z']) {
        await p.locator('#fit').press(key);
        await settle();
        assert.equal(await p.evaluate(() => window.lastKey.defaultPrevented), false, `Stale shortcut ${key}`);
        assert.equal(await p.evaluate(() => document.activeElement.id), 'fit');
        assert.equal(await p.evaluate(() => probe.engine().revision), revision);
      }
    }
  }

  try {
    cdp = await p.context().newCDPSession(p);
    await p.setViewportSize({width:1440, height:960});
    await p.addInitScript(observe);
    await p.addInitScript(() => window.addEventListener('keydown', e => { window.lastKey = e; }, true));
    result.url = `${root}?parts&debug&model=washer`;
    await p.goto(result.url);
    await accepted(washer);
    primary = p.workers()[0];
    assert.equal(primary.url(), `${root}engine-worker.js`);
    result.device = await diagnostics(p);
    await exercise({p, primary, button, settle, hit, pressed, listeners, accepted, visit, revision:() => revision});
    await visit(washer);
    const [backup] = await Promise.all([p.waitForEvent('download'), p.locator('#fit').press('Control+s')]);
    const saved = JSON.parse(readFileSync(await backup.path(), 'utf8'));
    assert.deepEqual(saved, {...input, id:saved.id, active:washer.id});
    await settle();
    assert.equal(result.downloads, 1);
    // Each Studio visit uses separate validation and fine-display workers.
    assert.deepEqual(result.workers.map(w => w.closed), cad ? [false,...Array(6).fill(true)] : [false]);
    result.builds = await p.evaluate(() => probe.traffic.filter(t => t.kind === 'build').map(t => t.revision));
    assert.deepEqual(result.builds, Array.from({length:revision}, (_, i) => i+1));
    assert.deepEqual(await p.evaluate(() => probe.violations), []);
    assert.deepEqual(errors, []);
    result.passed = true;
  } catch (error) {
    result.failure = error.stack;
    console.error(result.app, errors, (await p.locator('body').innerText()).slice(0,1200));
    throw error;
  } finally {
    // Keep the observed worker lifetimes before teardown closes the primary.
    result.workers = structuredClone(result.workers);
    await browser.close();
  }
}

async function measureAssembly({p, pressed, button, hit}, cycle) {
  assert.equal(await pressed('[data-instance=base]'), 'true');
  assert(await button('Undo').isDisabled());
  await p.click('#measure');
  await p.click('[data-measure=left_hole]');
  await p.click('[data-measure=right_hole]');
  await p.waitForFunction(() => document.querySelector('[data-marker="A"]') &&
    document.querySelector('[data-marker="B"]'));
  await p.click('[data-instance=spacer-left]');
  await hit(1);
  cycle.anchors = await p.innerText('#distance');
  assert.match(cycle.anchors, /ΔXYZ 48\.000, 0\.000, 0\.000\s+Analytic · 48\.000 mm/);
  await button('Clear selection').waitFor();
}

async function editSolid({p, primary, button, pressed, settle, hit, accepted, listeners, visit, revision}, cycle) {
  const history = () => p.locator('.inputs').evaluate(({dataset:d}) => [+d.revision, +d.undo, +d.redo]);
  async function command(width, expected, key) {
    if (key) await p.locator('#fit').press(key);
    else {
      await p.click('#row-width');
      await p.fill('#part-text', `${width}mm`);
      await p.press('#part-text', 'Enter');
      await p.waitForSelector('#review-edit:focus');
      await p.keyboard.press('Tab');
      await p.waitForSelector('#review-edit summary:focus');
      await p.keyboard.press('Tab');
      await p.waitForSelector('#part-apply:focus');
      await p.keyboard.press('Enter');
    }
    solid.design.parameters.parameters[0].expr.literal.value = width;
    solid.revision++;
    await accepted(solid);
    assert.deepEqual(await history(), expected);
  }

  assert.equal(await pressed('#row-holes'), 'true');
  assert.deepEqual(await history(), [0,0,0]);
  // Isolate validator and fine mesh lifetimes from transient draft previews.
  await p.click('.inspection-display summary');
  await p.uncheck('#preview-draft');
  await p.click('.inspection-display summary');
  // Two edits make a double undo observable even when the second build is coalesced.
  const width = solid.design.parameters.parameters[0].expr.literal.value;
  await command(width+2, [1,1,0]);
  await command(width+4, [2,2,0]);

  // Operation search leaves model undo enabled. Use real typing for Chromium's undo stack.
  await p.locator('#fit').press('/');
  await p.locator('#find-operation:focus').waitFor();
  await p.keyboard.type('b');
  assert.equal(await p.inputValue('#find-operation'), 'b');
  assert(await p.isEnabled('#part-undo'));
  await p.keyboard.press('Control+z');
  await settle();
  assert.equal(await p.inputValue('#find-operation'), '');
  assert.deepEqual(await history(), [2,2,0]);
  await p.click('#row-width');
  const field = p.locator('#part-text');
  const original = await field.inputValue();
  await field.press('Control+a');
  await p.keyboard.type('9');
  await p.locator('#part-apply').waitFor();
  assert.equal(await field.inputValue(), '9');
  assert(await p.isDisabled('#part-undo'));
  await field.press('Control+z');
  assert.equal(await field.inputValue(), original);
  await field.press('Escape');
  await p.locator('#properties:focus').waitFor();
  await p.locator('#export:enabled').waitFor();
  assert.deepEqual(await history(), [2,2,0]);
  assert.equal(await p.evaluate(() => probe.engine().revision), revision());

  // The same chord in Prepare must leave both solid edits intact.
  await p.click('#prepare');
  await p.locator('#workspace #arrange:enabled').waitFor();
  assert(await p.locator('main').evaluate(el => el.inert));
  await listeners('Prepare');
  await p.click('#arrange');
  await p.locator('#copy-1').waitFor();
  await p.keyboard.press('Control+z');
  await p.locator('#plan-undo:disabled').waitFor();
  assert.equal(await p.locator('#bed .prep-copy').count(), 0);
  await button('← Design').click();
  await p.locator('#prepare:focus').waitFor();
  assert.deepEqual(await history(), [2,2,0]);
  await command(width+2, [3,1,1], 'Control+z');
  await command(width+4, [4,2,0], 'Control+Shift+z');
  cycle.width = width+4;

  await p.click('#measure');
  await p.locator('.stage canvas').click();
  await hit(0);
  cycle.surface = (await p.innerText('#distance')).trim();
  assert.match(cycle.surface, /^A \(mesh\) [^\n]+$/);
  // Switch with the display-only worker still in use, without unchecking Fine.
  const validator = p.workers().find(worker=>worker!==primary);
  assert(validator);
  await p.click('.inspection-display summary');
  await p.check('#fine');
  await p.getByText('Fine mesh · display only', {exact:true}).waitFor();
  assert.equal(p.workers().length, 3);
  const display = p.workers().find(worker => worker !== primary && worker !== validator);
  assert.equal(display.url(), primary.url());
  await visit(washer, {display});
}

async function studio(context) {
  const {p, visit, settle, pressed, hit, button} = context;
  for (let i=0; i<3; i++) {
    const cycle = {};
    report.cycles.push(cycle);
    await visit(assembly, {importing:i === 0});
    await measureAssembly(context, cycle);
    await visit(solid);
    if (!i) {
      await p.fill('#find-operation', 'Cylinder');
      await p.locator('#feature-tree').waitFor({state:'hidden'});
      await p.fill('#find-operation', '');
      await p.locator('#row-width').waitFor();
      // Capture the synchronous focus request from a real row selection.
      // The next solid reuses the same Inspector ID in a new mount.
      await p.evaluate(() => {
        const raf = window.requestAnimationFrame;
        const held = [];
        window.requestAnimationFrame = cb => held.push(cb);
        try { document.querySelector('#row-width').click(); }
        finally { window.requestAnimationFrame = raf; }
        window.releaseFocus = () => {
          for (const cb of held) cb(performance.now());
          return held.length;
        };
      });
      await p.locator('#row-width[aria-pressed=true]').waitFor();
      await visit(otherSolid);
      assert(await p.evaluate(() => window.releaseFocus()) > 0);
      await settle();
      assert.equal(await p.evaluate(() => document.activeElement.id), 'projects');
      assert.equal(await p.inputValue('#find-operation'), '');
      await visit(solid);
      assert.equal(await p.inputValue('#find-operation'), '');
    }
    await editSolid(context, cycle);
    assert.equal(await pressed('#measure'), 'false');
    assert.equal(await pressed('[data-part]'), 'false');
    await p.click('[data-part]');
    await hit(0);
    await button('Clear selection').waitFor();
  }
  // Equal values with a different document ID must clear inspection state too.
  await visit(firstGrid);
  const part = p.locator('[data-part]').first();
  assert.equal(await part.getAttribute('aria-pressed'), 'false');
  await part.click();
  assert.equal(await part.getAttribute('aria-pressed'), 'true');
  await button('Clear selection').waitFor();
  await visit(secondGrid);
  assert.equal(await part.getAttribute('aria-pressed'), 'false');
}

async function customizer({p, visit, pressed}) {
  // Even with ?parts, Customizer owns this editor. Remount it on equal designs.
  await visit(washer, {importing:true});
  await visit(firstGrid);
  const shared = p.getByLabel('Edit all identical bins', {exact:false});
  const state = async () => ({shared:await shared.isChecked(), selected:await pressed('#cell-1-1')});
  await shared.check();
  await p.click('#cell-1-1');
  report.customizer.firstGrid = await state();
  assert.deepEqual(report.customizer.firstGrid, {shared:true, selected:'true'});
  await visit(secondGrid);
  report.customizer.secondGrid = await state();
  assert.deepEqual(report.customizer.secondGrid, {shared:false, selected:'false'});
}

try {
  await run(report, project, studio);
  await run(report.customizer, {...project, active:washer.id, documents:[washer, firstGrid, secondGrid]}, customizer);
  console.log('PASS repeated workspace switching, worker teardown, listeners, shortcuts and measurements');
} catch (error) {
  report.passed = false;
  report.failure = error.stack;
  throw error;
} finally {
  const evidence = JSON.stringify(report, null, 2) + '\n';
  server.close();
  writeFileSync(join(dir, 'switch7.json'), evidence, {flag:'wx'});
}
