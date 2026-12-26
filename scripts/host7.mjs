// Standalone Prepare: compare the serialized (Plan, plate) requests at the host boundary.
import assert from 'node:assert/strict';
import {mkdir, writeFile} from 'node:fs/promises';
import {join} from 'node:path';
import {chromium} from 'playwright';
import {serve, args} from './browser05.mjs';

const [dist, results] = process.argv.slice(2);
assert(dist && results, 'Usage: node scripts/host7.mjs HOST_DIST RESULTS_DIR');
await mkdir(results, {recursive:true});
const server = await serve(dist, {'Content-Security-Policy':"worker-src 'none'; connect-src 'self'"});
let browser;
try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args, headless:process.env.HEADED !== '1'});
  const context = await browser.newContext({viewport:{width:1440,height:960}, serviceWorkers:'block'});
  const p = await context.newPage();
  p.setDefaultTimeout(15000);
  const errors = [], assets = [], dialogs = [];
  let boot = true;
  p.on('pageerror', e => errors.push(e.message));
  p.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
  p.on('worker', w => errors.push(`Worker: ${w.url()}`));
  p.on('websocket', w => errors.push(`WebSocket: ${w.url()}`));
  p.on('dialog', d => {
    dialogs.push([d.type(), d.message()]);
    return d.accept();
  });
  await context.route('**/*', route => {
    const url = new URL(route.request().url());
    if (boot && url.origin === server.root &&
        /^\/(?:app\.css|host\.js|host_bg\.wasm|snippets\/.+\.js)?$/.test(url.pathname)) {
      assets.push(url.pathname);
      return route.continue();
    }
    errors.push(`Unexpected request: ${url}`);
    return route.abort();
  });
  await p.goto(server.root + '/');
  await p.locator('#bed').waitFor();
  boot = false;
  await context.setOffline(true);

  const button = name => p.locator('#workspace').getByRole('button', {name, exact:true});
  const rows = p.locator('.prep-row');
  const warns = () => p.evaluate(() => !window.dispatchEvent(new Event('beforeunload',{cancelable:true})));
  const first = 'pad / left', second = 'pad / right', odd = '右 <em>R&"2"</em> ../odd.3mf';
  const heading = label => p.getByRole('heading', {name:label, exact:true}).waitFor();
  const labels = async names => {
    assert.deepEqual(await rows.locator('span:first-child').allTextContents(),
      names.map((name,i) => `#${i+1} · ${name}`));
  };
  const fresh = async names => {
    await heading(`Copy #1 · ${names[0]}`);
    await labels(names);
    assert.equal(await p.locator('.prep-copy').count(), 0);
    assert(await button('Undo').isDisabled());
    assert(await button('Redo').isDisabled());
    assert(await p.isDisabled('#export-plates'));
    assert.doesNotMatch(await p.textContent('.prepare-tools'), /Plan edited/);
    assert.equal(await warns(),false);
  };
  const readExports = async name => {
    const bytes = [];
    for (const [kind, plate] of [['plate',1], ['plates',null]]) {
      await p.click(`#export-${kind}`);
      const request = p.locator('#request').filter({hasText:new RegExp(`,${plate}\\]$`)});
      await request.waitFor({state:'attached'});
      const raw = await request.textContent();
      const [plan, only] = JSON.parse(raw);
      assert.equal(only, plate);
      assert.equal(plan.document, 'job');
      assert.equal(plan.revision, 7);
      assert(plan.copies.every(c => c.plate === 1 && c.definition === 'pad' && c.geometry === 'c'.repeat(64)));
      bytes.push(Buffer.from(raw));
      await writeFile(join(results, `host7-${name}-${kind}.json`), raw);
    }
    assert.deepEqual(JSON.parse(bytes[0])[0], JSON.parse(bytes[1])[0]);
    return bytes;
  };
  const arrange = async (name, right) => {
    await fresh([first, right]);
    await rows.nth(1).click();
    await heading(`Copy #2 · ${right}`);
    await button('Duplicate').click();
    await heading(`Copy #3 · ${right}`);
    await labels([first, right, right]);
    await button('Undo').click();
    await rows.nth(2).waitFor({state:'detached'});
    await labels([first, right]);
    await button('Redo').click();
    await rows.nth(2).waitFor();
    await labels([first, right, right]);
    await p.click('#arrange');
    await p.locator('#copy-3').waitFor();
    for (const [id,label] of [[1,first],[2,right],[3,right]]) {
      assert.equal(await p.textContent(`#copy-${id} span`), label);
      assert.equal(await p.getAttribute(`#copy-${id}`, 'aria-label'), `Copy ${id} ${label}`);
    }
    assert.equal(await p.locator('#workspace em').count(), 0);
    const bytes = await readExports(name);
    const [plan] = JSON.parse(bytes[0]);
    assert.equal(plan.source, 'a'.repeat(64));
    assert.deepEqual(plan.copies.map(c => [c.id,c.occurrence,c.extra]),
      [[1,'left',false],[2,'right',false],[3,'right',true]]);
    return bytes;
  };

  const baseline = await arrange('default', second);
  assert.equal(await warns(),true);
  await p.click('#next');
  const labelled = await arrange('labelled', odd);
  assert.deepEqual(labelled, baseline);
  const [plan] = JSON.parse(baseline[0]);
  const backup = button('Private backup');
  await p.click('#save-plan');
  await p.getByText('Host rejected save', {exact:true}).waitFor();
  assert.match(await p.textContent('.prepare-tools'), /Plan edited/);
  assert.equal(await p.textContent('#stored'), 'null');
  assert.equal(await warns(),true);
  assert.equal(await p.locator('#delete-plan').count(), 0);
  assert(await backup.isDisabled());
  await p.click('#save-plan');
  await p.locator('#delete-plan:enabled').waitFor();
  const saved = await p.textContent('#stored');
  assert.equal(await warns(),false);
  assert.deepEqual(JSON.parse(saved), plan);
  assert.equal(baseline[0].toString(), `[${saved},1]`);
  await backup.click();
  await p.locator('#backup').filter({hasText:'"copies"'}).waitFor({state:'attached'});
  assert.equal(await p.textContent('#backup'), saved);

  // Reopen the accepted plan at the same component position with fresh history.
  await p.click('#next');
  await p.locator('#plan-undo:disabled').waitFor();
  await labels([first, odd, odd]);
  assert.deepEqual(await readExports('reopened'), baseline);
  await p.click('#delete-plan');
  await p.locator('#delete-plan').waitFor({state:'detached'});
  assert.equal(await p.textContent('#stored'), 'null');
  assert.equal(await p.locator('.prep-copy').count(), 0);
  await button('Undo').click();
  await p.locator('#copy-3').waitFor();
  assert.equal(await p.textContent('#stored'), 'null');
  await button('Redo').click();
  await p.locator('#copy-3').waitFor({state:'detached'});

  await p.click('#next');
  await fresh(['pad / top', 'pad / bottom']);
  await p.click('#arrange');
  const [other] = JSON.parse((await readExports('other'))[0]);
  assert.equal(other.source, 'b'.repeat(64));
  assert.deepEqual(other.copies.map(c => c.occurrence), ['top','bottom']);
  await button('← Design').click();
  await p.locator('#closed').waitFor();
  assert.equal(await warns(),false);
  assert.equal(await p.locator('#workspace').count(), 0);
  assert.deepEqual(dialogs.map(([type]) => type), ['confirm','confirm']);
  assert.match(dialogs[0][1], /Delete.*saved plan/);
  assert.match(dialogs[1][1], /Discard unsaved plan changes/);
  assert.deepEqual(errors, []);
  console.log('Independent Prepare passed offline; identical export requests (bytes):',
    baseline.map(b => b.length), 'Boot assets:', assets);
} finally {
  await browser?.close();
  server.close();
}
