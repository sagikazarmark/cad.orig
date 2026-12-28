// DIST=dist node scripts/slots7.mjs FRESH_DIR
// Disposable Customizer sessions, current designs, no project or editing flags.
import assert from 'node:assert/strict';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';

const dir = process.argv[2];
assert(dir, 'Usage: DIST=dist node scripts/slots7.mjs FRESH_DIR');
mkdirSync(dir);
const server = await serve(process.env.DIST || 'dist');
const url = server.root + '/customizer/?model=washer';
const report = {url, cases:[]};
const washer = bore => ({format_version:1, model:'washer', model_version:1,
  parameters:{outside_diameter:12, bore, thickness:2}});
const bin = height => ({format_version:1, model:'gridfinity-bin', model_version:1,
  parameters:{profile:'PS1', width:1, depth:1, height, wall:1.2, floor:2.25, lip:true, columns:1, rows:1}});
const grid = 'gridfinity-layout', rack = 'modular-subrack';
const discard = 'Discard the unfinished input?', replace = 'Replace this generator';
const button = (p, name) => p.getByRole('button', {name, exact:true});
const load = (p, design, name = 'synthetic.json') => p.setInputFiles('#import', {
  name, mimeType:'application/json', buffer:Buffer.from(JSON.stringify(design)),
});
const settle = p => p.evaluate(() => new Promise(resolve =>
  requestAnimationFrame(() => requestAnimationFrame(resolve))));

async function ready(p, model) {
  await settle(p);
  await p.waitForFunction(id => document.querySelector('#model')?.value === id &&
    document.querySelector('#export:enabled'), model);
  await p.locator('.stage canvas').waitFor();
  assert.equal(await p.inputValue('#model'), model);
  assert.equal(await p.locator('#new-part, main.modeling').count(), 0);
  assert(await p.isEnabled('#create'));
  assert.equal(await p.textContent('#save-status'), 'Session only');
  for (const id of ['save','bundle','prepare']) assert(await p.isEnabled('#'+id), id);
  const status = await p.textContent('footer output');
  assert.match(status, /^Ready · build \d+$/);
  return status;
}

async function pending(p, model) {
  await p.locator('#export:disabled').waitFor();
  assert.equal(await p.inputValue('#model'), model);
  assert.equal(await p.textContent('#save-status'), 'Draft pending · Session only');
  for (const id of ['save','bundle','prepare']) assert(await p.isDisabled('#'+id), id);
}

async function history(p, undo, redo) {
  await settle(p);
  assert.equal(await button(p, 'Undo').isEnabled(), undo > 0);
  assert.equal(await button(p, 'Redo').isEnabled(), redo > 0);
  const layout = p.locator('#grid-editor, #rack');
  if (await layout.count()) {
    assert.deepEqual(await layout.evaluate(el => [+el.dataset.undo, +el.dataset.redo]), [undo,redo]);
  }
}

let browser;
async function check(name, run) {
  const p = await browser.newPage({viewport:{width:1440, height:960}});
  const row = {name, dialogs:[], downloads:[], errors:[]};
  report.cases.push(row);
  p.setDefaultTimeout(30000);
  p.on('pageerror', e => row.errors.push(String(e)));
  p.on('console', m => { if (m.type() === 'error') row.errors.push(m.text()); });
  p.on('response', r => { if (r.status() >= 400) row.errors.push(`${r.status()} ${r.url()}`); });
  p.on('requestfailed', r => row.errors.push(`${r.failure()?.errorText} ${r.url()}`));
  const answers = [];
  p.on('dialog', d => {
    const [prefix, accept] = answers.shift() || [];
    const expected = d.type() === 'confirm' && prefix && d.message().startsWith(prefix);
    if (!expected) row.errors.push(`Unexpected ${d.type()}: ${d.message()}`);
    row.dialogs.push({message:d.message(), accepted:!!(expected && accept)});
    return expected && accept ? d.accept() : d.dismiss();
  });
  async function confirm(action, ...choices) {
    answers.push(...choices);
    const last = choices.at(-1)[0];
    await Promise.all([p.waitForEvent('dialog', d => d.message().startsWith(last)), action()]);
    await settle(p);
    assert.deepEqual(answers, []);
    assert.deepEqual(row.errors, []);
  }
  async function save(label, model, expected, id = 'save') {
    const status = await ready(p, model);
    const [dl] = await Promise.all([p.waitForEvent('download'), p.click('#'+id)]);
    const file = `${name}-${label}.json`;
    await dl.saveAs(join(dir, file));
    assert.equal(await dl.failure(), null);
    const design = JSON.parse(readFileSync(join(dir, file), 'utf8'));
    row.downloads.push({file, status, filename:dl.suggestedFilename()});
    assert.equal(design.model, id === 'source' ? expected.model : model);
    const title = await p.locator('#model option:checked').innerText();
    const stem = id === 'save' && ['held','synthetic'].includes(title) ? title : design.model;
    assert.equal(dl.suggestedFilename(),stem+'.json');
    if (expected) assert.deepEqual(design, expected, file);
    return design;
  }
  try {
    await p.addInitScript(() => Object.defineProperty(navigator, 'gpu', {value:undefined}));
    await p.goto(url);
    await ready(p, 'washer');
    assert.equal(p.workers().length, 1);
    const [primary] = p.workers();
    row.worker = primary.url();
    assert.equal(row.worker, new URL('engine-worker.js', url).href);
    await run(p, save, confirm);
    assert.equal(p.workers().length, 1);
    assert.equal(p.workers()[0], primary);
    assert.equal(p.url(), url);
    assert.deepEqual(await p.locator('[role=alert]').allTextContents(), []);
    assert.deepEqual(row.errors, []);
    console.log('PASS', name);
  } catch (e) {
    row.failure = e.stack;
    row.status = await p.locator('#save-status, footer output, [role=alert]').allTextContents().catch(() => []);
    console.error('FAIL', name, row.status, row.errors, e);
  } finally {
    await p.close();
  }
}

