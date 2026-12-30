// DIST=matched/dist node scripts/cancel8.mjs FRESH_DIR
// Delay actual preview replies, leaving the worker, scheduler and UI edits intact.
import assert from 'node:assert/strict';
import {mkdirSync, readdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir && process.env.DIST, 'Usage: DIST=matched/dist node scripts/cancel8.mjs FRESH_DIR');
mkdirSync(dir, {recursive:true});
assert.deepEqual(readdirSync(dir), [], 'Use a fresh evidence directory');
const report = {dist:resolve(process.env.DIST), args, cases:[]};
const server = await serve(report.dist, {'Cache-Control':'no-store'});
const washer = (bore, thickness = 2) => ({format_version:1, model:'washer', model_version:1,
  parameters:{outside_diameter:12, bore, thickness}});
const customizer = '/customizer/?debug&model=washer';
const bore = '.parameter-form input[name="/bore"]';
const cancel = '#cancel-changes';
const wall = '[data-path="/bore"] [data-finding="washer.wall"][data-blocking=true]';

function intercept() {
  Object.defineProperty(navigator, 'gpu', {value:undefined});
  const gate = window.gate = {hold:false, replies:[], accepted:new Set(), drawn:new Set()};
  window.Worker = class extends Worker {
    postMessage(data,...rest) {
      super.postMessage(data,...rest);
      gate.primary ??= this;
      probe.traffic.at(-1).primary = this === gate.primary;
    }
    constructor(...args) {
      super(...args);
      this.addEventListener('message', event => {
        const {data} = event;
        // A replay must bypass the gate even when the next reply is armed.
        // Let the independent geometry validator finish. Hold the subsequent
        // primary build, which owns the displayed geometry and the export job.
        if (this!==gate.primary || !event.isTrusted || !gate.hold || !data.meta) return;
        const meta = JSON.parse(data.meta);
        if (meta.kind !== 'preview') return;
        event.stopImmediatePropagation();
        gate.hold = false;
        const {epoch, revision, request} = data;
        gate.replies.push({ticket:{epoch, revision, request},
          design:JSON.parse(meta.manifest).configuration,
          send:() => this.dispatchEvent(new MessageEvent('message', {data:structuredClone(data)}))});
      }, true);
    }
  };
  // Catch a superseded preview even if the latest build replaces it before a checkpoint.
  new MutationObserver(() => {
    const e = probe.engine();
    if (e?.accepted) gate.accepted.add(e.accepted);
    for (const f of probe.frames()) if (f?.revision) gate.drawn.add(f.revision);
    if (e && !e.can_export && document.querySelector('#prepare:enabled'))
      probe.violations.push(`Prepare enabled at r${e.revision}`);
  }).observe(document, {subtree:true, attributes:true, attributeFilter:['data-engine','data-frame','disabled']});
}

