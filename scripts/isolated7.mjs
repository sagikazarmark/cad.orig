// DIST=dist CAD=target/release/cad node scripts/isolated7.mjs FRESH_DIR
// Each server sees just one UI and its matching worker. Downloads stay outside
// the served trees; crossing between apps requires an explicit file import.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {execFileSync} from 'node:child_process';
import {cpSync, lstatSync, mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';

const dir = process.argv[2];
assert(dir, 'Usage: DIST=dist node scripts/isolated7.mjs FRESH_DIR');
mkdirSync(dir, {recursive:true});
assert.deepEqual(readdirSync(dir), [], 'Use a fresh evidence directory');
const dist = resolve(process.env.DIST || 'dist');
const cad = process.env.CAD || 'target/release/cad';
const apps = ['customizer', 'cad-studio'];
const solid = 'solid-part', session = 'Session only', saved = 'Saved locally';
const json = path => JSON.parse(readFileSync(path, 'utf8'));
const button = (root, name) => root.getByRole('button', {name, exact:true});
const report = {dist, cad, backend:'WebGL2', cases:[]};

function stage(app) {
  const site = join(dir, app, 'site');
  mkdirSync(site, {recursive:true});
  for (const name of [app, 'cad']) {
    cpSync(join(dist, name), join(site, name), {recursive:true, filter:path => {
      assert(!lstatSync(path).isSymbolicLink(), `Link escapes isolation: ${path}`);
      return true;
    }});
  }
  assert.deepEqual(readdirSync(site).sort(), ['cad', app]);
  return site;
}

async function guard(context, p, root, app, result) {
  const {errors, requests, workers} = result;
  const prefix = `/${app}/`;
  const required = ['app.css', `${app}.js`, `${app}_bg.wasm`, 'engine-worker.js']
    .map(file => prefix + file).concat('/cad/cad_worker.js', '/cad/cad_worker_bg.wasm');
  await context.route('**/*', route => {
    const req = route.request(), url = new URL(req.url());
    const path = url.pathname;
    requests.push(path + url.search);
    const snippet = path.startsWith(prefix + 'snippets/') && path.endsWith('.js');
    if (req.method() === 'GET' && url.origin === root &&
        (path === prefix || required.includes(path) || snippet)) {
      return route.continue();
    }
    errors.push(`Unexpected request: ${req.method()} ${url}`);
    return route.abort();
  });
  await context.routeWebSocket('**/*', socket => {
    errors.push(`Unexpected WebSocket: ${socket.url()}`);
    return socket.close();
  });
  context.on('requestfailed', r => errors.push(`${r.failure()?.errorText} ${r.url()}`));
  context.on('response', r => { if (!r.ok()) errors.push(`${r.status()} ${r.url()}`); });
  p.on('pageerror', e => errors.push(String(e)));
  p.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
  p.on('worker', w => {
    workers.push(w.url());
    if (w.url() !== root + prefix + 'engine-worker.js') errors.push(`Unexpected worker: ${w.url()}`);
  });
  p.on('dialog', d => {
    if (result.expectSave && d.type() === 'confirm' &&
        d.message().startsWith('Save locally in this profile and origin?')) {
      result.expectSave = false;
      return d.accept();
    }
    errors.push(`Unexpected ${d.type()}: ${d.message()}`);
    return d.dismiss();
  });
  return required;
}

async function ready(t, model, status = session, after = 0) {
  const {p, app, url} = t;
  const revision = await p.waitForFunction(([model, status, after]) => {
    const r = Number(document.querySelector('footer output')?.textContent.match(/Ready · build (\d+)$/)?.[1]);
    return document.querySelector('main')?.dataset.model === model &&
      document.querySelector('#save-status')?.textContent === status &&
      document.querySelector('#export:enabled') && document.querySelector('#prepare:enabled') &&
      document.querySelector('.stage canvas') && r > after && r;
  }, [model, status, after]);
  const location = new URL(p.url());
  assert.equal(location.origin + location.pathname, url);
  const parts = app === 'cad-studio' && location.searchParams.has('parts');
  assert.equal(await p.locator('#create').count(), Number(app === 'customizer'));
  assert.equal(await p.locator('#new-part').count(), Number(parts));
  assert.equal(await p.locator('main.modeling').count(), Number(parts && model === solid));
  const workers = p.workers().map(w => w.url());
  assert(workers.length && workers.every(w => w === url + 'engine-worker.js'));
  if (parts && model === solid) await p.locator('#find-operation').waitFor();
  if ((model === solid && !parts) || (model === 'washer' && app === 'cad-studio')) {
    await p.locator('.inputs').getByText(/^Read-only preview\./).waitFor();
    assert.equal(await p.locator([
      '#find-operation', '#part-apply', '#part-undo', '#part-redo', '.part-row',
      '#assembly-snapshot', '.inputs .parameter-form',
    ].join(',')).count(), 0);
    assert.equal(await p.getByLabel('Bore (mm)', {exact:true}).count(), 0);
    await p.locator('.output [data-part]').waitFor();
  }
  return revision.jsonValue();
}

async function download(t, action, name) {
  const [file] = await Promise.all([t.p.waitForEvent('download'), action.click()]);
  const path = join(dir, t.app, name);
  await file.saveAs(path);
  t.result.downloads.push({name, suggested:file.suggestedFilename()});
  return path;
}

function validate(path, design) {
  const project = json(path);
  assert.equal(project.project_version, 2);
  assert.equal(project.documents.length, 1);
  const [doc] = project.documents;
  assert.deepEqual(doc.design, design);
  assert.equal(doc.id, project.active);
  assert.equal(doc.plan.document, doc.id);
  assert.equal(doc.plan.revision, doc.revision);
  assert.deepEqual(doc.plan.copies.map(c => [c.id, c.included, c.plate]), [[1, true, 1]]);
  // The project reader also accepts stale plans. Rebuild the manufacturing
  // stock independently and require this particular plan to match and fit.
  const cli = command => JSON.parse(execFileSync(cad, [command, 'validate', path, '--json']));
  const summary = cli('project');
  assert(summary.valid && summary.project_version === 2 && summary.count === 1);
  const plan = cli('prepare');
  assert.equal(plan.valid, true);
  assert.deepEqual(plan.plates, [{plate:1, quantity:1}]);
  return project;
}

async function exportSavedPlate(t, status, name) {
  const {p} = t;
  await p.click('#prepare');
  await p.locator('#workspace .prepare-tools [role=status]').filter({
    hasText: `Design: ${status} · ${status===saved ? 'Plan saved locally' : 'Plan in memory'}`
  }).waitFor();
  await p.locator('#bed #copy-1').waitFor();
  assert(await p.isDisabled('#plan-undo'));
  const plate = await download(t, p.locator('#export-plate'), name);
  assert.deepEqual([...readFileSync(plate).subarray(0, 4)], [0x50, 0x4b, 3, 4]);
  await button(p.locator('#workspace'), '← Design').click();
  await p.locator('#workspace').waitFor({state:'detached'});
}

async function primary(t) {
  const {app, url, p, result} = t;
  const custom = app === 'customizer';
  const initial = custom ? 'nuc-rackmount' : solid;
  const model = custom ? 'washer' : solid;
  await p.goto(url);
  if (custom) await p.locator('#component-search:focus').waitFor();
  await ready(t, initial);
  assert.equal(p.url(), url);
  await p.reload();
  if (custom) {
    await p.locator('#component-search:focus').waitFor();
    await p.click('#create-washer');
    const revision = await ready(t, model);
    const bore = p.getByLabel('Bore (mm)', {exact:true});
    assert.equal(await bore.inputValue(), '5.4');
    await bore.fill('6.6');
    await bore.press('Tab');
    await ready(t, model, session, revision);
  } else {
    await ready(t, initial);
    await p.goto(url + '?parts&new');
    await p.locator('.new-solid').waitFor();
    assert.equal(await p.locator('#model').count(), 0);
    assert.equal(await p.locator('#new-part').count(), 1);
    assert.equal(await p.locator('#create, #export, .stage').count(), 0);
    assert(await p.isDisabled('#prepare'));
    assert.equal(p.workers().length, 0);
    await button(p, 'Box').click();
    await p.click('#part-apply');
    await ready(t, model);
  }
  const design = json(await download(t, p.locator('#save'), 'design.json'));
  assert.equal(design.model, model);
  if (custom) {
    assert.deepEqual(design.parameters, {outside_diameter:12, bore:6.6, thickness:2});
  } else {
    const {root, history, parameters} = design.parameters;
    assert.equal(history.length, 1);
    assert.equal(history[0].id, root.id);
    const box = history[0].op.box;
    assert.deepEqual([box.width, box.depth, box.height].map(id =>
      parameters.find(v => v.id === id).expr.literal.value), [40, 30, 5]);
  }

  await p.click('#prepare');
  await p.click('#arrange');
  await p.locator('#bed #copy-1').waitFor();
  assert((await p.inputValue('#plan-name')).trim());
  result.expectSave = true;
  await p.click('#save-plan');
  const workspace = p.locator('#workspace');
  await workspace.locator('.prepare-tools [role=status]').filter({hasText:'Plan saved locally'}).waitFor();
  assert.equal(result.expectSave, false);
  const path = await download(t, button(workspace, 'Private backup'), 'local.cadproject.json');
  const project = validate(path, design);
  await button(workspace, '← Design').click();
  await p.locator('#workspace').waitFor({state:'detached'});
  const flags = new URL(p.url()).searchParams;
  assert(!flags.has('new') && !flags.has('model'));
  assert.equal(flags.has('parts'), !custom);
  await p.reload();
  await ready(t, model, saved);
  assert.deepEqual(json(await download(t, p.locator('#save'), 'restored.json')), design);
  await exportSavedPlate(t, saved, 'restored.3mf');

  // A direct model URL bypasses automatic restore. Reopen through the local
  // library, this time without solid editing, and compare the entire project.
  const other = custom ? solid : 'washer';
  await p.goto(url + '?model=' + other);
  await ready(t, other);
  assert.equal(await p.locator('#switch-document').count(), 0);
  await p.click('#projects');
  await button(p, `Open ${project.name} · ${project.id.slice(-6)}`).click();
  await ready(t, model, saved);
  const reopened = await download(t, p.locator('#backup'), 'reopened.cadproject.json');
  assert.deepEqual(validate(reopened, design), project);
}

async function assembly(t, parts) {
  const {app, url, p} = t;
  await p.goto(url + (parts ? '?parts&model=washer' : '?model=washer'));
  await ready(t, 'washer');
  await p.selectOption('#model', solid);
  await ready(t, solid);
  const component = json('examples/solid/plate.json');
  const snapshot = {format_version:1, model:'assembly', model_version:2, parameters:{
    definitions:[{id:'body', component, reference:false}],
    instances:[{id:'first', name:'Plate', definition:'body', translation:[0,0,0], rotation:[0,0,0]}],
  }};
  await p.setInputFiles('#import', {name:'snapshot.json', mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify(snapshot))});
  const revision = await ready(t, 'assembly');
  assert(await p.isHidden('#target'));
  if (app === 'cad-studio' && parts) assert(await p.isEnabled('#edit-component'));
  else assert.equal(await p.locator('#edit-component').count(), 0);
  await p.fill('input[name=x]', '5');
  await button(p, 'Apply').click();
  const placed = await ready(t, 'assembly', session, revision);
  assert(await p.isVisible('#target'), 'World and local exports differ after placement');
  snapshot.parameters.instances[0].translation[0] = 5;
  const original = readFileSync(await download(t, p.locator('#save'), `${t.result.name}.json`));
  assert.deepEqual(JSON.parse(original), snapshot);

  const source = readFileSync('examples/asymmetric.step');
  const invalid = Buffer.from(source);
  const header = invalid.indexOf('asymmetric.step');
  assert(header >= 0);
  invalid[header] = 0xff;
  const control = Buffer.from(source);
  control[header] = 0;
  const ascii = /Use printable ASCII STEP text, tabs and line breaks only\./;
  const upload = buffer => p.setInputFiles('#reference', {
    name:'asymmetric.step', mimeType:'model/step', buffer,
  });
  const alert = p.locator('.workspace-error [role=alert]');
  for (const [name, buffer, message] of [
    ['bom', Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), source]), ascii],
    // Replace the first alert so the next ASCII check must see a fresh rejection.
    ['oversize', Buffer.alloc(262145), /Use a single-solid STEP file up to 256 KiB\./],
    ['utf8', invalid, ascii],
    ['oversize-again', Buffer.alloc(262145), /Use a single-solid STEP file up to 256 KiB\./],
    ['nul', control, ascii],
  ]) {
    await upload(buffer);
    await alert.filter({hasText:message}).waitFor();
    assert.equal(await ready(t, 'assembly'), placed);
    assert.equal(await p.locator('#source-save').count(), 0);
    const path = await download(t, p.locator('#save'), `${t.result.name}-step-${name}.json`);
    assert.deepEqual(readFileSync(path), original);
  }

  await upload(source);
  await p.click('#confirm-insert:enabled');
  await ready(t, 'assembly', session, placed);
  await alert.filter({hasText:ascii}).waitFor({state:'hidden'});
  const embedded = json(await download(t, p.locator('#save'), `${t.result.name}-step.json`));
  const {definitions, instances} = embedded.parameters;
  assert.deepEqual(definitions.slice(0, -1), snapshot.parameters.definitions);
  assert.deepEqual(instances.slice(0, -1), snapshot.parameters.instances);
  // Even a rejected Add would consume two IDs before domain validation.
  const ref = definitions.at(-1);
  assert.equal(ref.id, 'item-1');
  assert.equal(ref.reference, true);
  assert.equal(ref.component.model, 'step-reference');
  assert.equal(instances.at(-1).id, 'item-2');
  assert.equal(instances.at(-1).definition, ref.id);
  const {step, sha256} = ref.component.parameters;
  assert.equal(sha256, createHash('sha256').update(source).digest('hex'));
  assert.deepEqual(Buffer.from(step, 'utf8'), source);
}