async function slots(p, save, confirm) {
  const bore = p.getByLabel('Bore (mm)', {exact:true});
  const source = washer(6.6), destination = bin(4);
  await bore.fill('6.6');
  await bore.press('Tab');
  await save('edited', 'washer', source);
  await load(p, destination);
  await p.getByText('Previous design kept in this tab', {exact:true}).waitFor();
  await save('imported', destination.model, destination);
  await p.selectOption('#model', 'washer');
  await p.getByText('Reopened from this tab', {exact:true}).waitFor();
  await save('resumed', 'washer', source);

  await load(p, {...destination, model_version:99});
  await p.locator('.workspace-error [role=alert]').filter({hasText:'/model_version: Gridfinity bin requires version 1'}).waitFor();
  await save('rejected', 'washer', source);
  await bore.fill('11');
  async function stillEditing() {
    await pending(p, 'washer');
    assert.equal(await bore.inputValue(), '11');
  }
  await stillEditing();
  const resume = () => p.selectOption('#model', destination.model);
  const overwrite = () => load(p, bin(5));
  await confirm(resume, [discard,false]);
  await stillEditing();
  await confirm(overwrite, [discard,false]);
  await stillEditing();
  // Agreeing to discard is provisional: declining replacement keeps even the draft.
  await confirm(overwrite, [discard,true], [replace,false]);
  await stillEditing();
  await confirm(resume, [discard,true]);
  await save('destination', destination.model, destination);
  await confirm(() => load(p, washer(7)), [replace,false]);
  await save('canceled', destination.model, destination);
  await p.selectOption('#model', 'washer');
  await save('last-valid', 'washer', source);
  await p.click('#create');
  await confirm(() => p.click('#create-gridfinity-bin'), [replace,false]);
  await save('create-canceled', 'washer', source);
  await resume();
  await save('still-imported', destination.model, destination);
  await confirm(overwrite, [replace,false]);
  await save('same-slot', destination.model, destination);
  await confirm(overwrite, [replace,true]);
  await save('replaced', destination.model, bin(5));
  await p.selectOption('#model', 'washer');
  await save('origin', 'washer', source);
}

// Hold only the completion of a real File.arrayBuffer() call. The same bytes must open
// normally when chosen again after cancellation.
async function late(p, save, model) {
  await p.selectOption('#model', model);
  await ready(p, model);
  if (model === grid) {
    await p.click('#cell-0-1');
    await button(p, 'Remove').click();
  } else await p.click('[data-bay=b]');
  const original = await save('before', model);
  const status = await ready(p, model);
  await p.evaluate(() => {
    const read = File.prototype.arrayBuffer;
    File.prototype.arrayBuffer = async function() {
      const value = await read.call(this);
      if (this.name === 'held.json') {
        delete File.prototype.arrayBuffer;
        await new Promise(resolve => { window.releaseRead = resolve; });
      }
      return value;
    };
  });
  const open = () => load(p, washer(7), 'held.json');
  await open();
  await p.waitForFunction(() => !!window.releaseRead);
  try {
    if (model === grid) {
      await p.hover('#cell-1-1');
      await p.mouse.down();
      // Chromium needs a second move over the drop target to fire dragover.
      await p.hover('#cell-0-1');
      await p.hover('#cell-0-1');
      await p.getByText('Move d to (0,1)', {exact:true}).waitFor();
    } else {
      await p.fill('#bay-slot', '6');
      await p.locator('#rack-apply:enabled').waitFor();
    }
    await pending(p, model);
    await p.evaluate(() => window.releaseRead());
    await settle(p);
    await pending(p, model);
    if (model === grid) assert(await p.getByText('Move d to (0,1)', {exact:true}).isVisible());
    else assert.equal(await p.inputValue('#bay-slot'), '6');
    await p.keyboard.press('Escape');
  } finally {
    if (model === grid) await p.mouse.up();
  }
  assert.equal(await ready(p, model), status);
  await history(p, model === grid ? 1 : 0, 0);
  await save('escaped', model, original);
  await open();
  await save('retry', 'washer', washer(7));
}

