// DIST=isolated/site node scripts/plates8.mjs FRESH_DIR
// M8.3: retain the actual downloads for independent STEP and 3MF readers.
import assert from 'node:assert/strict';
import {backupName,plateName,platesName,directName,checkName} from './download-names.mjs';
import {execFileSync} from 'node:child_process';
import {mkdirSync, readdirSync, readFileSync, statSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {chromium} from 'playwright';
import {args, diagnostics, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir && process.env.DIST, 'Usage: DIST=isolated/site node scripts/plates8.mjs FRESH_DIR');
const dist = resolve(process.env.DIST);
assert.deepEqual(readdirSync(dist).sort(), ['cad', 'customizer']);
mkdirSync(dir, {recursive:true, mode:0o700});
assert.deepEqual(readdirSync(dir), [], 'Use a fresh evidence directory');
const out = name => join(dir, name);
const fixture = 'examples/gridfinity-layout.json';
const original = JSON.parse(readFileSync(fixture, 'utf8'));
const revised = structuredClone(original);
const bin = revised.parameters.bins.find(b => b.id === 'c');
assert.equal(bin.bin.height, 3);
bin.bin.height = 4;
const flags = [...new Set([...args, '--enable-unsafe-swiftshader', '--use-angle=swiftshader'])];
const report = {dist, fixture, args:flags, requests:[], errors:[], downloads:[], files:[], jobs:[], screens:[]};
const server = await serve(dist, {'Cache-Control':'no-store'});
let browser, p;
const workspace = () => p.locator('#workspace');
const button = name => workspace().getByRole('button', {name, exact:true});
const saved = () => p.waitForFunction(() => document.querySelector('#save-status')?.textContent === 'Saved locally');

async function guard() {
  const ctx = p.context(), errors = report.errors;
  await ctx.route('**/*', route => {
    const req = route.request(), url = new URL(req.url());
    report.requests.push(url.pathname + url.search);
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
  p.on('download', d => report.downloads.push(d.suggestedFilename()));
  p.on('dialog', d => {
    if (report.consentPending && d.type() === 'confirm' && d.message().startsWith('Save locally in this profile and origin?')) {
      report.consentPending = false;
      return d.accept();
    }
    errors.push(`Unexpected ${d.type()}: ${d.message()}`);
    return d.dismiss();
  });
  await p.addInitScript(observe);
  await p.addInitScript(() => Object.defineProperty(navigator, 'gpu', {value:undefined}));
}

async function shot(name, focus) {
  if (focus) await p.locator(focus).scrollIntoViewIfNeeded();
  await p.evaluate(() => probe.settle());
  const screen = `${name}.png`;
  await p.screenshot({path:out(screen)});
  report.screens.push(screen);
}

async function accepted(label, design) {
  const after = report.jobs.at(-1)?.revision || 0;
  await p.waitForFunction(after => {
    const e = probe.engine();
    return e?.can_export && e.accepted > after && e.accepted === e.revision &&
      probe.frames()[0]?.revision === e.accepted && document.querySelector('#bundle:enabled');
  }, after);
  if (after) await saved();
  const m = await p.evaluate(() => probe.engine().manifest);
  report.jobs.push({label, revision:m.revision, configuration:m.configuration, instances:m.instances});
  assert.equal(await p.locator('main.modeling, #new-part, #part-apply, #find-operation, #edit-component').count(), 0);
  if (!design) {
    assert.equal(m.configuration.model, 'assembly');
    assert.equal(m.configuration.model_version, 2);
    return m;
  }
  assert.deepEqual(m.configuration, design);
  assert.deepEqual(m.gridfinity.dimensions_mm, [126, 84, design === original ? 26.8 : 33.8]);
  assert.deepEqual(m.instances.map(i => [i.id, m.parts[i.part].id]), [
    ['plate','plate'], ['a','bin-1'], ['b','bin-2'], ['c','bin-3'], ['d',design === original ? 'bin-3' : 'bin-4']]);
  assert(m.parts.every(part => !part.reference));
  assert.equal(await p.innerText('#print-quantity'), 'Design: 5 parts');
  await p.locator('#grid-editor').waitFor();
  return m;
}

async function download(control, name, suggested, ext) {
  const [file] = await Promise.all([p.waitForEvent('download'), control.click()]);
  await file.saveAs(out(name));
  const bytes = statSync(out(name)).size;
  assert(bytes > 0);
  suggested=checkName(file,suggested);
  const revision = report.jobs.at(-1).revision;
  if (ext) {
    await p.waitForFunction(() => probe.engine()?.can_export);
    const artifact = await p.evaluate(() => probe.engine().artifact);
    assert.deepEqual([artifact.ext, artifact.revision, artifact.part, artifact.bytes], [ext, revision, null, bytes]);
  }
  report.files.push({name, suggested, revision, bytes});
}

async function bundle(name, job) {
  assert.deepEqual(await p.evaluate(() => probe.engine().manifest), job);
  await download(p.locator('#bundle'), name, directName('gridfinity-layout',job.revision,'zip'), 'zip');
}

async function enter() {
  await p.click('#prepare');
  await p.locator('#bed').waitFor();
  assert.equal(await p.locator('main[inert]').count(), 1);
  assert.equal(await workspace().locator('.prep-row').count(), 5);
  assert.match(await workspace().innerText(), /Copies · 5 included \/ 5/);
}

async function leave() {
  await button('← Design').click();
  await workspace().waitFor({state:'detached'});
  await p.locator('#bundle:enabled').waitFor();
}

async function arrange() {
  await workspace().getByLabel('Printer', {exact:true}).selectOption('Custom');
  for (const name of ['Width','Depth']) {
    const field = workspace().getByLabel(name, {exact:true});
    await field.fill('150');
    await field.press('Tab');
  }
  await workspace().getByText(/usable 140 × 140/).waitFor();
  await workspace().locator('.prep-row').filter({hasText:'#1 · plate'}).click();
  await workspace().getByText(/mm · 0°$/).waitFor();
  await p.click('#rotate-copy');
  await workspace().getByText(/mm · 90°$/).waitFor();
  await button('Fix angle').click();
  await button('Allow turns').waitFor();
  await button('Arrange current').click();
  await workspace().getByText('Unplaced · 2', {exact:true}).waitFor();
  assert(await p.isDisabled('#export-plates'));
  report.fit = await p.innerText('.placement-status');
  assert.match(report.fit, /Check bed size, gap and allowed rotations/);
  assert.match(await workspace().innerText(), /Check slicer placement/);
  await shot('grid-fit', '.placement-status');
  await p.click('#arrange');
}

// Visit both beds and return to plate 1 for the partial download. Capture
// actual copy IDs, arrow orientations and bed rectangles for the reopen check.
async function review(label) {
  const beds = [];
  for (const [plate, count] of [[2,2],[1,3]]) {
    await button(`Plate ${plate} · ${count}`).click();
    await button('Validate').click();
    await workspace().getByText(`Placement checked · ${count} on this plate`, {exact:true}).waitFor();
    const slicer = await p.innerText('#import-check');
    assert.match(slicer, /Slicer recentering/);
    assert(slicer.includes(`Plate ${plate} · X`));
    assert.equal(await p.innerText('#export-plate'), `Download plate ${plate} · 3MF`);
    assert.match(await p.innerText('.plate-export'), new RegExp(`${count} of 5 included copies on this plate`));
    assert(await p.isEnabled('#export-plate') && await p.isEnabled('#export-plates'));
    const copies = await p.locator('#bed .prep-copy').evaluateAll(nodes => nodes.map(n => ({
      id:Number(n.id.slice(5)), label:n.querySelector('span').textContent,
      turn:n.querySelector('strong').textContent, rect:n.getAttribute('style'),
    })));
    assert.equal(copies.length, count);
    beds.push({plate, copies, slicer});
    await shot(`${label}-p${plate}`, '#bed');
  }
  assert.match(await p.innerText('#copy-1 strong'), /←/);
  assert.deepEqual(beds.flatMap(b => b.copies.map(c => c.label)).sort(),
    ['Bin a','Bin b','Bin c','Bin d','plate']);
  return beds;
}

async function save(name, job, revision, beds) {
  report.consentPending = revision === 1;
  await p.click('#save-plan');
  await workspace().getByText(/Plan saved locally|Plan in memory/).waitFor();
  await saved();
  assert.equal(report.consentPending, false);
  await download(button('Private backup'), name, backupName);
  const project = JSON.parse(readFileSync(out(name), 'utf8'));
  const stored = await p.evaluate(async id => {
    const read = req => new Promise((resolve, reject) => {
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    });
    const db = await read(indexedDB.open('part-studio'));
    try { return JSON.parse((await read(db.transaction('projects').objectStore('projects').get(id))).body); }
    finally { db.close(); }
  }, project.id);
  assert.deepEqual(stored, project);
  const doc = project.documents.find(d => d.id === project.active);
  assert.deepEqual(doc.design, job.configuration);
  const plan = doc.plan;
  assert.deepEqual([project.project_version, doc.revision, plan.revision, plan.document], [2,revision,revision,doc.id]);
  assert.deepEqual(plan.profile.bed, [150000,150000,256000]);
  assert.deepEqual([plan.profile.gap, plan.profile.edge], [5000,5000]);
  assert.deepEqual(plan.plates, [1,2]);
  assert.equal(plan.copies.length, 5);
  for (const item of job.instances) {
    const c = plan.copies.find(c => c.occurrence === item.id);
    assert(c.included && !c.extra && c.definition === job.parts[item.part].id);
    assert(beds.find(b => b.plate === c.plate).copies.some(copy => copy.id === c.id));
  }
  const plate = plan.copies.find(c => c.occurrence === 'plate');
  assert.deepEqual([plate.plate, plate.turn, plate.allowed], [1,1,2]);
  return project;
}

async function forkAndReturn(project, initial) {
  await p.click('#grid-fork');
  const fork = await accepted('Independent assembly');
  assert.deepEqual(fork.instances, initial.instances);
  await p.click('#projects');
  await p.locator('#open-source').waitFor();
  assert.match(await p.innerText('#library'), /Historical Fork · source r1 at creation\. Independent\./);
  const id = await p.locator('#library [data-document][aria-pressed=true]').getAttribute('data-document');
  assert(id && id !== project.active);
  await shot('grid-fork', '#open-source');
  await p.click('#open-source');
  const source = await accepted('Return to layout', original);
  assert.deepEqual(source.instances, initial.instances);
  await p.locator(`[data-document="${project.active}"][aria-pressed=true]`).waitFor();
  await p.click('#close-projects');
  return {id, design:fork.configuration, revision:1, origin:{kind:'fork', source:project.active, revision:1}};
}

async function edit() {
  const grid = p.locator('#grid-editor');
  await grid.getByRole('button', {name:`Cell ${bin.x},${bin.y}: ${bin.id}`, exact:true}).click();
  await grid.getByText(/Selected: Bin c .*3 U/).waitFor();
  await grid.getByLabel(/Edit all identical bins/).uncheck();
  await grid.getByRole('button', {name:'Height +', exact:true}).click();
  const job = await accepted('Bin c · 4 U', revised);
  await shot('grid-taller', '#grid-editor');
  await enter();
  await workspace().getByText(/Source changed\. Review before export/).waitFor();
  report.stale = await p.innerText('#workspace .alert');
  assert.match(report.stale, /Previous plan r1 · design r2/);
  assert.equal(await p.innerText('#copy-review'), 'Keep 5 copies · reset 1 placement · 0 excluded · remove 0 · add 0 unplaced');
  for (const id of ['printer','arrange','rotate-copy','save-plan','export-plate','export-plates'])
    assert(await p.isDisabled(`#${id}`), `Stale plan: ${id}`);
  await shot('grid-stale', '#workspace .alert');
  await button('Review and reconcile').click();
  await workspace().getByText(/1 copy awaiting placement/).waitFor();
  report.reconciled = await workspace().locator('.prep-row').allInnerTexts();
  assert.equal(report.reconciled.length, 5);
  assert.equal(report.reconciled.filter(r => /Unplaced/.test(r)).length, 1);
  assert(report.reconciled.some(r => /#4 · Bin c\s*Unplaced/.test(r)));
  assert(await p.isDisabled('#export-plates'));
  for (const bed of report.grid) {
    const kept=bed.copies.filter(c=>c.id!==4);
    await button(`Plate ${bed.plate} · ${kept.length}`).click();
    const actual=await p.locator('#bed .prep-copy').evaluateAll(nodes=>nodes.map(n=>({
      id:Number(n.id.slice(5)), label:n.querySelector('span').textContent,
      turn:n.querySelector('strong').textContent, rect:n.getAttribute('style'),
    })));
    assert.deepEqual(actual,kept);
  }
  await shot('grid-reconciled', '.placement-status');
  await p.click('#arrange');
  return job;
}

// OCCT advances generated product labels and usage IDs across exports
// (M8.2). Compare STEP coordinate and placement records, plus every other
// bundle member, without rewriting either archive.
function geometry(name) {
  return JSON.parse(execFileSync('python3', ['-c', String.raw`
import hashlib, json, re, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z:
    step = z.read('assembly.step')
    records = [s for s in step.split(b';') if re.search(
        rb'=\s*(CARTESIAN_POINT|DIRECTION|AXIS2_PLACEMENT_3D|ITEM_DEFINED_TRANSFORMATION|REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION)\s*\(', s)]
    print(json.dumps(dict(records=len(records), placements=hashlib.sha256(b';'.join(records)).hexdigest(),
        members={n:hashlib.sha256(z.read(n)).hexdigest() for n in z.namelist() if n != 'assembly.step'})))
`, out(name)]));
}

function plateCounts(name) {
  const counts = JSON.parse(execFileSync('python3', ['-c', `
import io, json, sys, zipfile, xml.etree.ElementTree as ET
with zipfile.ZipFile(sys.argv[1]) as z:
    counts = []
    for path in sorted(z.namelist()):
        with zipfile.ZipFile(io.BytesIO(z.read(path))) as plate:
            model = ET.fromstring(plate.read('3D/3dmodel.model'))
            counts.append([path, len(model.findall('{*}build/{*}item'))])
    print(json.dumps(counts))
`, out(name)]));
  assert.deepEqual(counts, [['plate-001.3mf',3], ['plate-002.3mf',2]]);
  return counts;
}

async function run() {
  await p.goto(server.root + '/customizer/?debug&model=gridfinity-layout');
  const initial = await accepted('PS1 defaults', original);
  assert.equal(await p.textContent('#save-status'), 'Session only');
  report.renderer = await diagnostics(p);
  assert.equal(report.renderer.navigatorGPU, false);
  assert.match(report.renderer.backend, /WebGL2/i);
  assert.match(report.renderer.adapter, /SwiftShader/i);
  await shot('grid-design');
  await bundle('grid-before.zip', initial);
  await enter();
  await arrange();
  report.grid = await review('grid');
  const project = await save('grid.json', initial, 1, report.grid);
  assert.equal(project.documents.length, 1);
  await download(p.locator('#export-plate'), 'grid.3mf', plateName, 'plate');
  await download(p.locator('#export-plates'), 'grid.zip', platesName, 'plates');
  await leave();
  await bundle('grid-after.zip', initial);
  await enter();
  await p.locator('#delete-plan:enabled').waitFor();
  report.reopened = await review('grid-reopened');
  assert.deepEqual(report.reopened, report.grid);
  await leave();
  const fork = await forkAndReturn(project, initial);
  const updated = await edit();
  report.revised = await review('revised');
  const next = await save('revised.json', updated, 2, report.revised);
  assert.deepEqual([next.id, next.active, next.documents.length], [project.id, project.active, 2]);
  const [source, assembly] = next.documents;
  assert.equal(source.id, project.active);
  assert.deepEqual(assembly, {...fork, name:'Editable assembly', trashed:false});
  const before = project.documents[0].plan;
  assert.notEqual(source.plan.source, before.source);
  for (const c of source.plan.copies) {
    const old = before.copies.find(o => o.occurrence === c.occurrence);
    if (c.occurrence === bin.id) {
      assert.deepEqual([old.id,c.id], [4,4]);
      assert.notEqual(c.geometry, old.geometry);
    } else assert.deepEqual([c.id,c.geometry], [old.id,old.geometry]);
  }
  await download(p.locator('#export-plates'), 'revised.zip', platesName, 'plates');
  await leave();
  await bundle('revised-design.zip', updated);

  report.geometry = geometry('grid-before.zip');
  assert(report.geometry.records > 0);
  assert.deepEqual(geometry('grid-after.zip'), report.geometry);
  assert.notEqual(geometry('revised-design.zip').placements, report.geometry.placements);
  report.counts = {grid:plateCounts('grid.zip'), revised:plateCounts('revised.zip')};
  const single = execFileSync('python3', ['-c',
    'import sys,zipfile; sys.stdout.buffer.write(zipfile.ZipFile(sys.argv[1]).read("plate-001.3mf"))',
    out('grid.zip')], {maxBuffer:64*1024*1024});
  assert(single.equals(readFileSync(out('grid.3mf'))), 'Single plate differs from plate 1 of the set');
  assert(!readFileSync(out('grid.zip')).equals(readFileSync(out('revised.zip'))), 'Unchanged print set');
  assert.deepEqual(p.workers().map(w => w.url()), [server.root + '/customizer/engine-worker.js']);
  for (const asset of ['/customizer/engine-worker.js','/cad/cad_worker.js','/cad/cad_worker_bg.wasm'])
    assert.equal(report.requests.filter(path => path === asset).length, 1, asset);
  const {traffic, violations} = await p.evaluate(() => ({traffic:probe.traffic, violations:probe.violations}));
  report.traffic = traffic;
  assert.deepEqual(violations, []);
  assert.deepEqual(traffic.filter(t => t.kind === 'build').map(t => t.revision), report.jobs.map(j => j.revision));
  const first = initial.revision, last = updated.revision;
  assert.deepEqual(traffic.filter(t => t.kind === 'export').map(t => [t.revision,t.ext]), [
    [first,'zip'], [first,'stock'], [first,'plate'], [first,'plates'], [first,'zip'],
    [last,'stock'], [last,'plates'], [last,'zip']]);
  assert.deepEqual(report.downloads, report.files.map(f => f.suggested));
  assert.deepEqual(report.errors, []);
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args:flags, headless:process.env.HEADED !== '1'});
  report.chromium = browser.version();
  p = await browser.newPage({viewport:{width:1440,height:960}, serviceWorkers:'block'});
  p.setDefaultTimeout(30000);
  await guard();
  await run();
  console.log('PASS Gridfinity · 5 copies, two plates, retained plan, independent fork, bin c 3 → 4 U');
} catch (e) {
  report.failure = e.stack;
  if (p && !p.isClosed()) {
    report.last = await p.locator('#workspace, #save-status, [role=alert]').allTextContents().catch(() => []);
    report.traffic = await p.evaluate(() => probe.traffic).catch(() => []);
    await p.screenshot({path:out('failure.png')}).catch(() => {});
  }
  console.error(report.errors);
  throw e;
} finally {
  await browser?.close();
  server.close();
  writeFileSync(out('plates8.json'), JSON.stringify(report, null, 2)+'\n', {flag:'wx'});
}
