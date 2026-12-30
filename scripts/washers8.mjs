// DIST=isolated/site node scripts/washers8.mjs FRESH_DIR
// M8.3: one design occurrence, six print copies. Keep the actual downloads
// for the geometry readers. The package checks here only inspect structure.
import assert from 'node:assert/strict';
import {backupName,plateName,platesName,directName,checkName} from './download-names.mjs';
import {execFileSync} from 'node:child_process';
import {mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {chromium} from 'playwright';
import {args, diagnostics, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir && process.env.DIST, 'Usage: DIST=isolated/site node scripts/washers8.mjs FRESH_DIR');
const dist = resolve(process.env.DIST);
assert.deepEqual(readdirSync(dist).sort(), ['cad', 'customizer'], 'Serve only Customizer and its worker');
mkdirSync(dir, {recursive:true});
assert.deepEqual(readdirSync(dir), [], 'Use a fresh evidence directory');
const flags = [...new Set([...args, '--enable-unsafe-swiftshader', '--use-angle=swiftshader'])];
const report = {dist, args:flags, profiles:[], screens:[], files:[], retries:[], acknowledgments:[]};
const server = await serve(dist, {'Cache-Control':'no-store'});
const worker = '/customizer/engine-worker.js';
const boreField = '.parameter-form input[name="/bore"]';
const design = bore => ({format_version:1, model:'washer', model_version:1,
  parameters:{outside_diameter:12, bore, thickness:2}});
const read = name => readFileSync(join(dir, name));
const button = name => p.locator('#workspace').getByRole('button', {name, exact:true});
const saved = () => p.waitForFunction(() => document.querySelector('#save-status')?.textContent === 'Saved locally');
let browser, p, profile, visit;

async function guard(ctx) {
  const {errors, requests, downloads, dialogs} = profile;
  await ctx.route('**/*', route => {
    const req = route.request(), url = new URL(req.url());
    requests.push(url.pathname + url.search);
    if (url.origin === server.root && req.method() === 'GET' &&
        /^\/(customizer\/|cad\/cad_worker(_bg\.wasm|\.js)$)/.test(url.pathname)) return route.continue();
    errors.push(`Unexpected request: ${req.method()} ${url}`);
    return route.abort();
  });
  await ctx.routeWebSocket('**/*', socket => {
    errors.push(`Unexpected socket: ${socket.url()}`);
    return socket.close();
  });
  ctx.on('requestfailed', req => errors.push(`${req.failure()?.errorText} ${req.url()}`));
  ctx.on('response', r => { if (!r.ok()) errors.push(`${r.status()} ${r.url()}`); });
  ctx.on('weberror', e => errors.push(String(e.error())));
  ctx.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
  p.on('download', file => downloads.push(file.suggestedFilename()));
  p.on('dialog', d => {
    dialogs.push(d.message());
    if (profile.consent && d.type() === 'confirm' &&
        d.message().startsWith('Save locally in this profile and origin?')) {
      profile.consent = false;
      return d.accept();
    }
    errors.push(`Unexpected ${d.type()}: ${d.message()}`);
    return d.dismiss();
  });
  await p.addInitScript(observe);
  await p.addInitScript(() => Object.defineProperty(navigator, 'gpu', {value:undefined}));
}

async function shot(name) {
  await p.evaluate(() => probe.settle());
  const screen = `${name}.png`;
  await p.screenshot({path:join(dir, screen)});
  report.screens.push(screen);
}

async function accepted(bore, local = false) {
  const after = visit.jobs.at(-1)?.revision || 0;
  await p.waitForFunction(({after, status}) => {
    const e = probe.engine();
    return e?.can_export && e.accepted > after && e.revision === e.accepted &&
      probe.frames()[0]?.revision === e.accepted && document.querySelector('#export:enabled') &&
      document.querySelector('#save-status')?.textContent === status;
  }, {after, status:local ? 'Saved locally' : 'Session only'});
  const {revision, configuration, instances, parts} = await p.evaluate(() => probe.engine().manifest);
  visit.jobs.push({revision, configuration, instances, volume:parts[0]?.volume_mm3});
  assert.deepEqual(configuration, design(bore));
  if (await p.locator('#switch-document').count()) assert(await p.isVisible('#switch-document'));
  else assert.equal(await p.inputValue('#model'), 'washer');
  assert.equal(Number(await p.inputValue(boreField)), bore);
  assert.equal(await p.innerText('#nominal-fit'),
    `Design: 12 mm outside · ${bore} mm bore · 2 mm thick · radial wall ${((12-bore)/2).toFixed(3)} mm`);
  assert.equal(await p.innerText('#print-quantity'), 'Design: 1 part');
  assert.deepEqual(parts.map(part => part.id), ['washer']);
  assert.deepEqual(instances.map(i => i.part), [0]);
  assert(Math.abs(parts[0].volume_mm3 - Math.PI * (36 - (bore / 2)**2) * 2) < 0.001);
  assert.equal(await p.locator('main.modeling, #new-part, #find-operation, #edit-component, #part-apply').count(), 0);
  assert.deepEqual(await p.locator('[role=alert]').allTextContents(), []);
}

async function finishVisit() {
  visit.renderer = await diagnostics(p);
  assert.equal(visit.renderer.navigatorGPU, false);
  assert.match(visit.renderer.backend, /WebGL2/i);
  assert.match(visit.renderer.adapter, /SwiftShader/i);
  assert.deepEqual(p.workers().map(w => w.url()), [server.root + worker]);
  const {traffic, violations} = await p.evaluate(() => ({traffic:probe.traffic, violations:probe.violations}));
  visit.traffic = traffic;
  assert.deepEqual(violations, []);
  assert.equal(traffic.filter(t => t.kind === 'start').length, 1);
  for (const {revision} of visit.jobs) assert(traffic.some(t => t.kind === 'build' && t.revision === revision));
  assert.deepEqual(traffic.filter(t => t.kind === 'export').map(t => [t.revision, t.ext]), visit.exports);
  assert.deepEqual(profile.errors, []);
}

async function download(control, name, suggested, ext) {
  const [file] = await Promise.all([p.waitForEvent('download'), control.click()]);
  suggested=checkName(file,suggested);
  await file.saveAs(join(dir, name));
  const data = read(name);
  assert(data.length > 0);
  report.files.push({name, suggested, bytes:data.length});
  if (ext) visit.exports.push([visit.jobs.at(-1).revision, ext]);
  return data;
}

async function enter() {
  await p.click('#prepare');
  await p.locator('#workspace #bed').waitFor();
  assert.equal(await p.locator('main[inert]').count(), 1);
  const revision = visit.jobs.at(-1).revision;
  if (!visit.exports.some(([r, ext]) => r === revision && ext === 'stock')) visit.exports.push([revision, 'stock']);
}

async function leave() {
  await button('← Design').click();
  await p.locator('#workspace').waitFor({state:'detached'});
  await p.locator('#prepare:enabled').waitFor();
  assert.equal(await p.evaluate(() => probe.engine().accepted), visit.jobs.at(-1).revision);
}

async function blocked() {
  for (const id of ['export-plate', 'export-plates']) assert(await p.isDisabled(`#${id}`), id);
}

async function review(previous) {
  const warning = p.locator('#workspace .alert-warning').filter({hasText:'Source changed'});
  await warning.waitFor();
  report.stale = {warning:await warning.innerText(), copies:await p.locator('.prep-row').allInnerTexts()};
  assert.equal(report.stale.copies.length, 6);
  assert.match(report.stale.warning, /Previous plan r1 · design r2/);
  assert.equal(await p.innerText('#copy-review'), 'Keep 6 copies · reset 6 placements · 0 excluded · remove 0 · add 0 unplaced');
  assert(await p.isDisabled('#printer'));
  assert(await p.locator('#workspace').getByLabel('Gap',{exact:true}).isDisabled());
  await blocked();
  for (const id of ['arrange', 'save-plan', 'rotate-copy']) assert(await p.isDisabled(`#${id}`), id);
  assert(await button('Duplicate').isDisabled());
  await shot('stale');
  await button('Review and reconcile').click();
  await warning.waitFor({state:'detached'});
  await blocked();
  const rows=await p.locator('.prep-row').allInnerTexts();
  assert.deepEqual(rows.map(row=>Number(row.match(/^#(\d+)/)[1])),previous.copies.map(c=>c.id));
  assert(rows.every(row=>row.includes('Unplaced')));
  assert.equal(await p.locator('#bed .prep-copy').count(), 0);
  report.stale.replacement = rows;
  await shot('reconciled');
}

async function poses() {
  await p.locator('.placement-status').getByText('Placement checked · 6 on this plate', {exact:true}).waitFor();
  assert.equal(await p.locator('.prep-row').count(), 6);
  const copies = await p.locator('#bed .prep-copy').evaluateAll(nodes => nodes.map(n => ({
    id:Number(n.id.slice(5)), style:n.getAttribute('style'), arrow:n.querySelector('strong').textContent.trim().at(-1),
  })));
  assert.equal(copies.length, 6);
  assert.equal(new Set(copies.map(c => c.style)).size, 6);
  return copies;
}

async function arrange(name, first) {
  await p.locator('.placement-status').getByText(first?/1 copy awaiting placement/:/6 copies awaiting placement/).waitFor();
  await blocked();
  if(first) {
    await p.fill('#quantity','6');
    await button('Set quantity').click();
    await p.locator('#workspace').getByText('Copies · 6 included / 6', {exact:true}).waitFor();
  }
  await blocked();
  await p.click('#arrange');
  const before = await poses();
  await p.locator('.prep-row').first().click();
  await p.click('#rotate-copy');
  // The meshed cylinder's XY extents differ by 1 µm. Turning the first
  // copy in a tightly packed row consumes part of the 5 mm gap.
  await p.locator('.placement-status').getByText(/collision or insufficient gap/).waitFor();
  await blocked();
  await shot(`${name}-gap`);
  await p.locator(`#copy-${before[0].id}`).press('ArrowLeft');
  await button('Validate').click();
  await p.getByText('Rechecked production bounds', {exact:true}).waitFor();
  const placed = await poses();
  const validation = await p.innerText('.placement-status');
  assert.match(await p.innerText('#fit-check'), /Test close fits.*STEP excludes plate edits/);
  assert.match(await p.innerText('#keep-plan'), /Save locally|before returning to Design/);
  assert.match(await p.locator('.prep-row').first().innerText(),/P1 · 90°/);
  const arrows = '↑←↓→';
  assert.equal(placed[0].arrow, arrows[(arrows.indexOf(before[0].arrow) + 1) % 4]);
  assert.deepEqual(placed.slice(1), before.slice(1));
  const check = await p.innerText('#import-check');
  assert.match(check, /Plate 1 · X/);
  await shot(`${name}-arranged`);
  profile.consent = first;
  await p.click('#save-plan');
  await p.getByText(/Plan saved locally|Plan in memory/).waitFor();
  await saved();
  assert(!profile.consent, 'Expected explicit local project consent');
  assert.equal(profile.dialogs.length, 1);
  await leave();
  await enter();
  assert.deepEqual(await poses(), placed);
  assert.equal(await p.innerText('#import-check'), check);
  const project = JSON.parse(await download(button('Private backup'), `${name}.json`, backupName));
  assert.equal(project.project_version, 2);
  assert.equal(project.documents.length, 1);
  const [{design:configuration, id, revision, plan}] = project.documents;
  assert.equal(project.active, id);
  assert.deepEqual(configuration, visit.jobs.at(-1).configuration);
  assert.equal(revision, first ? 1 : 2);
  assert.equal(plan.document, id);
  assert.equal(plan.revision, revision);
  assert.deepEqual(plan.plates, [1]);
  assert.deepEqual(plan.copies.map(c => c.id), placed.map(c => c.id));
  assert.deepEqual(plan.copies.map(c => arrows[c.turn]), placed.map(c => c.arrow));
  assert.equal(new Set(plan.copies.map(c => c.xy.join(','))).size, 6);
  for (const [i, c] of plan.copies.entries()) {
    assert(c.included && c.plate === 1 && c.definition === 'washer' && c.extra === (i > 0));
    assert.equal(c.geometry, plan.copies[0].geometry);
    assert.equal(c.occurrence, plan.copies[0].occurrence);
  }
  return {project:project.id, plan, placed, validation, check};
}

async function plate(name) {
  const ack = p.locator('#accept-import');
  if (await ack.count()) {
    assert(!await ack.isChecked());
    await blocked();
    await ack.check();
    assert(await ack.isChecked());
    report.acknowledgments.push({name, warning:await p.innerText('#import-check')});
  }
  assert.equal(await p.innerText('#export-plate'), 'Download plate 1 · 3MF');
  assert(await p.isEnabled('#export-plates'));
  return download(p.locator('#export-plate'), `${name}.3mf`, plateName, 'plate');
}

async function retry(name, label) {
  const bytes = await plate(`${name}-${label}`);
  const identical = bytes.equals(read(`${name}.3mf`));
  report.retries.push({name, label, identical});
  assert(identical, `${name}: 3MF changed on ${label}`);
}

function packageCounts(name) {
  // Read the complete set with the standard library, then compare the nested
  // plate directly to the single-plate download. Never diff binary buffers.
  const member = execFileSync(process.env.PYTHON || 'python3', ['-c', `
import io, sys, zipfile, xml.etree.ElementTree as ET
with zipfile.ZipFile(sys.argv[1]) as archive:
    if archive.namelist() != ['plate-001.3mf']:
        raise ValueError(archive.namelist())
    data = archive.read('plate-001.3mf')
with zipfile.ZipFile(io.BytesIO(data)) as plate:
    model = ET.fromstring(plate.read('3D/3dmodel.model'))
    items = model.findall('{*}build/{*}item')
    if plate.testzip() or len(items) != 6 or len({i.attrib['transform'] for i in items}) != 6:
        raise ValueError('Expected six distinct placements on the washer plate')
sys.stdout.buffer.write(data)
`, join(dir, `${name}.zip`)], {maxBuffer:16 * 1024 * 1024});
  assert(member.equals(read(`${name}.3mf`)), `${name}: ZIP member differs from the plate`);
  const step = read(`${name}.step`).toString('ascii');
  assert(step.startsWith('ISO-10303-21;') && step.trimEnd().endsWith('END-ISO-10303-21;'));
  const solids = step.match(/\bMANIFOLD_SOLID_BREP\s*\(/g)?.length || 0;
  assert.equal(solids, 1, 'Full design STEP must contain one washer');
  return {stepSolids:solids, plateItems:6, zipPlates:1};
}

async function manufacture(name, bore, prior) {
  await p.fill(boreField, String(bore));
  await p.press(boreField, 'Tab');
  await accepted(bore, !!prior);
  await shot(`${name}-design`);
  await enter();
  if (prior) await review(prior.plan);
  const result = report[name] = await arrange(name, !prior);
  if (prior) {
    assert.equal(result.project, prior.project);
    assert.equal(result.plan.document, prior.plan.document);
    assert.notEqual(result.plan.source, prior.plan.source);
    assert.notEqual(result.plan.copies[0].geometry, prior.plan.copies[0].geometry);
    assert.deepEqual(result.plan.copies.map(c=>c.id),prior.plan.copies.map(c=>c.id));
  }
  await plate(name);
  await download(p.locator('#export-plates'), `${name}.zip`, platesName, 'plates');
  await leave();
  assert(await p.isHidden('#target'));
  await p.selectOption('#format', 'step');
  assert.equal(await p.inputValue('#target'), '*');
  await download(p.locator('#export'), `${name}.step`, directName('washer',visit.jobs.at(-1).revision,'step'), 'step');
  result.counts = packageCounts(name);

  const draws = await p.evaluate(() => probe.frames()[0].draws);
  result.view = await p.inputValue('#orientation') === 'Top' ? 'Isometric' : 'Top';
  await p.selectOption('#orientation', result.view);
  await p.waitForFunction(n => probe.frames()[0]?.draws > n, draws);
  assert.equal(await p.inputValue('#orientation'), result.view);
  await shot(`${name}-view`);
  await enter();
  assert.deepEqual(await poses(), result.placed);
  await retry(name, 'view');
  await leave();
  return result;
}

async function restored(name, label) {
  await enter();
  assert.deepEqual(await poses(), report[name].placed);
  const backup = JSON.parse(await download(button('Private backup'), `${name}-${label}.json`, backupName));
  const expected = JSON.parse(read(`${name}.json`));
  if (label === 'session') {
    assert.notEqual(backup.id, expected.id);
    expected.id = backup.id;
  }
  assert.deepEqual(backup, expected);
  await shot(`${name}-${label}`);
  await retry(name, label);
  await leave();
}

async function run(name, task) {
  profile = {name, requests:[], dialogs:[], downloads:[], visits:[], errors:[]};
  report.profiles.push(profile);
  const start = report.files.length;
  const ctx = await browser.newContext({viewport:{width:1440, height:960}, serviceWorkers:'block'});
  p = await ctx.newPage();
  p.setDefaultTimeout(30000);
  try {
    await guard(ctx);
    visit = {jobs:[], exports:[]};
    profile.visits.push(visit);
    await p.goto(server.root + '/customizer/?debug&model=washer');
    await accepted(5.4);
    await task();
    await finishVisit();
    for (const asset of [worker, '/cad/cad_worker.js', '/cad/cad_worker_bg.wasm'])
      assert.equal(profile.requests.filter(path => path === asset).length, profile.visits.length, asset);
    assert.deepEqual(profile.downloads, report.files.slice(start).map(f => f.suggested));
  } catch (e) {
    profile.failure = e.stack;
    profile.last = await p.locator('#save-status, #workspace, [role=alert], footer output').allTextContents().catch(() => []);
    await p.screenshot({path:join(dir, `${name}-failure.png`)}).catch(() => {});
    throw e;
  } finally {
    await ctx.close();
  }
  assert.deepEqual(profile.errors, []);
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args:flags, headless:process.env.HEADED !== '1'});
  report.chromium = browser.version();
  await run('local', async () => {
    const original = await manufacture('original', 6.6);
    await manufacture('revised', 7.2, original);
    assert(!read('original.3mf').equals(read('revised.3mf')), 'Bore change left the plate unchanged');
    await finishVisit();
    visit = {jobs:[], exports:[]};
    profile.visits.push(visit);
    await p.reload();
    await accepted(7.2, true);
    await restored('revised', 'reload');
  });
  await run('backup', async () => {
    await p.click('#projects');
    await p.getByLabel('Open in session', {exact:true}).setInputFiles(join(dir, 'original.json'));
    await accepted(6.6);
    await p.click('#close-projects');
    await restored('original', 'session');
  });
  console.log('PASS washer 6.6 → 7.2 · one STEP solid, six print copies · review, view, reload and backup');
} finally {
  await browser?.close();
  server.close();
  writeFileSync(join(dir, 'washers8.json'), JSON.stringify(report, null, 2)+'\n', {flag:'wx'});
}