async function layout(p, save, model) {
  const isGrid = model === grid;
  const focus = isGrid ? '#cell-0-1' : '[data-bay=b]';
  await p.selectOption('#model', model);
  await ready(p, model);
  await history(p, 0, 0);
  await p.click(focus);
  if (isGrid) {
    await p.keyboard.press('ArrowRight');
    const overlap = p.getByText(/Overlap with/);
    await overlap.waitFor();
    await p.keyboard.press('Escape');
    await overlap.waitFor({state:'hidden'});
    await history(p, 0, 0);
    await button(p, 'Remove').click();
  }
  const before = await save('before', model);
  const edited = structuredClone(before);
  if (isGrid) {
    const d = edited.parameters.bins.find(b => b.id === 'd');
    assert.deepEqual([d.x,d.y], [1,1]);
    d.x = 0;
    await p.click('#cell-1-1');
    await p.keyboard.press('ArrowLeft');
  } else {
    const b = edited.parameters.bays.find(b => b.id === 'b');
    assert.equal(b.slot, 5);
    b.slot++;
    await button(p, '+5 mm').click();
  }
  const depth = isGrid ? 2 : 1;
  await save('edited', model, edited);
  await history(p, depth, 0);
  await p.locator(focus).press('Control+z');
  await history(p, depth-1, 1);
  await save('undo', model, before);
  await p.locator(focus).press('Control+Shift+z');
  await history(p, depth, 0);
  await save('redo', model, edited);
  if (!isGrid) {
    const status = await ready(p, model);
    const slot = p.locator('#bay-slot');
    await slot.press('Control+a');
    await p.keyboard.type('7');
    await pending(p, model);
    await slot.press('Control+z');
    assert.equal(await slot.inputValue(), '6', 'Native field undo');
    await slot.fill('5.');
    await p.locator('#rack [role=alert]').waitFor();
    await pending(p, model);
    await slot.press('Escape');
    assert.equal(await ready(p, model), status);
    assert.equal(await slot.inputValue(), '6');
    await history(p, depth, 0);
    await save('escaped', model, edited);
  }

  await button(p, 'Open as editable assembly').click();
  const fork = await save('fork', 'assembly');
  assert.equal(fork.model_version, 2);
  const moved = fork.parameters.instances.find(i => i.id === (isGrid ? 'd' : 'b-guide'));
  // Attachment offsets: centre of cell (0,1), or bay b at slot 6 (5 mm pitch).
  assert.deepEqual(moved.translation, isGrid ? [21,63,0] : [30,0,0]);
  const status = await ready(p, 'assembly');
  assert.equal(await p.locator('#grid-editor, #rack').count(), 0);
  await history(p, 0, 0);
  for (const key of ['Control+z','Control+Shift+z','r','ArrowRight','Escape']) {
    await p.locator('#fit').press(key);
    assert.equal(await ready(p, 'assembly'), status, key);
  }
  await button(p, 'Attach').click();
  await pending(p, 'assembly');
  await button(p.locator('form[aria-label=Attachment]'), 'Cancel').press('Escape');
  await history(p, 0, 0);
  assert.equal(await ready(p, 'assembly'), status);
  await save('independent', 'assembly', fork);
  await save('source', 'assembly', edited, 'source');
  await button(p, isGrid ? 'Return to layout' : 'Return to subrack').click();
  await save('returned', model, edited);
  await history(p, 0, 0);
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args});
  report.browser = browser.version();
  await check('slots', slots);
  for (const model of [grid, rack]) {
    await check('late-'+model, (p, save) => late(p, save, model));
    await check('history-'+model, (p, save) => layout(p, save, model));
  }
  assert.deepEqual(report.cases.filter(c => c.failure || c.errors.length).map(c => c.name), []);
} finally {
  await browser?.close();
  server.close();
  writeFileSync(join(dir, 'slots.json'), JSON.stringify(report, null, 2)+'\n', {flag:'wx'});
}
