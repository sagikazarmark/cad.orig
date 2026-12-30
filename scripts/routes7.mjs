// M7.8: Customizer and CAD Studio routes, editing gates and session lifetime.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';

const solid = 'solid-part', rack = 'nuc-rackmount';
const models = [rack, 'enclosure', 'nuc-gauge', 'washer', solid, 'modular-subrack',
  'assembly', 'gridfinity-bin', 'gridfinity-baseplate', 'gridfinity-layout'];
const washer = {format_version:1, model:'washer', model_version:1,
  parameters:{outside_diameter:12, bore:5.4, thickness:2}};
const plate = JSON.parse(await readFile('examples/solid/plate.json', 'utf8'));
const snapshot = {format_version:1, model:'assembly', model_version:2, parameters:{
  definitions:[{id:'body', component:plate, reference:false}],
  instances:[{id:'first', name:'Part', definition:'body', translation:[0,0,0], rotation:[0,0,0]}],
}};
const mixed = {project_version:1, id:'0'.repeat(32), name:'Route test', active:'2'.repeat(32),
  documents:[washer, plate].map((design, i) => ({
    id:String(i+1).repeat(32), name:design.model, revision:1, design, trashed:false, origin:null,
  }))};
const file = data => ({name:'synthetic.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(data))});
const server = process.env.BASE ? null : await serve(process.env.DIST || 'dist');
const base = new URL(process.env.BASE || server.root);
assert(['127.0.0.1', 'localhost', '[::1]'].includes(base.hostname), 'Use a loopback BASE');
const routeFor = path => query => new URL(path + (query ? '?' + query : ''), base).href;
const customizer = routeFor('/customizer/'), cad = routeFor('/cad-studio/');
const session = 'Session only', saved = 'Saved locally';
const readOnly = 'Read-only preview. You can inspect, prepare and export this solid.';
const layoutPrivacy = 'Private: Design JSON, Manifest and All files ZIP contain source. ZIP includes BOM text + JSON. Assembly STEP uses world coordinates; part prints use local bed poses.';

let browser;
const failed = [];
async function check(name, run) {
  // browser.newPage owns a new, non-persistent context, including its downloads.
  const p = await browser.newPage({viewport:{width:1440, height:920}});
  const errors = [];
  p.setDefaultTimeout(30000);
  p.on('pageerror', e => errors.push(String(e)));
  p.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
  p.on('response', r => { if (r.status() >= 400) errors.push(`${r.status()} ${r.url()}`); });
  await p.addInitScript(() => Object.defineProperty(navigator, 'gpu', {value:undefined}));
  try {
    await run(p);
    assert.deepEqual(errors, []);
    console.log('PASS', name);
  } catch (e) {
    failed.push(name);
    const status = await p.locator('#save-status, footer output, [role=alert]').allTextContents().catch(() => []);
    console.error('FAIL', name, p.url(), status, errors, e);
  } finally {
    await p.close();
  }
}
async function both(name, run) {
  for (const route of [customizer, cad]) await check(`${route()} ${name}`, p => run(p, route));
}

const button = (p, name) => p.getByRole('button', {name, exact:true});
const depth = p => p.evaluate(() => history.length);
async function download(p, action) {
  const [dl] = await Promise.all([p.waitForEvent('download'), action()]);
  return JSON.parse(await readFile(await dl.path(), 'utf8'));
}
async function confirm(p, prefix, accept, action) {
  const [answer] = await Promise.all([p.waitForEvent('dialog').then(async d => {
    const expected = d.type() === 'confirm' && d.message().startsWith(prefix);
    await (expected && accept ? d.accept() : d.dismiss());
    return expected;
  }), action()]);
  assert(answer, `Expected confirmation: ${prefix}`);
}
async function backup(p) {
  await p.click('#projects');
  const copy = await download(p, () => p.click('#backup'));
  await p.click('#close-projects');
  return copy;
}
const load = (p, data) => p.getByLabel('Import project', {exact:true}).setInputFiles(file(data));
async function rejectInactive(p, project, index) {
  const bad = structuredClone(project);
  assert.notEqual(bad.documents[index].id, bad.active);
  bad.documents[index].design.model_version = 99;
  await load(p, bad);
  await p.locator('#library').getByText(`/documents/${index}/design/model_version: model.version`, {exact:true}).waitFor();
  assert.match(await p.innerText('#project-recovery'), /Keep the original project/);
}
async function controls(p) {
  const url = new URL(p.url());
  const custom = url.pathname === '/customizer/';
  if (!custom) assert.equal(url.pathname, '/cad-studio/');
  const title = custom ? 'Customizer' : 'CAD Studio';
  assert((await p.title()).endsWith(` · ${title}`));
  assert.equal(await p.textContent('header .brand span'), title);
  if (await p.locator('#model').count()) {
    assert.deepEqual(await p.locator('#model option:enabled').evaluateAll(opts => opts.map(o => o.value)), models);
  } else assert.equal(await p.locator('#switch-document, header.blank').count(),1);
  const parts = !custom && url.searchParams.has('parts');
  assert.equal(await p.locator('#new-part').count(), Number(parts));
  assert.equal(await p.locator('#create').count(), Number(custom));
  if (!parts) assert.equal(await p.locator('#edit-component').count(), 0);
  if (!custom) {
    assert.equal(await p.locator('[id^="create-"], #rack, #grid-editor, #grid-fork, #fork, #return-rack').count(), 0);
    assert.equal(await button(p, 'Open as editable assembly').count(), 0);
  }
  return {custom, parts};
}
async function layoutGuidance(p) {
  const message = p.locator('.manufacture #layout-privacy');
  assert(await message.isVisible());
  assert.equal(await message.innerText(), layoutPrivacy);
  if (['stl','3mf'].includes(await p.inputValue('#format'))) {
    assert.match(await p.innerText('#layout-print-row'),/Unarranged row · about \d+\.\d × \d+\.\d mm/);
  } else assert.equal(await p.locator('#layout-print-row').count(),0);
  if (new URL(p.url()).pathname === '/customizer/') {
    const closed=await p.isHidden('#library');
    if(closed)await p.click('#projects');
    assert.match(await p.innerText('.document-save'), /layout settings and notes private/);
    if(closed)await p.click('#close-projects');
  }
}
async function ready(p, model, status = session) {
  await p.waitForFunction(([id, text]) =>
    document.querySelector('main')?.dataset.model === id &&
    document.querySelector('#save-status')?.textContent === text &&
    document.querySelector('#export:enabled') && document.querySelector('.stage canvas'),
  [model, status]);
  const {custom, parts} = await controls(p);
  const configurable = custom && model !== solid && model !== 'assembly';
  if (configurable) assert(await p.isEnabled('#projects'));
  const editing = parts && model === solid;
  assert.equal(await p.locator('main.modeling').count(), Number(editing));
  if (custom) assert(await p.isEnabled('#create'));
  if (parts) assert(await p.isEnabled('#new-part'));
  assert.match(await p.textContent('footer output'), editing ? /^Build: Ready · build \d+$/ : /^Ready · build \d+$/);
  for (const id of ['#prepare', '#save', '#bundle']) assert(await p.isEnabled(id), id);
  const workers = p.workers().map(w => w.url());
  assert(workers.length && workers.every(w => w === new URL('engine-worker.js', p.url()).href));
  if (editing) {
    await p.locator('#find-operation').waitFor();
    if (status === saved) assert(await p.isEnabled('#assembly-snapshot'));
    assert.equal(await p.getByText(readOnly).count(), 0);
    return;
  }
  assert.equal(await p.locator([
    '#find-operation', '#part-apply', '#part-undo', '#part-redo', '#assembly-snapshot',
    '.inspector', '.part-row', '#show-history', '#show-inspector',
  ].join(',')).count(), 0);
  if (model === solid || (!custom && model !== 'assembly')) {
    await p.getByText(model === solid ? readOnly : /^Read-only preview\./, {exact:true}).waitFor();
    assert(await p.isEnabled('#open-editor'));
    assert.equal(await p.locator('.parameter-form').count(), 0);
    assert(await p.isEnabled('#measure'));
  } else if (model === 'assembly') {
    await p.locator('input[name="name"]').waitFor();
    assert(await p.isEnabled('#measure'));
  } else {
    const specialized = {'gridfinity-layout':'#grid-editor', 'modular-subrack':'#rack'};
    await p.locator(specialized[model] || `.inputs .parameter-form[data-model="${model}"]`).waitFor();
  }
}
async function blank(p, underlying) {
  await p.locator('.new-solid').waitFor();
  assert.deepEqual(await controls(p), {custom:false, parts:true});
  assert.equal(await p.getAttribute('main','data-model'), underlying);
  assert.equal(await p.textContent('footer output'), 'New part · nothing saved yet');
  assert.equal(await p.locator('header .file-actions[inert],header .project-access[inert]').count(), 2);
  assert.equal(await p.locator('#export, .stage, #restart, #switch-document').count(), 0);
  assert(await p.isDisabled('#prepare'));
  assert.equal(p.workers().length, 0);
}
async function preview(p, design) {
  await p.locator('#fit').press('/');
  await p.locator('#fit').press('Control+z');
  assert.equal(await p.locator('#find-operation').count(), 0);
  const part = p.locator('.part [data-part]').first();
  await part.click();
  assert.equal(await part.getAttribute('aria-pressed'), 'true');
  await button(p, 'Clear selection').click();
  assert.equal(await part.getAttribute('aria-pressed'), 'false');
  await p.selectOption('#format', 'manifest');
  const manifest = await download(p, () => p.click('#export'));
  assert.deepEqual(manifest.configuration, design);
  await p.click('#prepare');
  await p.locator('#workspace #arrange:enabled').waitFor();
  await button(p, '← Design').click();
  await p.locator('#workspace').waitFor({state:'detached'});
  assert.deepEqual(await download(p, () => p.click('#save')), design);
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args});
  console.log('M7.8 routes', customizer(), cad(), 'Chromium', browser.version(), 'WebGL2',
    'examples/{mount,gridfinity-layout,solid/plate,solid/ring}.json + synthetic washer, snapshot and mixed project');
  for (const [query, expected] of [
    ['', null], ['parts', null], ['new', null], ['model=washer', 'washer'],
    ['model=solid-part', solid], ['new&model=solid-part&theme=Dark', solid],
    ['parts&model=solid-part&debug', solid],
    ['parts&model=gridfinity-layout', 'gridfinity-layout'], ['model=modular-subrack', 'modular-subrack'],
    ['model=washer&model=solid-part&parts=0&debug&multi&uncached&theme=dark&theme=light', 'washer'],
  ]) await both(query ? `?${query}` : 'default', async (p, route) => {
    const model = expected ?? (route === customizer ? rack : solid);
    await p.goto(route(query));
    if (!expected && route === customizer) {
      await p.locator('#component-search:focus').waitFor();
      await p.click('#create-nuc-rackmount');
    }
    await ready(p, model);
    assert.equal(p.url(), route(query));
    const flags = new URLSearchParams(query);
    assert.equal(await p.getAttribute('main', 'data-theme'), flags.get('theme') === 'dark' ? 'dark' : 'light');
    assert.equal(await p.locator('#restart').count(), Number(flags.has('debug')));
    const views = flags.has('multi') ? 3 : 1;
    assert.equal(await p.locator('.stage canvas').count(), views);
    const info = await p.getAttribute('main', 'data-engine');
    if (flags.has('debug')) {
      const {accepted, manifest} = JSON.parse(info);
      assert.equal(manifest.configuration.model, model);
      await p.waitForFunction(([n, rev]) => {
        const frames = [...document.querySelectorAll('.stage section')];
        return frames.length === n && frames.every(s => JSON.parse(s.dataset.frame || 'null')?.revision === rev);
      }, [views, accepted]);
      const modes = await p.locator('.stage section').evaluateAll(nodes => nodes.map(s => JSON.parse(s.dataset.frame).uncached));
      assert.deepEqual(modes, Array(views).fill(flags.has('uncached')));
    } else assert.equal(info, '');
    if (model === 'gridfinity-layout') {
      assert.equal(await p.inputValue('#target'), '*');
      await layoutGuidance(p);
      for (const format of ['3mf', 'stl']) {
        await p.selectOption('#format', format);
        assert.equal(await p.inputValue('#format'), format);
        assert.equal(await p.inputValue('#target'), '*');
        assert(await p.isEnabled('#export'));
        await layoutGuidance(p);
      }
    }
    if (model === 'modular-subrack') {
      await layoutGuidance(p);
      assert.equal(await p.locator('#prototype').count(), 0);
      const field = route === customizer ? 'Field exceeds A1.' : '420 mm rail exceeds A1.';
      assert(await p.locator('.manufacture').getByText(field).isVisible());
      await p.setInputFiles('#import', 'examples/subrack-coupon.json');
      await p.locator('#prototype:enabled').waitFor();
      await ready(p, model);
      await layoutGuidance(p);
      assert.equal(await p.locator('.manufacture').getByText(field).count(), 0);
      assert.deepEqual(await download(p, () => p.click('#save')),
        JSON.parse(await readFile('examples/subrack-coupon.json', 'utf8')));
    }
    if (model === 'washer') assert.deepEqual(await download(p, () => p.click('#save')), washer);
    if (model === solid) {
      const {parameters:d} = await download(p, () => p.click('#save'));
      assert.equal(d.root.id, 'block');
      assert.equal(d.parameters[0].expr.literal.value, 10);
    }
    if (!query) {
      assert.equal(await p.inputValue('#orientation'), 'Isometric');
      assert.equal(await p.getAttribute('#edges', 'aria-pressed'), 'true');
      assert.equal(await p.getAttribute('#projection', 'aria-pressed'), 'false');
    }
    if (!query && route === customizer) {
      await p.click('#create');
      assert.deepEqual(await p.locator('.category-filter button').allTextContents(),
        ['All','Parts','Gridfinity','Rack','Assembly']);
      // Creation is limited to editable designs. The full selector still
      // opens the default solid for inspection and export in Customizer.
      assert.equal(await p.locator('#create-solid-part').count(), 0);
      await p.click('#create-washer');
      await ready(p, 'washer');
      assert.deepEqual(await download(p, () => p.click('#save')), washer);
      await p.selectOption('#model', solid);
      await ready(p, solid);
      const {parameters:d} = await download(p, () => p.click('#save'));
      assert.equal(d.root.id, 'block');
      assert.equal(d.parameters[0].expr.literal.value, 10);
    }
  });

  await check('Customizer ignores parts&new together', async p => {
    const url = customizer('parts&new');
    await p.goto(url);
    await p.click('#create-nuc-rackmount');
    await ready(p, rack);
    assert.equal(p.url(), url);
    await p.selectOption('#model', solid);
    await ready(p, solid);
  });

  await check('CAD Studio parts&new: first box, field undo, Apply, model undo/redo', async p => {
    await p.goto(cad('parts&new'));
    await blank(p, solid);
    await button(p, 'Box').click();
    await p.click('#part-apply');
    await ready(p, solid);
    await p.click('#fit');
    await p.keyboard.press('/');
    await p.locator('#find-operation:focus').waitFor();
    await p.click('#row-p1');
    const width = p.locator('#part-text');
    await width.press('Control+a');
    await p.keyboard.type('54mm');
    await width.press('Control+z');
    assert.notEqual(await width.inputValue(), '54mm');
    await width.press('Escape');
    assert.equal(parseFloat(await width.inputValue()), 40);
    await width.fill('52mm');
    await width.press('Enter');
    await p.waitForSelector('#review-edit:focus');
    await p.locator('#part-apply').press('Enter');
    await ready(p, solid);
    for (const [key, expected] of [['', 52], ['Control+z', 40], ['Control+Shift+z', 52]]) {
      if (key) await p.locator('#fit').press(key);
      await ready(p, solid);
      const design = await download(p, () => p.click('#save'));
      assert.equal(design.parameters.parameters[0].expr.literal.value, expected);
    }
    assert.equal(p.url(), cad('parts&new'));
  });

  await both('refuse v1 solids, upgrade v1 assembly rotations and permit placement edits', async (p, route) => {
    const mount = JSON.parse(await readFile('examples/mount.json', 'utf8'));
    assert.equal(mount.model_version, 1);
    await p.goto(route('model=washer'));
    await ready(p, 'washer');
    await p.setInputFiles('#import', file({...plate, model_version:1}));
    await p.locator('.workspace-error').filter({hasText:'/model_version: Solid part requires version 2'}).waitFor();
    assert.deepEqual(await download(p, () => p.click('#save')), washer);
    await p.setInputFiles('#import', file({...washer, model:'missing-ring', model_version:17}));
    await p.locator('.workspace-error').filter({hasText:'/model: Unknown model: missing-ring (v17). Keep the original JSON and reopen it with this generator installed.'}).waitFor();
    assert.deepEqual(await download(p, () => p.click('#save')), washer);
    await p.setInputFiles('#import', 'examples/mount.json');
    await ready(p, 'assembly');
    const migrated = await download(p, () => p.click('#save'));
    assert.equal(migrated.model_version, 2);
    assert.deepEqual(migrated.parameters.definitions, mount.parameters.definitions);
    assert.deepEqual(migrated.parameters.instances,
      mount.parameters.instances.map(o => ({...o, rotation:[0,0,o.rotation]})));
    await p.fill('input[name="name"]', 'Edited mount');
    await button(p, 'Apply').click();
    await ready(p, 'assembly');
    migrated.parameters.instances[0].name = 'Edited mount';
    assert.deepEqual(await download(p, () => p.click('#save')), migrated);
  });

  await check('Customizer imports: rejected version, source and destination protection, read-only Prepare/export', async p => {
    await p.goto(customizer('model=washer'));
    await ready(p, 'washer');
    const bore = p.getByLabel('Bore (mm)', {exact:true});
    const start = await depth(p);
    await p.setInputFiles('#import', file({...plate, model_version:99}));
    await p.locator('.workspace-error').filter({hasText:'/model_version: Solid part requires version 2'}).waitFor();
    assert.deepEqual(await download(p, () => p.click('#save')), washer);
    await bore.fill('11');
    await p.locator('#export:disabled').waitFor();
    assert.equal(await p.textContent('#save-status'), 'Draft pending · Session only');
    assert.equal(await p.locator('#restart').count(), 0);
    await confirm(p, 'Discard the unfinished input?', false, () => p.setInputFiles('#import', 'examples/solid/plate.json'));
    assert.equal(await bore.inputValue(), '11');
    await bore.fill('6.6');
    await bore.press('Tab');
    await ready(p, 'washer');
    await p.setInputFiles('#import', 'examples/solid/plate.json');
    await ready(p, solid);
    await p.getByText('Previous design kept in this tab', {exact:true}).waitFor();
    await preview(p, plate);
    await p.selectOption('#model', 'washer');
    await ready(p, 'washer');
    await p.getByText('Reopened from this tab', {exact:true}).waitFor();
    assert.equal(await bore.inputValue(), '6.6');
    await confirm(p, 'Replace this generator', false, () => p.setInputFiles('#import', 'examples/solid/ring.json'));
    assert.equal(await bore.inputValue(), '6.6');
    await p.selectOption('#model', solid);
    await ready(p, solid);
    assert.deepEqual(await download(p, () => p.click('#save')), plate);
    assert.equal(p.url(), customizer('model=washer'));
    assert.equal(await depth(p), start);
  });

  await both('rejected build: rescue design, restart and retry without debug', async (p, route) => {
    await p.addInitScript(() => {
      window.Worker = class extends Worker {
        constructor(...args) {
          super(...args);
          this.addEventListener('message', ({data}) => {
            if (!window.rejectPreview || !data.meta) return;
            const {kind, protocol, capacity} = JSON.parse(data.meta);
            if (kind !== 'preview') return;
            window.rejectPreview = false;
            data.bytes = undefined;
            data.meta = JSON.stringify({kind:'modeling', protocol, capacity,
              diagnostics:[{code:'test.retry', path:'/bore', warning:false, message:'Temporary rejection'}]});
          }, true);
        }
      };
    });
    await p.goto(route('model=washer'));
    await ready(p, 'washer');
    const design = {...washer, parameters:{...washer.parameters, bore:6.6}};
    await p.evaluate(() => window.rejectPreview = true);
    await p.setInputFiles('#import', file(design));
    await p.locator('footer output').filter({hasText:/Modeling error in build 2: Temporary rejection.*restart CAD/}).waitFor();
    for (const id of ['#prepare', '#export', '#bundle']) assert(await p.isDisabled(id), id);
    assert.deepEqual(await download(p, () => p.click('#save')), design);
    await button(p, 'Restart CAD').click();
    await ready(p, 'washer');
    assert.equal(await p.locator('#restart').count(), 0);
    await p.selectOption('#format', 'manifest');
    const manifest = await download(p, () => p.click('#export'));
    assert.equal(manifest.revision, 3);
    assert.deepEqual(manifest.configuration, design);
  });

  await both('failed download: rescue design, restart and retry without debug', async (p, route) => {
    const files = [];
    p.on('download', file => files.push(file.suggestedFilename()));
    await p.goto(route('model=washer'));
    await ready(p, 'washer');
    const design = {...washer, parameters:{...washer.parameters, bore:6.6}};
    await p.setInputFiles('#import', file(design));
    await p.getByText('Ready · build 2', {exact:true}).waitFor();
    await ready(p, 'washer');
    assert.equal(await p.locator('#restart').count(), 0);
    await p.selectOption('#format', 'manifest');
    await p.evaluate(() => {
      const create = URL.createObjectURL;
      URL.createObjectURL = () => {
        URL.createObjectURL = create;
        throw new DOMException('synthetic URL fault', 'NotSupportedError');
      };
    });
    await p.click('#export');
    // Rust's JsValue diagnostic may include a newline before the retry hint.
    await p.locator('footer output').filter({hasText:/Download failed:.*synthetic URL fault.*Restart CAD to retry build 2\b/s}).waitFor();
    assert.deepEqual(files, []);
    assert.equal(await p.locator('#workspace-feedback').count(),0);
    for (const id of ['#prepare', '#export', '#bundle']) assert(await p.isDisabled(id), id);
    assert.deepEqual(await download(p, () => p.click('#save')), design);
    await button(p, 'Restart CAD').click();
    await ready(p, 'washer');
    assert.equal(await p.locator('#restart').count(), 0);
    const manifest = await download(p, () => p.click('#export'));
    assert.equal(manifest.revision, 3);
    assert.deepEqual(manifest.configuration, design);
    assert.equal(files.length, 2);
    assert.equal(await p.innerText('#workspace-feedback'), `Download started: ${files.at(-1)}`);
  });

  await both('session import: backup shortcut, assembly snapshot and extraction without parts', async (p, route) => {
    await p.goto(route('model=washer&new'));
    await ready(p, 'washer');
    await p.click('#projects');
    await p.getByLabel('Open in session', {exact:true}).setInputFiles(file(mixed));
    await ready(p, solid);
    await p.click('#close-projects');
    const copy = await download(p, () => p.keyboard.press('Control+s'));
    assert.notEqual(copy.id, mixed.id);
    assert.deepEqual(copy, {...mixed, id:copy.id});
    await p.setInputFiles('#import', file(snapshot));
    await ready(p, 'assembly');
    assert.equal(await p.locator('#edit-component').count(), 0);
    assert(await p.isEnabled('#insert-0'));
    assert.deepEqual(await download(p, () => button(p, 'Download snapshot').click()), plate);
    await p.click('#extract-part');
    await ready(p, solid);
    const after = await backup(p);
    assert.deepEqual(after.documents.map(d => d.design), [washer, plate, snapshot, plate]);
    assert.equal(after.active, after.documents[3].id);
    assert.equal(p.url(), route('model=washer&new'));
    const [kind] = await Promise.all([p.waitForEvent('dialog').then(async d => {
      await d.accept();
      return d.type();
    }), p.reload()]);
    assert.equal(kind, 'beforeunload');
    await ready(p, 'washer');
    assert.equal(await p.locator('#switch-document').count(), 0);
  });

  await both('parts: standalone solid and assembly imports respect the editing gate', async (p, route) => {
    await p.goto(route('parts&model=washer'));
    await ready(p, 'washer');
    await p.setInputFiles('#import', 'examples/solid/plate.json');
    await ready(p, solid);
    assert.deepEqual(await download(p, () => p.click('#save')), plate);
    await p.setInputFiles('#import', file(snapshot));
    await ready(p, 'assembly');
    if (route === cad) assert(await p.isEnabled('#edit-component'));
    else assert.equal(await p.locator('#edit-component').count(), 0);
    assert(await p.isDisabled('#extract-part'));
  });

  await both('local mixed project: replaceState, reload, Back/Forward, restore precedence', async (p, route) => {
    const previous = route('model=washer');
    await p.goto(previous);
    await ready(p, 'washer');
    await p.goto(route('parts=0&new=false&model=washer&theme=dark&debug&other=1#test'));
    const start = await depth(p);
    if (route === cad) {
      await blank(p, 'washer');
      await p.click('#part-cancel');
    }
    await ready(p, 'washer');
    await p.click('#projects');
    await confirm(p, 'Save locally in this profile and origin?', true, () => load(p, mixed));
    await ready(p, solid, saved);
    const installed = route('parts=0&theme=dark&debug=&other=1#test');
    assert.equal(p.url(), installed);
    assert.equal(await depth(p), start);
    await rejectInactive(p, mixed, 0);
    await p.click('#close-projects');
    const stored = await backup(p);
    assert.notEqual(stored.id, mixed.id);
    assert.deepEqual(stored, {...mixed, id:stored.id});
    await p.reload();
    await ready(p, solid, saved);
    assert.equal(p.url(), installed);
    assert.deepEqual(await backup(p), stored);
    // Project activation is saved but does not add a browser history entry.
    await p.click('#projects');
    for (const doc of stored.documents) {
      await p.click(`[data-document="${doc.id}"]`);
      await ready(p, doc.design.model, saved);
      assert.equal(p.url(), installed);
      assert.equal(await depth(p), start);
    }
    await p.click('#close-projects');
    await p.goBack();
    await ready(p, 'washer');
    assert.equal(p.url(), previous);
    await p.goForward();
    await ready(p, solid, saved);
    assert.equal(p.url(), installed);
    for (const [query, normalized] of [
      ['', ''], ['parts', 'parts='], ['new', ''], ['parts&theme=dark', 'parts=&theme=dark'],
    ]) {
      await p.goto(route(query));
      await ready(p, solid, saved);
      assert.equal(p.url(), route(normalized));
      assert.deepEqual(await backup(p), stored);
      console.log('  restored', route(query), '→', p.url());
    }
    for (const query of ['model=', 'parts&model=unknown']) {
      await p.goto(route(query));
      if (route === customizer) await p.locator('#missing-model').waitFor();
      else await ready(p, solid);
      assert.equal(await p.locator('#switch-document').count(), 0);
      assert.equal(p.url(), route(query));
    }
    if (route === cad) {
      for (const [query, underlying] of [['parts&new&model=nuc-rackmount', rack], ['parts&new', solid]]) {
        await p.goto(route(query));
        await blank(p, underlying);
        await p.click('#part-cancel');
        await ready(p, underlying);
        assert.equal(await p.locator('#switch-document').count(), 0);
        assert.equal(p.url(), route(query));
      }
    } else {
      await p.goto(route('parts&new'));
      await ready(p, solid, saved);
      assert.equal(p.url(), route('parts='));
      assert.deepEqual(await backup(p), stored);
      await p.goto(route('parts&new&model=nuc-rackmount'));
      await ready(p, rack);
    }
    await p.click('#projects');
    await button(p, `Open ${mixed.name} · ${stored.id.slice(-6)}`).click();
    await ready(p, solid, saved);
    assert.equal(p.url(), route('parts='));
    await p.click('#close-projects');
    assert.deepEqual(await backup(p), stored);
  });

  await check('same-origin mixed project: edit in each app, inspect in the other, retain every revision', async p => {
    // Install once. All subsequent opens must use the same local project ID.
    const layout = JSON.parse(await readFile('examples/gridfinity-layout.json', 'utf8'));
    const incoming = {...mixed, active:mixed.documents[0].id, documents:[...mixed.documents,
      {id:'3'.repeat(32), name:layout.model, revision:1, design:layout, trashed:false, origin:null}]};
    await p.goto(customizer('model=solid-part&parts&new'));
    await ready(p, solid);
    await p.click('#projects');
    await confirm(p, 'Save locally in this profile and origin?', true, () => load(p, incoming));
    await ready(p, 'washer', saved);
    await p.click('#close-projects');
    const expected = await backup(p);
    assert.notEqual(expected.id, incoming.id);
    assert.deepEqual(expected, {...incoming, id:expected.id});
    const [configuration, part, grid] = expected.documents;

    const bore = p.getByLabel('Bore (mm)', {exact:true});
    await bore.fill('6.6');
    await bore.press('Tab');
    await ready(p, 'washer', saved);
    configuration.design.parameters.bore = 6.6;
    configuration.revision++;
    await p.click('#projects');
    await rejectInactive(p, expected, 1);
    await p.click('#close-projects');
    assert.deepEqual(await backup(p), expected);

    await p.goto(cad('parts'));
    await ready(p, 'washer', saved);
    assert.equal(p.url(), cad('parts='));
    assert.deepEqual(await backup(p), expected);
    await preview(p, configuration.design);
    assert.deepEqual(await backup(p), expected);

    await p.click('#projects');
    await p.click(`[data-document="${part.id}"]`);
    await ready(p, solid, saved);
    await p.click('#close-projects');
    expected.active = part.id;
    await p.click('#row-width');
    await p.fill('#part-text', '102mm');
    await p.click('#part-apply');
    await ready(p, solid, saved);
    part.design.parameters.parameters[0].expr.literal.value = 102;
    part.revision++;
    await p.click('#projects');
    await rejectInactive(p, expected, 0);
    await p.click('#close-projects');
    assert.deepEqual(await backup(p), expected);

    for (const [url, canFork] of [[customizer('parts&new'), true], [cad(), false]]) {
      await p.goto(url);
      await ready(p, solid, saved);
      assert.deepEqual(await backup(p), expected);
      await preview(p, part.design);
      assert.deepEqual(await backup(p), expected);
      await p.reload();
      await ready(p, solid, saved);
      assert.deepEqual(await backup(p), expected);

      // Check both the workspace and Projects commands against the same eligible layout.
      await p.click('#projects');
      await p.click(`[data-document="${grid.id}"]`);
      await ready(p, layout.model, saved);
      await layoutGuidance(p);
      assert.equal(await p.locator('#grid-fork').count(), Number(canFork));
      assert.equal(await button(p, 'Fork assembly').count(), Number(canFork));
      await p.click(`[data-document="${part.id}"]`);
      await ready(p, solid, saved);
      assert.equal(await p.locator('#layout-print-row, #layout-privacy').count(), 0);
      await p.click('#close-projects');
      assert.deepEqual(await backup(p), expected);
    }
  });
  assert.deepEqual(failed, [], 'Application route regressions');
} finally {
  await browser?.close();
  server?.close();
}
