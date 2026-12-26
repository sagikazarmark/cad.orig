// Separate from the kernel-free demo: exercise accepted worker previews.
import assert from 'node:assert/strict';
import {mkdir, writeFile} from 'node:fs/promises';
import {serve, session} from './browser05.mjs';

const dir = process.env.RESULTS;
assert(dir, 'Set RESULTS to a fresh directory');
await mkdir(dir);
const server = await serve(process.env.DIST || 'dist');
const {page, browser, errors} = await session({noGpu:true, replaceDesign:true});
const report = {browser:browser.version(), errors};
const input = name => page.locator(`.parameter-form input[name="/${name}"]`);
async function preview(after = 0) {
  const ready = await page.waitForFunction(after => {
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || 'null');
    const view = JSON.parse(document.querySelector('section[data-frame]')?.dataset.frame || 'null');
    return e?.can_export && e.accepted > after && e.revision === e.accepted &&
      view?.revision === e.accepted && e.manifest;
  }, after);
  return ready.jsonValue();
}

try {
  await page.goto(server.root+'/customizer/?debug&model=washer');
  const before = await preview();
  await input('bore').fill('11');
  await page.locator('[data-path="/bore"] [data-finding="washer.wall"]').waitFor();
  await page.locator('#export:disabled').waitFor();
  await input('bore').fill('7');
  const washer = await preview(before.revision);
  assert.equal(washer.configuration.parameters.bore, 7);
  assert(washer.parts[0].volume_mm3 < before.parts[0].volume_mm3);
  report.washer = [before,washer].map(m => ({
    revision:m.revision, bore:m.configuration.parameters.bore, volume:m.parts[0].volume_mm3
  }));
  await page.goto(server.root+'/customizer/?debug&model=assembly');
  const initial = await preview();
  await page.setInputFiles('#import','examples/mount.json');
  const opened = await preview(initial.revision);
  await page.locator('[data-instance="spacer-left"]').click();
  await page.getByText('Parameter changes affect all 2 copies.').waitFor();
  await input('thickness').fill('3');
  const edited = await preview(opened.revision);
  const {definitions,instances} = edited.configuration.parameters;
  const shared = definitions.find(d => d.id === 'spacer');
  assert.equal(shared.component.parameters.thickness,3);
  const copies = instances.filter(i => i.definition === shared.id).map(i => i.id);
  assert.deepEqual(copies, ['spacer-left','spacer-right']);
  await page.locator('[data-instance="spacer-right"]').click();
  assert.equal(Number(await input('thickness').inputValue()),3);
  report.assembly = {revision:edited.revision, copies, component:shared.component};
  assert.deepEqual(errors,[]);
  report.pass = true;
  console.log('model-forms-m1 applications PASS',report);
} catch (error) {
  report.failure = String(error);
  console.error(errors, await page.locator('body').innerText());
  throw error;
} finally {
  await writeFile(`${dir}/previews.json`,JSON.stringify(report,null,2)+'\n');
  await browser.close();
  server.close();
}