async function foreign(t) {
  const {app, url, p} = t;
  const custom = app === 'customizer';
  const path = join(dir, custom ? 'cad-studio' : 'customizer', 'local.cadproject.json');
  const original = json(path);
  const [{design}] = original.documents;
  assert.equal(design.model, custom ? solid : 'washer');
  // Even an explicit editing flag must not enable the other app's editor.
  await p.goto(url + (custom ? '?parts&new' : '?parts'));
  if (custom) await p.locator('#component-search:focus').waitFor();
  else await ready(t, solid);
  await p.click('#projects');
  await p.getByLabel('Open in session', {exact:true}).setInputFiles(path);
  await ready(t, design.model);
  await p.click('#close-projects');
  await p.click('.output [data-part]');
  await p.locator('.output [data-part][aria-pressed=true]').waitFor();
  await p.selectOption('#format', 'manifest');
  const manifest = json(await download(t, p.locator('#export'), 'foreign-manifest.json'));
  assert.deepEqual(manifest.configuration, design);
  await exportSavedPlate(t, session, 'foreign.3mf');
  await p.click('#projects');
  const copy = validate(await download(t, p.locator('#backup'), 'foreign.cadproject.json'), design);
  assert.notEqual(copy.id, original.id);
  assert.deepEqual(copy, {...original, id:copy.id});
}