async function exercise(p, row) {
  const studio = row.name === 'studio';
  const builds = [], accepted = [];
  const settle = () => p.evaluate(() => probe.settle());
  const edit = value => p.fill(bore, String(value));
  const arm = () => p.evaluate(() => {
    gate.hold = true;
    return gate.replies.length;
  });
  async function held(index, design) {
    await p.waitForFunction(i => !!gate.replies[i], index);
    await settle();
    const {ticket, actual, active} = await p.evaluate(i => ({
      ticket:gate.replies[i].ticket, actual:gate.replies[i].design, active:probe.engine().active,
    }), index);
    assert.deepEqual(active, {kind:'build', ...ticket, design:actual});
    if (design) assert.deepEqual(actual, design);
    builds.push(ticket.revision);
    return {index, ...ticket};
  }
  async function send(reply) {
    row.delivered.push(reply.revision);
    await p.evaluate(i => gate.replies[i].send(), reply.index);
    await settle();
  }
  async function change(value) {
    const index = await arm();
    await edit(value);
    return held(index, washer(value));
  }
  async function state(name, screen = false) {
    await settle();
    const s = await p.evaluate(selector => {
      const {revision, accepted, active, can_export, failure, manifest} = probe.engine();
      const actions = ['export','bundle','prepare'].map(id => document.getElementById(id));
      return {revision, accepted, active:active?.revision ?? null, can_export, failure,
        drawn:probe.frames()[0]?.revision ?? null, model:manifest?.configuration.model,
        parameters:manifest?.configuration.model === 'washer' ? manifest.configuration.parameters : undefined,
        volume:manifest?.parts[0].volume_mm3, bore:document.querySelector(selector)?.value,
        enabled:actions.filter(el => !el.disabled).map(el => el.id),
        hint:document.querySelector('article #stale-preview')?.innerText ?? null};
    }, bore);
    row.steps[name] = s;
    if (screen) {
      const file = `${row.name}-${name}.png`;
      await p.screenshot({path:join(dir, file), fullPage:true});
      row.screens.push(file);
      assert(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), file);
    }
    assert.equal(await p.locator('.prepare, #workspace').count(), 0);
    if (studio) assert.equal(await p.locator(cancel).count(), 0);
    return s;
  }
  async function checkSave(enabled) {
    const closed=await p.isHidden('#library');
    if(closed)await p.click('#projects');
    assert.equal(await p.isEnabled('#configuration-download'),enabled);
    if(!enabled)assert.equal(await p.locator('.document-save button:enabled').count(),0);
    if(closed)await p.click('#close-projects');
  }
  async function ready(name, design, side) {
    await p.waitForFunction(after => {
      const e = probe.engine();
      return e?.can_export && e.accepted > after && e.revision === e.accepted &&
        probe.frames()[0]?.revision === e.accepted && document.querySelector('#export:enabled');
    }, accepted.at(-1) ?? 0);
    const s = await state(name);
    assert.equal(s.failure, null);
    assert.equal(s.active, null);
    assert.equal(s.hint, null);
    assert.equal(await p.locator('#stale-preview, #cancel-changes:enabled').count(), 0);
    assert.deepEqual(s.enabled, ['export','bundle','prepare']);
    const m = await p.evaluate(() => probe.engine().manifest);
    assert.equal(m.revision, s.revision);
    if (studio) {
      assert.equal(s.model, 'solid-part');
      assert(Math.abs(s.volume - side ** 3) < .001);
    } else {
      assert.deepEqual(m.configuration, design);
      await checkSave(true);
      const {bore:b, thickness} = design.parameters;
      assert.equal(s.bore, String(b));
      assert.equal(Number(await p.inputValue('.parameter-form input[name="/thickness"]')), thickness);
      assert.equal(await p.locator(wall).count(), 0);
      assert.notEqual(await p.getAttribute(bore, 'aria-invalid'), 'true');
      assert(Math.abs(s.volume - Math.PI * (36 - (b/2)**2) * thickness) < .001);
    }
    accepted.push(s.revision);
    if (builds.at(-1) !== s.revision) builds.push(s.revision);
    return s;
  }
  async function blocked(name, previous, flight, value, {screen = false, restored = false} = {}) {
    const s = await state(name, screen);
    assert.equal(s.active, flight?.revision ?? null);
    assert.equal(s.can_export, false);
    assert.deepEqual(s.enabled, []);
    assert.equal(s.failure, value === 11 ? 'InvalidParameters' : null);
    assert.equal(s.accepted, previous?.revision ?? null);
    assert.equal(s.drawn, s.accepted);
    assert.deepEqual(s.parameters, previous?.parameters);
    assert.equal(s.volume, previous?.volume);
    if (previous) {
      assert(s.revision > previous.revision);
      assert(await p.isVisible('article #stale-preview'));
      assert.match(s.hint, /out of date|stale|previous/i);
    } else assert.equal(s.hint, null, 'No preview belongs to the newly opened document yet');
    if (!studio) {
      await checkSave(false);
      assert.equal(s.bore, String(value));
      if (restored) assert.equal(await p.locator('#cancel-changes:enabled').count(), 0);
      else {
        assert(await p.isVisible(cancel));
        assert(await p.isEnabled(cancel));
      }
    }
    if (value === 11) {
      assert.equal(await p.getAttribute(bore, 'aria-invalid'), 'true');
      assert(await p.locator(wall).first().isVisible());
      assert(await p.isDisabled('#save'));
    }
    await p.locator('#export, #bundle, #prepare').evaluateAll(nodes => nodes.forEach(el => el.click()));
    assert.deepEqual(await p.evaluate(() => probe.traffic.filter(t => t.primary && t.kind === 'build').map(t => t.revision)), builds);
    return s;
  }
  async function invalid() {
    await edit(11);
    await p.locator(wall).first().waitFor();
    await p.waitForFunction(() => probe.engine().failure === 'InvalidParameters');
  }

  if (row.name === 'parked' || row.name === 'reset-switch') {
    await ready('initial', washer(5.4));
    await edit(6.6);
    let base = await ready('nondefault', washer(6.6));
    const direct = row.name === 'reset-switch';
    const warns = () => p.evaluate(() => !window.dispatchEvent(new Event('beforeunload',{cancelable:true})));
    const reset = p.locator('.parameter-form').getByRole('button',{name:'Reset dimensions',exact:true});
    for (const [label, value] of [['defaults',5.4], ['pending',7.2]]) {
      const index = await arm();
      if (value === 5.4) await reset.click();
      else await edit(value);
      const old = await held(index,washer(value));
      if (!direct) await invalid();
      await blocked(label, base, old, direct ? value : 11);
      row[`${label}Warn`] = await warns();
      if (direct) {
        row.keep = true;
        await p.selectOption('#model','enclosure');
        await settle();
        row[`${label}AfterDecline`] = await p.inputValue('#model');
        if (row.keep) {
          // Record the resumed value on an unprotected build for diagnosis.
          await send(old);
          await p.locator('#export:enabled').waitFor();
          await p.selectOption('#model','washer');
          await p.locator('#export:enabled').waitFor();
          row.unprotected = await state('unprotected');
          assert.fail(`Missing discard confirmation: ${JSON.stringify(row.unprotected)}`);
        }
        assert.equal(row[`${label}AfterDecline`],'washer');
        await blocked(`${label}-declined`,base,old,value);
      }
      assert.equal(row[`${label}Warn`],true);
      row.discard = true;
      await p.selectOption('#model','enclosure');
      assert.equal(row.discard,false);
      await p.waitForFunction(() => probe.engine().accepted == null);
      await send(old);
      await p.waitForFunction(() => {
        const e = probe.engine();
        return e.can_export && e.manifest.configuration.model === 'enclosure' &&
          probe.frames()[0]?.revision === e.accepted;
      });
      const other = await state(`other-${label}`);
      builds.push(other.revision);
      accepted.push(other.revision);
      await p.selectOption('#model','washer');
      base = await ready(`resumed-${label}`,washer(6.6));
    }
    if (direct) {
      await reset.click();
      await ready('accepted-reset',washer(5.4));
      await settle();
      assert.equal(await warns(),false);
      await p.click('#projects');
      assert.equal(await p.getByText('Designs kept in this tab',{exact:true}).count(),0);
      await p.click('#close-projects');
    }
  } else if (row.name.startsWith('replace-')) {
    await ready('initial',washer(5.4));
    const active = '1'.repeat(32);
    const doc = {design:washer(6.6),id:active,name:'Ring',revision:4294967294,trashed:false,origin:null};
    const project = {project_version:1,id:'0'.repeat(32),name:'Boundary',active,documents:[doc]};
    const file = (name,data) => ({name,mimeType:'application/json',buffer:Buffer.from(JSON.stringify(data))});
    await p.click('#projects');
    row.consent = true;
    await p.getByLabel('Import project',{exact:true}).setInputFiles(file('first.cadproject.json',project));
    await p.locator(`[data-document="${active}"][aria-pressed=true]`).waitFor();
    await p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally');
    await p.click('#close-projects');
    const first = await ready('first',doc.design);
    const old = await change(7.2);
    await blocked('pending',first,old,7.2);
    await p.click('#projects');
    await p.evaluate(() => {
      const read = File.prototype.arrayBuffer;
      File.prototype.arrayBuffer = async function() {
        const bytes = await read.call(this);
        File.prototype.arrayBuffer = read;
        await new Promise(resolve => {window.releaseRead = resolve;});
        return bytes;
      };
    });
    const fail = row.name === 'replace-invalid';
    const other = '2'.repeat(32);
    const target = {...project,active:other,documents:[{...doc,id:other,design:washer(4.8,3)}]};
    row.discard = true;
    await p.getByLabel('Open in session',{exact:true}).setInputFiles(file('next.cadproject.json',
      fail ? {...target,project_version:99} : target));
    await p.waitForFunction(()=>!!window.releaseRead);
    assert.equal(row.discard,false);
    await send(old);
    await p.waitForFunction(rev=>probe.frames()[0]?.revision===rev,old.revision);
    accepted.push(old.revision);
    assert(await p.isDisabled('#export'));
    assert(await p.isDisabled('#prepare'));
    await p.evaluate(()=>window.releaseRead());
    if (fail) {
      await p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally' &&
        document.querySelector('#export:enabled'));
      await p.locator('#library').getByText(/project_version/).waitFor();
      await p.click('#close-projects');
      accepted.pop();
      await ready('preserved',washer(7.2));
    } else {
      await p.locator(`[data-document="${other}"][aria-pressed=true]`).waitFor();
      await p.click('#close-projects');
      await ready('replaced',washer(4.8,3));
      const reopened = await p.context().newPage();
      try {
        reopened.on('pageerror',e=>row.errors.push(String(e)));
        reopened.on('console',m=>{ if(m.type()==='error')row.errors.push(m.text()); });
        await reopened.addInitScript(observe);
        await reopened.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
        await reopened.goto(server.root+'/customizer/?debug');
        await reopened.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally'
          && probe.engine()?.can_export && probe.frames()[0]?.revision===probe.engine().accepted);
        row.reopened = await reopened.evaluate(()=>probe.engine().manifest.configuration);
        assert.deepEqual(row.reopened,doc.design);
      } finally { await reopened.close(); }
    }
  } else if (row.name === 'final-revision' || row.name.startsWith('penultimate')) {
    await ready('initial',washer(5.4));
    const active = '1'.repeat(32);
    const rapid = row.name.startsWith('penultimate');
    const doc = {design:washer(6.6),id:active,name:'Ring',revision:rapid ? 4294967293 : 4294967294,
      trashed:false,origin:null};
    const project = {project_version:1,id:'0'.repeat(32),name:'Boundary',active,documents:[doc]};
    await p.click('#projects');
    await p.getByLabel('Open in session', {exact:true}).setInputFiles({
      name:'limit.cadproject.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(project)),
    });
    await p.locator(`[data-document="${active}"][aria-pressed=true]`).waitFor();
    await p.click('#close-projects');
    const first = await ready('first',doc.design);
    const old = await change(7.2);
    await blocked('pending',first,old,7.2);
    if (row.name === 'penultimate-invalid') {
      await invalid();
      await blocked('superseded-invalid',first,old,11);
    } else if (rapid) {
      await edit(7.8);
      await blocked('superseded',first,old,7.8);
    }
    await p.click(cancel);
    await blocked('cancelled',first,old,6.6,{restored:true});
    await send(old);
    await ready('recovered',doc.design);
    async function backup() {
      await p.click('#projects');
      row.backup = true;
      const [d] = await Promise.all([p.waitForEvent('download'),p.click('#backup')]);
      row.backup = false;
      await p.click('#close-projects');
      return JSON.parse(readFileSync(await d.path(),'utf8'));
    }
    const prior = await backup();
    // Superseded, unaccepted builds must not consume any document revisions.
    assert.deepEqual(prior,{...project,id:prior.id});
    row.documents = [prior.documents[0]];
    if (!rapid) {
      await edit(7.4);
      await ready('committed',washer(7.4));
      const changed = await backup();
      assert.deepEqual(changed,{...prior,documents:[{...doc,revision:4294967295,design:washer(7.4)}]});
      row.documents.push(changed.documents[0]);
    }
  } else if (studio) {
    const initial = await ready('initial', null, 10);
    await p.click('.inspection-display summary');
    await p.uncheck('#preview-draft');
    await p.click('.inspection-display summary');
    await p.click('#row-size');
    await p.fill('#part-text', '12mm');
    const index = await arm();
    await p.click('#part-apply');
    const applied = await held(index);
    await blocked('applied-pending', initial, applied, undefined, {screen:true});
    await send(applied);
    assert.equal((await ready('applied', null, 12)).revision, applied.revision);
  } else if (row.name === 'phone') {
    await ready('initial', washer(5.4));
    const documents = [washer(6.6), washer(4.8, 3)].map((design, i) => ({
      design, id:String(i+1).repeat(32), name:`Ring ${i+1}`, revision:1, trashed:false, origin:null,
    }));
    const [a,b] = documents;
    const project = {project_version:1, id:'0'.repeat(32), name:'Rings', active:a.id, documents};
    await p.tap('#projects');
    await p.getByLabel('Open in session', {exact:true}).setInputFiles({
      name:'rings.cadproject.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(project)),
    });
    await p.locator(`[data-document="${a.id}"][aria-pressed=true]`).waitFor();
    await p.tap('#close-projects');
    const first = await ready('first', a.design);
    const old = await change(7.2);
    await blocked('first-pending', first, old, 7.2, {screen:true});
    await p.tap('#projects');
    await p.tap(`[data-document="${b.id}"]`);
    await p.locator('#library').getByText(/cancel the unfinished draft/).waitFor();
    assert(await p.isVisible(`[data-document="${a.id}"][aria-pressed=true]`));
    await p.tap('#close-projects');
    await p.tap(cancel);
    await p.tap('#projects');
    await p.tap(`[data-document="${b.id}"]`);
    await p.locator(`[data-document="${b.id}"][aria-pressed=true]`).waitFor();
    await p.tap('#close-projects');
    // B has no accepted preview. Cancel must recover B's opened values, never A's.
    await invalid();
    await blocked('second-invalid', null, old, 11);
    await p.tap(cancel);
    await blocked('second-cancel-queued', null, old, 4.8, {restored:true});
    await send(old);
    const second = await ready('second', b.design);
    await send(old);
    assert.deepEqual(await state('second-replay'), second);
  } else {
    await ready('initial', washer(5.4));
    await edit(6.6);
    let base = await ready('nondefault', washer(6.6));
    const old = await change(7.2);
    await invalid();
    await blocked('invalid', base, old, 11, {screen:true});
    await send(old);
    await blocked('invalid-after-release', base, null, 11);
    await p.locator(cancel).press('Enter');
    base = await ready('invalid-cancelled', washer(6.6));

    const pending = await change(8.2);
    await blocked('pending', base, pending, 8.2, {screen:true});
    await p.click(cancel);
    const queued = await blocked('cancel-queued', base, pending, 6.6, {restored:true});
    assert(queued.revision > pending.revision);
    await send(pending);
    base = await ready('pending-cancelled', washer(6.6));
    assert.equal(base.revision, queued.revision);
    await send(pending);
    assert.deepEqual(await state('cancel-replay'), base);

    const superseded = await change(7.8);
    await invalid();
    await blocked('rapid-invalid', base, superseded, 11);
    await edit(6.2);
    await edit(8.6);
    const latest = await blocked('corrected-queued', base, superseded, 8.6);
    // Single flight: only the old completion can free the slot for the latest edit.
    const next = await arm();
    await send(superseded);
    const corrected = await held(next, washer(8.6));
    assert.equal(corrected.revision, latest.revision);
    await send(superseded);
    await blocked('replay-during-build', base, corrected, 8.6);
    await send(corrected);
    const final = await ready('corrected', washer(8.6));
    assert.equal(final.revision, corrected.revision);
    await send(superseded);
    assert.deepEqual(await state('replay-after-ready', true), final);
  }
  const seen = await p.evaluate(() => ({accepted:[...gate.accepted], drawn:[...gate.drawn],
    traffic:probe.traffic, violations:probe.violations}));
  row.observed = seen;
  assert.deepEqual(seen.accepted, accepted);
  assert.deepEqual(seen.drawn, accepted);
  const primary=seen.traffic.filter(t=>t.primary);
  assert.deepEqual(primary.map(t => t.kind), ['start', ...builds.map(() => 'build')]);
  assert.deepEqual(primary.slice(1).map(t => t.revision), builds);
  assert.deepEqual(seen.traffic.filter(t=>!t.primary).map(t=>t.kind), studio ? ['start','display-v1'] : []);
  assert.deepEqual(seen.violations, []);
}

