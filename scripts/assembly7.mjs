// Direct, sequential requests to the matched Studio worker. From the repo root:
// CAD=... DIST=... PYTHON=... node scripts/assembly7.mjs MANUFACTURING NEW_OUTPUT
// MANUFACTURING is the manufacturing directory of a baseline7.py run.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {mkdirSync, readFileSync, realpathSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {serve, session} from './browser05.mjs';

const [input, output] = process.argv.slice(2);
const {CAD, DIST = 'dist', PYTHON = 'python3'} = process.env;
assert(input && output && CAD, 'Set CAD and supply MANUFACTURING NEW_OUTPUT');
assert.equal(realpathSync(dirname(output)), resolve(dirname(output)), 'Use a real output parent');
mkdirSync(output);
const out = name => join(output, name);
const save = (name, data) => writeFileSync(out(name), data, {flag:'wx'});
const read = path => readFileSync(path, 'utf8');
const frozen = name => join(input, name);
const example = name => `examples/${name}.json`;
const json = path => JSON.parse(read(path));
const digest = data => createHash('sha256').update(data).digest('hex');
const run = (bin, ...args) => execFileSync(bin, args, {encoding:'utf8', timeout:120000});
const cli = (...args) => JSON.parse(run(CAD, '--json', ...args));
const inputs = json(frozen('inputs.json'));
const cases = json(frozen('cases.json'));
const release = dirname(realpathSync(input));
assert.equal(realpathSync(DIST), join(release, 'matched/dist'), 'Use the matched worker');
assert.equal(realpathSync(CAD), join(release, 'matched/cad'), 'Use the matched CLI');
assert.equal(digest(readFileSync(CAD)), inputs[realpathSync(CAD)], 'CLI differs from manufacturing run');
run('python3', 'scripts/baseline7.py', '--verify', release);
const sources = json(join(release, 'inputs.json')).files;
for (const path of ['examples/chain.json','examples/asymmetric.step'])
  assert.equal(digest(readFileSync(path)), sources[path], path);
for (const name of ['mount-v1','attached-v2','reference','independent-copy','subrack','subrack-fork','gridfinity'])
  assert.equal(cases[name].status, 'passed', name);
for (const [file, hash] of Object.entries(inputs))
  if (file.startsWith('examples/')) assert.equal(digest(readFileSync(file)), hash, file);

function near(actual, expected, tolerance = 1e-8) {
  assert.equal(actual.length, expected.length);
  actual.forEach((v, i) => assert(Number.isFinite(v) && Number.isFinite(expected[i]) &&
    Math.abs(v - expected[i]) < tolerance, `${actual} vs ${expected}`));
}

function compareJobs(a, b) {
  const ids = m => m.parts.map(p => [p.id, p.reference, p.print]);
  const rows = m => m.instances.map(i => [i.id, i.name, i.part]);
  assert.deepEqual(ids(a), ids(b));
  assert.deepEqual(rows(a), rows(b));
  a.parts.forEach((p, i) => near([p.volume_mm3], [b.parts[i].volume_mm3], .001));
  a.instances.forEach(({pose}, i) => {
    near(pose.translation, b.instances[i].pose.translation);
    near(pose.rotation, b.instances[i].pose.rotation);
  });
}

const report = {builds:[], invalid:[], refused:[], readers:[], steps:{}, stocks:{}};
const {page, browser, errors} = await session({noGpu:true});
const server = await serve(DIST);
let revision = 0, request = 0;
const call = (kind, fields = {}) => page.evaluate(ticket => window.send(ticket),
  {protocol:1, epoch:1, request:++request, revision, kind, ...fields});

async function build(name, source) {
  ++revision;
  const r = await call('build', {design:source});
  assert.equal(r.kind, 'preview', `${name}: ${r.message ?? JSON.stringify(r.diagnostics)}`);
  assert(r.length > 0);
  const m = JSON.parse(r.manifest);
  assert.equal(m.revision, revision);
  assert.equal(m.tessellation.quality, 'preview');
  assert.deepEqual(m.configuration, JSON.parse(source));
  report.builds.push({name, revision, sha256:digest(source), instances:m.instances, cache:m.cache});
  return m;
}

async function artifact(ext, part) {
  const r = await call('export', {ext, part});
  assert.equal(r.kind, 'artifact', r.message);
  assert.equal(r.ext, ext);
  assert.equal(r.part, part);
  const bytes = Buffer.from(r.payload, 'base64');
  assert(bytes.length > 0 && bytes.length === r.length);
  return bytes;
}