async function inspectReadOnly(p) {
  await p.locator('.inputs').getByText(/^Read-only preview\./).waitFor();
  assert.equal(await p.locator([
    '.parameter-form', '#rack', '#fork', '#grid-editor', '#grid-fork', '#return-rack',
    '#find-operation', '#part-apply', '#part-undo', '#part-redo',
    '#assembly-snapshot', '.part-row', '.inspector', '#show-history', '#show-inspector',
  ].join(',')).count(), 0);
  assert(await p.isEnabled('#measure'));
  assert.equal(await button(p, 'Open as editable assembly').count(), 0);
}

const warningMessages = diagnostics => diagnostics.filter(d => d.warning).map(d => d.message);

async function inspectWarnings(p, messages) {
  assert.equal(await p.locator('#design-warnings').count(), Number(messages.length > 0));
  if (!messages.length) return;
  const status = p.locator('.manufacture #design-warnings');
  assert.equal(await status.getAttribute('role'), 'status');
  assert(await status.isVisible());
  const items = status.locator('li');
  assert.deepEqual(await items.allTextContents(), messages);
  for (const item of await items.all()) assert(await item.isVisible());
}

// Run Customizer first: its saved design is the input to CAD Studio's inspection.
async function inspectForeign(t, design, name, part) {
  const {p} = t;
  await inspectReadOnly(p);
  const item = p.locator(part ? `.output [data-part="${part}"]` : '.output [data-part]');
  await item.click();
  assert.equal(await item.getAttribute('aria-pressed'), 'true');
  await button(p, 'Clear selection').click();
  assert.equal(await item.getAttribute('aria-pressed'), 'false');
  await p.selectOption('#format', 'manifest');
  const manifest = json(await download(t, p.locator('#export'), `${name}-manifest.json`));
  assert.deepEqual(manifest.configuration, design);
  if (t.app === 'cad-studio') await inspectWarnings(p, warningMessages(manifest.diagnostics));
  assert.deepEqual(json(await download(t, p.locator('#save'), `${name}.json`)), design);
  return manifest;
}

