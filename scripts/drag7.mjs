// Regression: a wider save status must not cancel an assembly drag.
// Uses disposable IndexedDB and real pointer events, including resize cancellation.
import assert from 'node:assert/strict';
import {serve, session} from './browser05.mjs';
import {hit, observe} from './gestures3.mjs';

const server = await serve(process.env.DIST || 'dist');
const {page, browser, errors} = await session({noGpu:true});
const button = name => page.getByRole('button', {name, exact:true});
const status = text => page.waitForFunction(expected =>
  document.querySelector('#save-status')?.textContent === expected, text);

async function closeProjects() {
  await page.click('#close-projects');
  await page.waitForFunction(() => document.activeElement?.id === 'projects');
}

async function cancelDrag(width, expected) {
  await page.setViewportSize({width, height:960});
  await page.evaluate(() => probe.settle());
  const box = await page.evaluate(hit, 'tx');
  const revision = await page.evaluate(() => {
    probe.traffic.length = 0;
    return probe.engine().revision;
  });
  await page.mouse.move(box.x, box.y);
  await page.mouse.down();
  await page.mouse.move(box.x+10, box.y);
  const held = await page.evaluate(async () => {
    await probe.settle();
    const canvas = probe.views()[0].querySelector('canvas').getBoundingClientRect();
    const label = document.querySelector('#save-status');
    return {
      bounds:[canvas.left, canvas.top, canvas.width, canvas.height],
      captured:probe.owner?.hasPointerCapture(probe.trace.id),
      trial:probe.trial()?.dataset.trial, canExport:probe.engine().can_export,
      text:label.innerText, overflow:document.documentElement.scrollWidth > innerWidth ||
        label.scrollHeight > label.clientHeight || label.scrollWidth > label.clientWidth,
    };
  });
  console.log(width, expected, held);
  assert.deepEqual(held.bounds, [box.left, box.top, box.width, box.height]);
  assert.equal(held.captured, true);
  assert.equal(held.trial, 'true');
  assert.equal(held.canExport, false);
  assert.equal(held.overflow, false);
  assert.equal(held.text, `Invalid or unfinished draft · ${expected}`);
  if (width === 1440) await page.setViewportSize({width:1400, height:800});
  else await page.keyboard.press('Escape');
  await page.waitForFunction(() => !probe.trial() && probe.engine()?.can_export);
  assert.equal(await page.evaluate(() => probe.owner.hasPointerCapture(probe.trace.id)), false);
  await page.mouse.up();
  await status(expected);
  assert.deepEqual(await page.evaluate(async () => {
    await probe.settle();
    return [probe.engine().revision, probe.traffic, probe.violations];
  }), [revision, [], []]);
}

try {
  await page.addInitScript(observe);
  const names = ['Rack experiments with a long project name', 'A long document label', 'Renamed'];
  page.on('dialog', d => d.accept(d.type() === 'prompt' ? names.shift() : undefined));
  await page.goto(`${server.root}/customizer/?model=assembly&debug`);
  await page.waitForFunction(() => probe.engine()?.can_export);
  await page.setInputFiles('#import', 'examples/attached.json');
  await page.waitForFunction(() => probe.engine()?.can_export &&
    probe.engine().manifest.configuration.parameters.instances[1].attachment);
  await page.click('#projects');
  await button('New local project').click();
  await status('Saved locally');
  await closeProjects();
  await page.click('#handles');
  await page.locator('[data-handle=tx]').first().waitFor();
  for (const width of [1440, 1351, 1350, 1051, 1050, 741, 740, 360, 320]) {
    await cancelDrag(width, 'Saved locally');
  }
  await page.setViewportSize({width:1440, height:960});
  await page.evaluate(() => {
    IDBObjectStore.prototype.put = () => { throw new DOMException('test', 'QuotaExceededError'); };
  });
  await page.click('#projects');
  await button('Rename document').click();
  await status('Quota exceeded · unsaved');
  await closeProjects();
  for (const width of [1440, 1050, 320]) await cancelDrag(width, 'Quota exceeded · unsaved');
  assert.deepEqual(errors, []);
} finally {
  await browser.close();
  server.close();
}
