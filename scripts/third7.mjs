// Isolated extension checkout: CAD=/.../cad DIST=/.../dist node scripts/third7.mjs NEW_OUTPUT
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {mkdirSync, readFileSync, realpathSync, statSync} from 'node:fs';
import {dirname, isAbsolute, join, resolve} from 'node:path';
import {serve, session} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const {CAD, DIST} = process.env;
assert(CAD && DIST && isAbsolute(CAD) && isAbsolute(DIST) && process.argv.length === 3,
  'Set absolute CAD and DIST and supply a fresh output directory');
const output = resolve(process.argv[2]);
assert.equal(realpathSync(dirname(output)), dirname(output), 'Use a real output parent');
mkdirSync(output, {mode:0o700});
const out = name => join(output, name);
const project = out('project.cadproject.json'), zip = out('stand.zip');
const run = (bin, ...args) => JSON.parse(execFileSync(bin, args, {encoding:'utf8', timeout:120000}));
const cli = (...args) => run(CAD, '--json', ...args);
const stand = lift => ({format_version:1, model:'test-stand', model_version:1, parameters:{lift}});

// Inspect the actual downloads without extracting any archive paths.
const bundle = path => run('python3', '-c', `
import json, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z:
    if z.testzip() or any(not f.file_size for f in z.infolist()):
        raise ValueError("Corrupt or empty ZIP member")
    print(json.dumps(dict(files=sorted(z.namelist()), config=json.loads(z.read("config.json")),
        manifest=json.loads(z.read("manifest.json")), bom=json.loads(z.read("bom.json")),
        text=z.read("bom.txt").decode())))
`, path);

function compareNative(saved, accepted) {
  assert.equal(cli('project', 'validate', project).valid, true);
  const list = cli('project', 'list', project);
  assert.equal(list.active, saved.active);
  assert.deepEqual(list.documents, saved.documents.map(({id, design, revision, trashed}) =>
    ({id, model:design.model, revision, trashed})));
  for (const [i, doc] of saved.documents.entries()) {
    const dir = out(i ? 'fork' : 'source');
    cli('project', 'extract', project, doc.id, '--out', dir);
    assert.deepEqual(JSON.parse(readFileSync(join(dir, 'design.json'))), doc.design);
  }
  const source = out('source/design.json');
  assert.deepEqual(cli('materialize', source), saved.documents[1].design);
  const counts = cli('quantities', source);
  assert.deepEqual(counts, {plate:1, spacer:2, clearance:1});
  const native = cli('generate', source, '--format', 'zip', '--out', out('native'));
  const workerZip = bundle(zip), nativeZip = bundle(out('native/bundle.zip'));
  assert.deepEqual(workerZip.files, nativeZip.files);
  assert.deepEqual(workerZip.files, ['config.json', 'manifest.json', 'bom.json', 'bom.txt',
    'assembly.step', 'assembly.glb', 'assembly.3mf',
    ...['plate', 'spacer'].flatMap(id => ['step', 'stl', 'glb', '3mf'].map(ext => `parts/${id}.${ext}`))
  ].sort());
  assert.equal(workerZip.text, nativeZip.text);
  // CLI and worker have independent revision counters and preview tessellations.
  for (const [archive, job] of [[workerZip, accepted], [nativeZip, native]]) {
    const m = archive.manifest;
    assert.equal(m.revision, job.revision);
    assert.deepEqual(archive.config, stand(6));
    assert.deepEqual(m.configuration, archive.config);
    assert.deepEqual(m.configuration, job.configuration);
    assert.deepEqual(m.instances, job.instances);
    assert.deepEqual(m.instances, native.instances);
    assert.deepEqual(m.parts.map(p => [p.id, p.reference]),
      [['plate', false], ['spacer', false], ['clearance', true]]);
    assert.deepEqual(m.export.build.map(row => row.part), ['plate', 'spacer', 'spacer']);
    assert.deepEqual(archive.bom, counts);
    assert.deepEqual(m.stand, counts);
    assert.equal(m.bom_text, archive.text);
  }
}

const {page, browser, errors} = await session({noGpu:true});
const server = await serve(DIST, {'Cache-Control':'no-store'});
const button = name => page.getByRole('button', {name, exact:true});
const lift = page.locator('.parameter-form input[name="/lift"]');
const fork = button('Open as editable assembly');
const open = async () => {
  if (!await page.locator('#library').count()) await page.click('#projects');
};
async function download(selector) {
  const [file] = await Promise.all([page.waitForEvent('download'), page.click(selector)]);
  assert.equal(await file.failure(), null);
  return file;
}
async function backup(path) {
  await open();
  const file = await download('#backup');
  if (path) await file.saveAs(path);
  return JSON.parse(readFileSync(path || await file.path()));
}
async function ready(design, status='Saved locally') {
  await page.waitForFunction(({model, lift, status}) => {
    const e = probe.engine(), d = e?.manifest?.configuration;
    return document.querySelector('#save-status')?.textContent === status &&
      e?.can_export && e.accepted === e.revision && probe.frames()[0]?.revision === e.accepted &&
      d?.model === model && d.parameters.lift === lift;
  }, {model:design.model, lift:design.parameters.lift, status});
  const e = await page.evaluate(() => probe.engine());
  assert.equal(e.manifest.revision, e.accepted);
  assert.deepEqual(e.manifest.configuration, design);
  return e;
}