async function enclosure(t) {
  const {app, url, p, result} = t;
  const custom = app === 'customizer';
  await p.goto(url + (custom ? '?model=enclosure' : '?parts&model=washer'));
  let revision = await ready(t, custom ? 'enclosure' : 'washer');
  let design;
  if (custom) {
    const width = p.locator('.parameter-form[data-model="enclosure"] [name="/width"]');
    assert.equal(Number(await width.inputValue()), 96);
    await width.fill('112');
    await width.press('Tab');
    revision = await ready(t, 'enclosure', session, revision);
    design = json(await download(t, p.locator('#save'), 'enclosure.json'));
    assert.equal(design.model, 'enclosure');
    assert.equal(design.parameters.width, 112);
    await p.selectOption('#format', 'manifest');
    const manifest = json(await download(t, p.locator('#export'), 'enclosure-manifest.json'));
    assert.deepEqual(manifest.configuration, design);
  } else {
    const path = join(dir, 'customizer', 'enclosure.json');
    design = json(path);
    assert.equal(design.parameters.width, 112);
    await p.setInputFiles('#import', path);
    revision = await ready(t, 'enclosure', session, revision);
    await inspectForeign(t, design, 'enclosure', 'lid');
  }
  await p.selectOption('#model', 'washer');
  revision = await ready(t, 'washer', session, revision);
  await p.selectOption('#model', 'enclosure');
  revision = await ready(t, 'enclosure', session, revision);
  await p.getByText('Reopened from this tab', {exact:true}).waitFor();
  if (custom) assert.equal(Number(await p.inputValue('[name="/width"]')), 112);
  else assert.equal(await p.locator('.parameter-form, [name="/width"]').count(), 0);
  assert.deepEqual(json(await download(t, p.locator('#save'), 'enclosure-restored.json')), design);
  if (!custom) {
    const tray = JSON.parse(execFileSync(cad, ['--json', 'defaults', 'nuc-rackmount']));
    assert.equal(tray.model, 'nuc-rackmount');
    Object.assign(tray.parameters, {layout:'tray', ventilation:false});
    const path = join(dir, app, 'tray.json');
    writeFileSync(path, JSON.stringify(tray), {flag:'wx'});
    const validation = JSON.parse(execFileSync(cad, ['--json', 'validate', path]));
    assert.equal(validation.valid, true);
    assert.deepEqual(validation.diagnostics.filter(d => d.warning && d.code === 'cooling')
      .map(d => d.message), ['Solid deck obstructs bottom apertures. Use for fit checks only.']);
    await p.setInputFiles('#import', path);
    revision = await ready(t, tray.model, session, revision);
    await inspectReadOnly(p);
    await inspectWarnings(p, warningMessages(validation.diagnostics));
    await p.selectOption('#model', 'enclosure');
    await ready(t, 'enclosure', session, revision);
    await p.getByText('Reopened from this tab', {exact:true}).waitFor();
    await inspectReadOnly(p);
    await inspectWarnings(p, []);
  }
  assert.deepEqual(result.workers, [url + 'engine-worker.js']);
}