async function refuse(fields, reason) {
  const r = await call('export', fields);
  assert.equal(r.kind, 'error');
  assert.equal(r.length, undefined);
  assert.match(r.message, reason);
  report.refused.push({revision, ...fields, message:r.message});
}

// The worker drops the old job before modeling. Neither ticket may export after
// rejection. Replay the last accepted source verbatim to recover on this worker.
async function reject(name, source, code, path, accepted, prior) {
  assert.notEqual(source, accepted, name);
  assert.equal(prior.revision, revision);
  ++revision;
  const r = await call('build', {design:source});
  assert.equal(r.kind, 'modeling', name);
  assert.equal(r.length, undefined);
  assert.equal(r.manifest, undefined);
  const issue = r.diagnostics[0];
  assert.deepEqual([issue.code, issue.path, issue.warning], [code, path, false], name);
  report.invalid.push({name, revision, issue});
  for (const ticket of [revision, prior.revision])
    await refuse({ext:'step', revision:ticket}, /Invalid CAD request/);
  const recovered = await build(`recovered-${name}`, accepted);
  compareJobs(recovered, prior);
  assert.equal(recovered.cache.solid_builds, 0);
  assert.deepEqual(JSON.parse(await artifact('json')), prior.configuration);
  return recovered;
}

// Mutate only the version token, keeping the warmed recipe's numeric spelling.
async function wrongVersions(source, prior) {
  const seen = new Set();
  for (const [i, {component}] of prior.configuration.parameters.definitions.entries()) {
    if (seen.has(component.model)) continue;
    seen.add(component.model);
    const solid = component.model === 'solid-part';
    assert.equal(component.model_version, solid ? 2 : 1);
    for (const version of solid ? [1, 7] : [7]) {
      let index = -1;
      const bad = source.replace(/("component":\s*\{[^{}]*?"model_version":\s*)\d+\b/g,
        (token, prefix) => ++index === i ? prefix + version : token);
      const expected = structuredClone(prior.configuration);
      expected.parameters.definitions[i].component.model_version = version;
      assert.deepEqual(JSON.parse(bad), expected);
      const name = version === 1 ? 'solid-part-legacy' : `${component.model}-version`;
      prior = await reject(name, bad, 'model.version',
        `/definitions/${i}/component/model_version`, source, prior);
    }
  }
  return prior;
}

async function stock(planName, restricted = false) {
  const s = JSON.parse(await artifact('stock'));
  report.stocks[revision] = s;
  assert.equal(s.coupon, false);
  assert(s.parts.length && s.parts.every(p => p.restricted === restricted));
  if (planName) {
    const {plan} = json(frozen(`${planName}/project.cadproject.json`)).documents[0];
    assert.equal(s.source, plan.source, planName);
    const keys = rows => rows.map(p => [p.occurrence, p.definition, p.geometry]);
    assert.deepEqual(keys(s.parts), keys(plan.copies), planName);
  }
  return s;
}

function compareSolids(actual, expected) {
  assert.equal(actual.length, expected.length);
  actual.forEach(({bounds, volume_mm3, faces}, i) => {
    assert.equal(faces, expected[i].faces);
    near(bounds.flat(), expected[i].bounds.flat(), 1e-5);
    near([volume_mm3], [expected[i].volume_mm3], .001);
  });
}

// Read the actual world-space STEP back into the CLI, including repeated parts.
async function step(name, m, native) {
  const file = `${name}.step`;
  save(file, await artifact('step'));
  const inspect = path => cli('inspect', path).measurements;
  const actual = inspect(out(file));
  const printed = m.instances.filter(i => !m.parts[i.part].reference);
  assert.equal(actual.length, printed.length);
  compareSolids(actual, inspect(native));
  actual.forEach((s, i) => near([s.volume_mm3], [m.parts[printed[i].part].volume_mm3], .001));
  report.steps[name] = actual;
}

async function pair(name, path) {
  const native = cli('generate', path, '--format', 'step', '--out', out(`${name}-cli`));
  const m = await build(name, read(path));
  compareJobs(m, native);
  await step(name, m, out(`${name}-cli/assembly.step`));
  return m;
}

async function bundle(name, reader, ...args) {
  const file = `${name}.zip`;
  save(file, await artifact('zip'));
  const result = run(PYTHON, '-B', `scripts/${reader}.py`, ...args, out(file));
  save(`${name}-reader.json`, result);
  if (name === 'reference') assert.deepEqual(JSON.parse(result).sample.excluded, ['fixture']);
  else assert.equal(JSON.parse(result).parity, 'pass');
  report.readers.push(name);
}

async function assemblies() {
  const attached = read(example('attached'));
  const mount = await build('mount', read(example('mount')));
  compareJobs(mount, json(frozen('mount/manifest.json')));
  await bundle('mount', 'verify1', '--require-lib3mf', frozen('mount/bundle.zip'));
  let m = await build('attached', attached);
  compareJobs(m, mount);
  assert.equal(m.cache.solid_builds, 0);
  await bundle('attached', 'verify3', 'attached', example('attached'), frozen('attached'));
  m = await wrongVersions(attached, m);
  const component = '/definitions/0/component';
  for (const [name, source, code, path] of [
    ['format', attached.replace(/("component":\s*\{\s*"format_version": )1/, (_, prefix) => prefix+'2'),
      'format.version', `${component}/format_version`],
    ['unknown', attached.replace('"model": "plate"', '"model": "unknown"'), 'assembly.component', `${component}/model`],
    ['recursive', attached.replace('"model": "plate"', '"model": "assembly"'), 'assembly.component', `${component}/model`],
    ['missing', read(frozen('missing.json')), 'assembly.anchor', '/instances/1/attachment/parent_anchor'],
    ['child', attached.replace('bottom_center', 'absent'), 'assembly.anchor', '/instances/1/attachment/child_anchor'],
    ['self', attached.replace('"parent": "base"', '"parent": "spacer-left"'), 'assembly.self', '/instances/1/attachment/parent'],
  ]) m = await reject(name, source, code, path, attached, m);
  const path = example('chain');
  const native = cli('generate', path, '--format', 'zip,stl', '--out', out('chain-cli'));
  const chain = await build('chain', read(path));
  compareJobs(chain, native);
  near(chain.instances[3].pose.translation, [18,-4,6]);
  await bundle('chain', 'verify3', 'chain', path, out('chain-cli'));
  const cycle = read(path).replace('"parent": "base"', '"parent": "upper"').replace('left_hole', 'top_center');
  await reject('cycle', cycle, 'assembly.cycle', '/instances/2/attachment/parent', read(path), chain);
}

async function reference() {
  const source = read(example('reference'));
  let m = await build('reference', source);
  compareJobs(m, json(frozen('reference/manifest.json')));
  for (const ext of ['step','glb','3mf','stl','zip'])
    await refuse({ext, part:'fixture'}, /^reference part cannot be exported: fixture$/);
  await refuse({ext:'step', revision:revision - 1}, /Invalid CAD request/);
  assert.deepEqual(JSON.parse(await artifact('json')), m.configuration);
  await stock('washer');
  await step('reference', m, frozen('reference/assembly.step'));
  await bundle('reference', 'verify_reference3');
  for (const ext of ['3mf','stl'])
    assert((await artifact(ext)).equals(await artifact(ext, 'washer')), `${ext} includes reference`);
  const glb = await artifact('glb');
  const positions = JSON.parse(glb.toString('utf8', 20, 20 + glb.readUInt32LE(12))).accessors[0];
  near([positions.min[0]*1000, positions.max[0]*1000], [6,18], .025);
  const base = '/definitions/0/component';
  const {sha256, step:text} = m.configuration.parameters.definitions[0].component.parameters;
  m = await wrongVersions(source, m);
  for (const [name, bad, code, path] of [
    ['unmarked', source.replace('"reference": true', '"reference": false'), 'assembly.reference', '/definitions/0/reference'],
    ['digest', source.replace(sha256, '0'.repeat(64)), 'reference.digest', `${base}/parameters/sha256`],
  ]) m = await reject(name, bad, code, path, source, m);
  const moved = await build('manual-frame', source.replace(/("translation":\s*\[\s*)4\.0,/, (_, prefix) => prefix+'5.0,'));
  assert.equal(moved.cache.solid_builds, 0);
  near(moved.instances[1].pose.translation, [12,25,15]);
  const updated = source.replace(JSON.stringify(text), JSON.stringify(text+'\n')).replace(sha256, digest(text+'\n'));
  const changed = await build('new-step-bytes', updated);
  assert.equal(changed.cache.solid_builds, 1);
  compareJobs(changed, m);
}

async function snapshots() {
  const source = read(frozen('shared.json'));
  let shared = await pair('shared', frozen('shared.json'));
  await stock('pair');
  assert.deepEqual(shared.instances.map(i => i.part), [0,0]);
  shared = await wrongVersions(source, shared);
  const base = '/definitions/0/component';
  const malformed = JSON.parse(source);
  const def = malformed.parameters.definitions[0];
  const c = def.component;
  def.component = [c.format_version, c.model, c.model_version, c.parameters];
  shared = await reject('positional', JSON.stringify(malformed), 'value.required', `${base}/format_version`, source, shared);
  def.component = c;
  c.parameters.history[4].op.difference.target = ['blank','solid'];
  shared = await reject('port', JSON.stringify(malformed), 'doc.encoding',
    `${base}/parameters/history/4/op/difference/target`, source, shared);
  const fork = await pair('fork', frozen('fork/design.json'));
  assert.deepEqual(fork.instances.map(i => i.part), [0,1]);
  assert.equal(fork.cache.solid_builds, 0);
  const changed = await pair('changed', frozen('changed/design.json'));
  assert.equal(changed.cache.solid_builds, 1);
  assert.deepEqual(changed.instances, fork.instances);
  assert.deepEqual(changed.parts[0], shared.parts[0]);
  assert.notEqual(changed.parts[0].volume_mm3, changed.parts[1].volume_mm3);
  await stock('different');
  for (const [i,name] of ['body','other'].entries()) {
    const extracted = await pair(name, frozen(`${name}/design.json`));
    assert.deepEqual(extracted.configuration, changed.configuration.parameters.definitions[i].component);
    near([extracted.parts[0].volume_mm3], [changed.parts[i].volume_mm3], .001);
  }
}

async function layout(name, plan, restricted) {
  const path = example(name);
  // Use the CLI materialization for Gridfinity and the frozen input for the
  // rack. Raw JSON numbers (0.0 vs 0) affect source and geometry digests.
  const raw = run(CAD, '--json', 'materialize', path);
  const file = `${name}-fork.json`;
  save(file, raw);
  if (restricted) assert.deepEqual(JSON.parse(raw), json(example('subrack-fork')));
  const original = await pair(name, path);
  const before = await stock(plan, restricted);
  const forkPath = restricted ? example('subrack-fork') : out(file);
  const fork = await pair(`${name}-fork`, forkPath);
  compareJobs(fork, original);
  compareSolids(report.steps[`${name}-fork`], report.steps[name]);
  assert.equal(fork.cache.solid_builds, 0);
  assert.equal(fork.cache.mesh_hits, fork.parts.length);
  const after = await stock(restricted ? 'rack-fork' : null, restricted);
  assert.notEqual(after.source, before.source);
  assert.deepEqual(after.parts, before.parts);
  await refuse({ext:'prototype'}, /^No approved prototype plate for this job$/);
  const recovered = await wrongVersions(read(forkPath), fork);
  if (restricted) {
    await refuse({ext:'step', part:'bearing'}, /^reference part cannot be exported: bearing$/);
    await reject('unmarked-study', read(frozen('unmarked.json')), 'assembly.reference',
      '/definitions/1/reference', read(forkPath), recovered);
  }
}

try {
  await page.route(server.root+'/', route => route.fulfill({contentType:'text/html', body:'<!doctype html>'}));
  await page.goto(server.root+'/');
  await page.evaluate(() => {
    const worker = new Worker('/customizer/engine-worker.js', {type:'module'});
    window.send = async ticket => {
      let timer;
      const data = await new Promise((resolve, reject) => {
        timer = setTimeout(() => reject(Error('worker timeout')), 30000);
        worker.onerror = e => reject(Error(e.message));
        worker.onmessageerror = () => reject(Error('invalid worker reply'));
        worker.onmessage = e => resolve(e.data);
        worker.postMessage(ticket);
      }).finally(() => clearTimeout(timer));
      if (data.trap || ['epoch','revision','request'].some(k => ticket[k] !== data[k]))
        throw Error(data.trap || 'wrong worker ticket');
      const meta = JSON.parse(data.meta);
      if (meta.protocol !== ticket.protocol) throw Error('wrong protocol');
      const {bytes} = data;
      if (bytes !== undefined && !(bytes instanceof Uint8Array)) throw Error('invalid worker bytes');
      return {...meta, length:bytes?.length, payload:meta.kind === 'artifact' ? bytes.toBase64() : undefined};
    };
  });
  assert.equal((await call('start')).kind, 'ready');
  await assemblies();
  await reference();
  await snapshots();
  await layout('gridfinity-layout', 'small', false);
  await layout('subrack', 'rack', true);
  assert.deepEqual(errors, []);
  report.passed = true;
  console.log(`${report.builds.length} previews, ${report.invalid.length} rejected builds with recovery, `+
    `${report.refused.length} refused exports, ${report.readers.length} bundle readers, `+
    `${Object.keys(report.steps).length} STEP comparisons passed`);
} catch (error) {
  report.failure = error.stack;
  throw error;
} finally {
  server.close();
  await browser.close();
  save('worker.json', JSON.stringify({...report, errors}, null, 2)+'\n');
}
