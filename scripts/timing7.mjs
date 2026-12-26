// Matched local release only. Protocol and review thresholds: receipts/M7.0.md.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {constants, lstatSync, readFileSync, readdirSync} from 'node:fs';
import {dirname, resolve} from 'node:path';
import {diagnostics, serve, session} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dist = resolve(process.env.DIST || 'dist');
const sha256 = {};
const sizes = new Map();
function checkDirectory(path) {
  const parent = dirname(path);
  if (parent !== path) checkDirectory(parent);
  assert(lstatSync(path).isDirectory(), `Expected a directory without symlinks: ${path}`);
}
function hashTree(dir) {
  const path = `${dist}/${dir}`;
  for (const entry of readdirSync(path, {withFileTypes:true})) {
    const file = `${dir}/${entry.name}`;
    if (entry.isDirectory()) {
      hashTree(file);
      continue;
    }
    assert(entry.isFile(), `Expected a regular file without symlinks: ${file}`);
    const data = readFileSync(`${dist}/${file}`, {flag:constants.O_RDONLY | constants.O_NOFOLLOW});
    sha256[file] = createHash('sha256').update(data).digest('hex');
    sizes.set(file, data.length);
  }
}
for (const dir of ['customizer', 'cad-studio', 'cad']) {
  checkDirectory(`${dist}/${dir}`);
  hashTree(dir);
}
const customizer = sizes.get('customizer/customizer_bg.wasm');
const studio = sizes.get('cad-studio/cad-studio_bg.wasm');
const worker = sizes.get('cad/cad_worker_bg.wasm');
assert(customizer && studio && worker, 'Missing release WASM files');

const server = await serve(dist);
const {page, browser, errors} = await session({noGpu:true});
try {
  await page.addInitScript(observe);
  await page.addInitScript(() => {
    document.addEventListener('input', () => probe.edit = performance.now(), true);
    document.addEventListener('click', event => {
      if (event.target.closest('#prepare')) probe.prepare = performance.now();
    }, true);
  });
  await page.goto(`${server.root}/customizer/?model=washer&debug`);
  const ready = bore => page.waitForFunction(value => {
    const engine = probe.engine();
    return engine?.can_export && engine.manifest.configuration.parameters.bore === value &&
      probe.frames()[0]?.revision === engine.accepted;
  }, bore);
  await ready(5.4);
  const display = await diagnostics(page);
  const field = page.getByLabel('Bore (mm)', {exact:true});
  const samples = [];
  for (let i=0; i<12; ++i) {
    const bore = i%2 ? 6.4 : 6.6;
    await page.evaluate(() => { probe.traffic.length = 0; probe.edit = probe.prepare = null; });
    await field.fill(String(bore));
    await field.press('Tab');
    await ready(bore);
    const sample = await page.evaluate(() => {
      const build = probe.traffic.find(t => t.kind === 'build' && t.revision === probe.engine().accepted);
      if (!build || !probe.edit) throw Error('Missing matching edit and worker dispatch');
      return {dispatch:build.at-probe.edit, preview:probe.frames()[0].submitted-probe.edit};
    });
    await page.click('#prepare');
    const bed = await page.waitForFunction(() =>
      probe.prepare && document.querySelector('#bed')?.getBoundingClientRect().width > 0 &&
      performance.now()-probe.prepare);
    sample.prepare = await bed.jsonValue();
    assert(sample.preview >= sample.dispatch && sample.dispatch >= 0 && sample.prepare > 0);
    await page.getByRole('button',{name:'← Design',exact:true}).click();
    await ready(bore);
    if (i) samples.push(sample);
  }
  assert.deepEqual(errors, []);
  const medianMs = Object.fromEntries(Object.keys(samples[0]).map(key =>
    [key,samples.map(s => s[key]).sort((a,b) => a-b)[5]]));
  console.log(JSON.stringify({browser:browser.version(), display,
    customizer, 'cad-studio':studio, worker, sha256, medianMs, samples}, null, 2));
} finally {
  await browser.close();
  server.close();
}