async function inspectSubrack(t, design) {
  const {p} = t;
  const coupon = design.parameters.coupon;
  const manifest = await inspectForeign(t, design, coupon ? 'subrack-coupon' : 'subrack-field',
    coupon ? 'key' : 'front-rail');
  const expected = coupon
    ? 'P1-derived screen only, not P2. Field settings retained for return.'
    : '420 mm rail exceeds A1. Upper and lower bands are references. Fillers reserve space only.';
  assert(warningMessages(manifest.diagnostics).includes(expected), expected);
  assert.equal(manifest.formats.includes('prototype'), coupon);
  if (!coupon) {
    assert.equal(manifest.prototype_parts, undefined);
    assert.equal(await p.locator('#prototype, #format option[value="prototype"]').count(), 0);
    return;
  }
  const ids = ['key', 'slide', 'rail-gauge', 'head'];
  assert.deepEqual(manifest.prototype_parts, ids);
  const path = await download(t, p.locator('#prototype'), 'subrack-prototype.zip');
  const files = JSON.parse(execFileSync('python3', ['-c', `
import io, json, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z:
    if z.testzip() or any(not f.file_size for f in z.infolist()):
        raise ValueError("Invalid prototype ZIP member")
    with zipfile.ZipFile(io.BytesIO(z.read("plate.3mf"))) as plate:
        if plate.testzip() or not plate.read("3D/3dmodel.model"):
            raise ValueError("Invalid prototype plate")
    print(json.dumps(sorted(z.namelist())))
`, path]));
  assert.deepEqual(files, ['plate.3mf', ...ids.map(id => `${id}.stl`)].sort());
}