let browser;
async function run(name, route, viewport, hasTouch = false) {
  const row = {name, route, viewport, hasTouch, steps:{}, delivered:[], screens:[], errors:[]};
  report.cases.push(row);
  const context = await browser.newContext({viewport, hasTouch, serviceWorkers:'block'});
  const p = await context.newPage();
  p.setDefaultTimeout(20000);
  p.on('pageerror', e => row.errors.push(String(e)));
  p.on('console', m => { if (m.type() === 'error') row.errors.push(m.text()); });
  p.on('download', d => { if (!row.backup) row.errors.push(`Unexpected download: ${d.suggestedFilename()}`); });
  p.on('dialog', d => {
    if (row.consent && d.type()==='confirm' && d.message().startsWith('Save locally')) {
      row.consent = false;
      return d.accept();
    }
    if (row.keep && d.type()==='confirm' && d.message().startsWith('Discard the unfinished input?')) {
      row.keep = false;
      return d.dismiss();
    }
    if (row.discard && d.type()==='confirm' && /^Discard the unfinished (input|draft)\?/.test(d.message())) {
      row.discard = false;
      return d.accept();
    }
    row.errors.push(d.message());
    return d.dismiss();
  });
  try {
    await p.addInitScript(observe);
    await p.addInitScript(intercept);
    await p.goto(server.root + route);
    await exercise(p, row);
    assert.deepEqual(row.errors, []);
    console.log('PASS', name);
  } catch (e) {
    row.failure = e.stack;
    row.last = await p.locator('footer output, [role=alert]').allTextContents().catch(() => []);
    await p.screenshot({path:join(dir, `${name}-failure.png`), fullPage:true}).catch(() => {});
    console.error('FAIL', name, row.last, row.errors, e);
  } finally {
    await context.close();
  }
}

try {
  browser = await chromium.launch({executablePath:process.env.CHROME, args, headless:process.env.HEADED !== '1'});
  report.chromium = browser.version();
  await run('desktop', customizer, {width:1440, height:960});
  await run('parked', customizer, {width:1440, height:960});
  await run('reset-switch', customizer, {width:1440, height:960});
  await run('final-revision', customizer, {width:1440, height:960});
  await run('penultimate', customizer, {width:1440, height:960});
  await run('penultimate-invalid', customizer, {width:1440, height:960});
  await run('replace-project', customizer, {width:1440, height:960});
  await run('replace-invalid', customizer, {width:1440, height:960});
  await run('phone', customizer, {width:390, height:844}, true);
  await run('studio', '/cad-studio/?parts&debug&model=solid-part', {width:1440, height:960});
  assert.deepEqual(report.cases.filter(c => c.failure).map(c => c.name), [], 'See cancel8.json');
} finally {
  await browser?.close();
  server.close();
  writeFileSync(join(dir, 'cancel8.json'), JSON.stringify(report, null, 2)+'\n', {flag:'wx'});
}