try {
  await page.addInitScript(observe);
  page.on('dialog', dialog => {
    if (dialog.type() === 'prompt' && dialog.message() === 'Project name') return dialog.accept('Lab');
    if (dialog.type() === 'prompt' && dialog.message() === 'First document') return dialog.accept('Stand');
    if (dialog.type() === 'confirm' && dialog.message().startsWith('Save locally')) return dialog.accept();
    errors.push(`Unexpected dialog: ${dialog.message()}`);
    return dialog.dismiss();
  });
  await page.goto(`${server.root}/customizer/?model=test-stand&debug`);
  await ready(stand(0), 'Session only');
  await open();
  await button('New local project').click();
  const initial = await ready(stand(0));
  const original = await backup();
  assert.equal(original.documents.length, 1);
  const [first] = original.documents;
  assert.equal(original.active, first.id);
  assert.deepEqual(first.design, stand(0));
  await page.click('#close-projects');
  await page.evaluate(() => { probe.traffic.length = 0; });

  await lift.fill('21');
  await page.locator('[data-path="/lift"] [data-finding="maximum"][data-blocking=true]').first().waitFor();
  await page.locator('#export:disabled').waitFor();
  assert.equal(await lift.getAttribute('aria-invalid'), 'true');
  assert(await page.isDisabled('#bundle') && await fork.isDisabled());
  assert.deepEqual(await backup(), original);
  const draft = await page.evaluate(() => probe.engine());
  assert.equal(draft.can_export, false);
  assert.equal(draft.accepted, initial.accepted);
  assert.deepEqual(await page.evaluate(() => probe.traffic.filter(t => t.kind === 'build')), []);
  await page.click('#close-projects');

  await lift.fill('6');
  const repaired = await ready(stand(6));
  assert(repaired.accepted > draft.revision);
  await (await download('#bundle')).saveAs(zip);
  const exported = await ready(stand(6));
  assert.equal(exported.artifact.revision, repaired.accepted);
  assert.equal(exported.artifact.bytes, statSync(zip).size);
  const traffic = await page.evaluate(() => probe.traffic);
  assert.deepEqual(traffic.filter(t => t.kind === 'build').map(t => t.revision), [repaired.accepted]);
  assert(traffic.some(t => t.kind === 'export' && t.ext === 'zip' && t.revision === repaired.accepted));

  await fork.click();
  await page.waitForFunction(() => probe.engine()?.manifest?.configuration.model === 'assembly');
  const assembly = await page.evaluate(() => probe.engine().manifest.configuration);
  assert.equal(assembly.model_version, 2);
  assert.deepEqual(assembly.parameters.instances.map(i => i.translation[2]), [6, 10, 10, 10]);
  await ready(assembly);
  const saved = await backup(project);
  assert.equal(saved.documents.length, 2);
  const [source, copy] = saved.documents;
  assert.deepEqual(source, {...first, revision:first.revision + 1, design:stand(6)});
  assert.notEqual(copy.id, source.id);
  assert.equal(saved.active, copy.id);
  assert.deepEqual(copy.origin, {kind:'fork', source:source.id, revision:source.revision});
  assert.deepEqual(copy.design, assembly);
  compareNative(saved, repaired.manifest);
  assert.deepEqual(await page.evaluate(() => probe.violations), []);

  // Creating a local project removes the model query that would bypass IndexedDB restore.
  assert(!new URL(page.url()).searchParams.has('model'));
  await page.reload();
  await ready(assembly);
  assert.deepEqual(await backup(), saved);
  await page.click('#open-source');
  await ready(stand(6));
  await page.click('#close-projects');
  await lift.fill('9');
  await ready(stand(9));
  assert.deepEqual(await backup(), {...saved, active:source.id, documents:[
    {...source, revision:source.revision + 1, design:stand(9)}, copy
  ]});

  // Reopen the downloaded bytes in a separate session at the original 6 mm setting.
  await page.getByLabel('Open in session', {exact:true}).setInputFiles(project);
  await ready(assembly, 'Session only');
  const restored = await backup();
  assert.notEqual(restored.id, saved.id);
  assert.deepEqual(restored, {...saved, id:restored.id});
  assert.deepEqual(await page.evaluate(() => probe.violations), []);
  assert.deepEqual(errors, []);
  console.log(JSON.stringify({browser:browser.version(), output, accepted:repaired.accepted,
    sourceRevision:source.revision, traffic, restore:true, independentFork:true, bundleMetadataParity:true}));
} finally {
  await browser.close();
  server.close();
}