async function mixedSession(t) {
  const {app, url, p, result} = t;
  const custom = app === 'customizer';
  // Keep the source numeric tokens (e.g. 100.0 in plate) through file import.
  const docs = ['solid/plate', 'subrack-coupon', 'subrack'].map((name, i) => {
    const design = readFileSync(`examples/${name}.json`, 'utf8');
    const id = String(i + 1).repeat(32);
    return `{"id":"${id}","name":"${name}","revision":${i + 1},"trashed":false,"origin":null,"design":${design}}`;
  });
  const project = documents => `{"project_version":1,"id":"${'0'.repeat(32)}","name":"Mixed session",
    "active":"${'1'.repeat(32)}","documents":[${documents.join(',')}]}`;
  const original = JSON.parse(project(docs));
  const [plate, coupon, field] = original.documents;
  assert.equal(plate.id, original.active);
  assert.equal(coupon.design.parameters.coupon, true);
  assert.equal(field.design.parameters.coupon, false);
  await p.goto(url + (custom ? '?parts&model=washer' : '?model=washer'));
  let revision = await ready(t, 'washer');
  await p.click('#projects');
  const open = documents => p.getByLabel('Open in session', {exact:true}).setInputFiles({
    name:'mixed.cadproject.json', mimeType:'application/json', buffer:Buffer.from(project(documents)),
  });
  // A session copy is dirty from the moment it opens. Reject the inactive
  // version first, while there is no project to discard.
  const bad = [...docs];
  bad[1] = bad[1].replace(/"model_version":\s*1\b/, '"model_version":99');
  assert.notEqual(bad[1], docs[1]);
  await open(bad);
  await p.locator('#library').getByText('/documents/1/design/model_version: model.version', {exact:true}).waitFor();
  assert.equal(await p.locator('#backup, #switch-document, [data-document]').count(), 0);
  assert.equal(await ready(t, 'washer'), revision);

  await open(docs);
  revision = await ready(t, solid, session, revision);
  const copy = json(await download(t, p.locator('#backup'), 'mixed.cadproject.json'));
  assert.notEqual(copy.id, original.id);
  assert.deepEqual(copy, {...original, id:copy.id});
  await p.click('#close-projects');
  await inspectForeign(t, plate.design, 'mixed-plate');

  // In Studio, move directly from the approved coupon to the unapproved
  // field of the same model. Require a fresh worker revision for each.
  for (const doc of custom ? [coupon, plate] : [coupon, field, plate]) {
    await p.click('#projects');
    await p.click(`[data-document="${doc.id}"]`);
    revision = await ready(t, doc.design.model, session, revision);
    assert.equal(await p.getAttribute('#library [data-document][aria-pressed=true]', 'data-document'), doc.id);
    if (doc !== plate) assert.equal(await button(p, 'Fork assembly').count(), Number(custom));
    if (doc === plate) {
      const restored = json(await download(t, p.locator('#backup'), 'mixed-restored.cadproject.json'));
      assert.deepEqual(restored, copy);
    }
    await p.click('#close-projects');
    assert.equal(await p.locator('#layout-privacy').count(), Number(doc !== plate));
    if (doc !== plate) assert.match(await p.innerText('#layout-privacy'), /Manifest and All files ZIP contain source/);
    if (doc === plate) {
      if (!custom) await inspectWarnings(p, []);
      assert.deepEqual(json(await download(t, p.locator('#save'), 'mixed-plate-restored.json')), plate.design);
    } else if (custom) {
      await p.locator('#rack').waitFor();
      assert.deepEqual(json(await download(t, p.locator('#save'), 'subrack-coupon.json')), coupon.design);
    } else {
      await inspectSubrack(t, doc.design);
    }
  }
  assert.deepEqual(result.workers, [url + 'engine-worker.js']);
}

async function rejectedDesigns(t) {
  const {p, url} = t;
  await p.goto(url + '?model=washer');
  await ready(t, 'washer');
  const original = readFileSync(await download(t, p.locator('#save'), 'before.json'));
  const invalid = readFileSync('examples/mount.json');
  const name = invalid.indexOf('"name": "');
  assert(name >= 0);
  invalid[name + 9] = 0xff;

  // Each snapshot is valid alone. Their assembled, indented representation
  // exceeds the standalone import limit even though the compact file fits.
  const part = json('examples/solid/plate.json');
  function sum(n) {
    if (n === 1) return {literal:{value:100 / 256, unit:'mm'}};
    const half = sum(n / 2);
    return {binary:{operator:'add', left:half, right:half}};
  }
  part.parameters.parameters[0].expr = sum(256);
  const ids = Array.from({length:10}, (_, i) => 'body' + i);
  const assembly = {format_version:1, model:'assembly', model_version:2, parameters:{
    definitions:ids.map(id => ({id, reference:false, component:part})),
    instances:ids.map((definition,i) => ({id:'i' + i, name:'Body ' + i, definition,
      translation:[110 * i,0,0], rotation:[0,0,0]})),
  }};
  const large = Buffer.from(JSON.stringify(assembly));
  assert(large.length < 1048576 && JSON.stringify(assembly, null, 2).length > 1048576);
  const path = join(dir, t.app, 'compact.json');
  writeFileSync(path, large, {flag:'wx'});
  assert(JSON.parse(execFileSync(cad, ['--json', 'validate', path])).valid);

  for (const [name, buffer, message] of [
    ['utf8', invalid, 'Use UTF-8 for design JSON.'],
    ['bom', Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), readFileSync('examples/mount.json')]),
      'Invalid design: expected value at line 1 column 1'],
    ['large', large, 'Saved design JSON would exceed the 1 MiB import limit.'],
  ]) {
    await p.setInputFiles('#import', {name:name + '.json', mimeType:'application/json', buffer});
    await p.locator('.workspace-error [role=alert]').filter({hasText:message}).waitFor();
    assert.equal(await ready(t, 'washer'), 1);
    assert.deepEqual(readFileSync(await download(t, p.locator('#save'), name + '.json')), original);
  }
}

const browser = await chromium.launch({executablePath:process.env.CHROME, args, headless:process.env.HEADED !== '1'});
async function check(app, site, name, exercise) {
  const server = await serve(site, {'Cache-Control':'no-store'});
  const url = `${server.root}/${app}/`;
  const result = {app, name, url, requests:[], workers:[], downloads:[], errors:[]};
  report.cases.push(result);
  let context, p;
  try {
    context = await browser.newContext({viewport:{width:1440, height:960}, serviceWorkers:'block'});
    await context.addInitScript(() => Object.defineProperty(navigator, 'gpu', {value:undefined}));
    p = await context.newPage();
    p.setDefaultTimeout(30000);
    const required = await guard(context, p, server.root, app, result);
    await exercise({app, p, url, result});
    for (const asset of required) {
      assert(result.requests.includes(asset), `Missing request: ${asset}`);
    }
    assert.deepEqual(result.errors, []);
    console.log('PASS', app, name);
  } catch (e) {
    result.failure = e.stack;
    result.status = await p?.locator('#save-status, footer output, [role=alert], .prepare-tools [role=status]')
      .allTextContents().catch(() => []);
    console.error('FAIL', app, name, p?.url(), result.status, result.errors, e);
  } finally {
    await context?.close();
    server.close();
  }
}

try {
  report.chromium = browser.version();
  const sites = new Map(apps.map(app => [app, stage(app)]));
  for (const [app, site] of sites) {
    await check(app, site, 'primary', primary);
    await check(app, site, 'enclosure', enclosure);
    await check(app, site, 'mixed-session', mixedSession);
    await check(app, site, 'import-limits', rejectedDesigns);
    await check(app, site, 'assembly-parts', t => assembly(t, true));
    if (app === 'cad-studio') await check(app, site, 'assembly-default', t => assembly(t, false));
  }
  for (const [app, site] of sites) await check(app, site, 'foreign', foreign);
  assert.deepEqual(report.cases.filter(c => c.failure).map(c => `${c.app}/${c.name}`), [],
    'Isolated app regressions; see isolated7.json');
} finally {
  await browser.close();
  writeFileSync(join(dir, 'isolated7.json'), JSON.stringify(report, null, 2)+'\n', {flag:'wx'});
}
