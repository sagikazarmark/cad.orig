// DIST=/path/to/site node scripts/solve9.mjs DIR_FROM_SOLVE9_PY
// Send the CLI inputs verbatim. Solutions belong to explain and the editor;
// worker configurations and JSON exports must retain the authored seeds.
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {serve, session} from './browser05.mjs';

const root = process.argv[2];
assert(root && process.env.DIST, 'require DIST and the solve9.py corpus directory');
const read = name => readFileSync(`${root}/${name}.json`, 'utf8');
const {accepted, rejected} = JSON.parse(read('cases'));
const good = Object.fromEntries(Object.keys(accepted).map(name => [name, read(name)]));
const bad = Object.fromEntries(Object.keys(rejected).map(name => [name, read(name)]));
for (const name of ['plate','widen/design','radius','free','near','redundant','negative','maximum','redo/design','zero-with-residual','incident-drive'])
  assert(good[name], name);
for (const name of ['direct','indirect','simultaneous','circle-conflict','diameter-tolerance',
  'branch-u','branch-v','branch-zero','tiny-reversal','over-limit','maximum-conflict'])
  assert(bad[name], name);

async function exercise({app, kind, epoch, good, bad}) {
  const worker = new Worker(`/${app}/engine-worker.js`, {type:'module'});
  const check = (ok, why) => { if (!ok) throw Error(`${app} ${kind}: ${why}`); };
  let revision = 0, request = 0;
  const call = (action, fields={}, rev=revision, generation=epoch) => new Promise((resolve, reject) => {
    const ticket = {kind:action, protocol:1, epoch:generation, revision:rev, request:++request};
    const timer = setTimeout(() => reject(Error(`${app} ${kind}: timeout ${action} ${rev}`)), 15000);
    worker.onerror = e => {
      clearTimeout(timer);
      reject(Error(e.message));
    };
    worker.onmessage = ({data}) => {
      clearTimeout(timer);
      try {
        check(!data.trap, data.trap);
        for (const key of ['epoch','revision','request']) check(data[key] === ticket[key], `stale ${key}`);
        const meta = JSON.parse(data.meta);
        check(meta.protocol === ticket.protocol, 'protocol mismatch');
        resolve({...meta, bytes:data.bytes});
      } catch (e) { reject(e); }
    };
    worker.postMessage({...ticket,...fields});
  });
  const artifact = (rev, generation) => call('export', {ext:'json'}, rev, generation);
  const deny = async (rev, generation) => {
    const r = await artifact(rev, generation);
    check(r.kind === 'error' && !r.bytes && !r.manifest, `export allowed for revision ${rev}`);
  };
  const opened = {}, failures = {};
  const preview = async name => {
    const prior = revision++;
    const r = await call(kind, {design:good[name], fine:false});
    check(r.kind === 'preview' && r.bytes?.length, `${name}: ${JSON.stringify(r.diagnostics || r.message)}`);
    const m = JSON.parse(r.manifest);
    check(m.revision === revision && m.configuration.model_version === 2, `${name}: wrong version`);
    check(m.parts.length === 1 && Math.abs(m.parts[0].volume_mm3 - 1000) <= 0.001, `${name}: control cube`);
    if (opened[name]) {
      check(JSON.stringify(m.configuration) === JSON.stringify(opened[name]), `${name}: changed on recovery`);
    } else opened[name] = m.configuration;
    await deny(prior);
    await deny(revision, epoch + 1);
    if (kind === 'build') {
      const current = await artifact(revision);
      check(current.kind === 'artifact' && current.bytes?.length, `${name}: missing design`);
      const exported = JSON.parse(new TextDecoder().decode(current.bytes));
      check(JSON.stringify(exported) === JSON.stringify(m.configuration), `${name}: export changed design`);
    } else await deny(revision);
  };
  try {
    check((await call('start')).kind === 'ready', 'startup failed');
    for (const name of Object.keys(good)) await preview(name);
    let recoverWide = false;
    for (const [name, design] of Object.entries(bad)) {
      const prior = revision++;
      const r = await call(kind, {design, fine:false});
      check(r.kind === 'modeling' && !r.bytes && !r.manifest && r.diagnostics?.[0]?.warning === false,
        `${name}: expected modeling failure, got ${r.kind}`);
      failures[name] = r.diagnostics[0];
      await deny(prior);
      await deny(revision);
      await preview(recoverWide ? 'widen/design' : 'plate');
      recoverWide = !recoverWide;
    }
    await preview('maximum');
    return {opened, failures, revision, request};
  } finally {
    worker.terminate();
  }
}

const server = await serve(process.env.DIST);
const {page, browser, errors} = await session({noGpu:true});
try {
  await page.route(server.root+'/', r => r.fulfill({contentType:'text/html',
    body:'<!doctype html><link rel="icon" href="data:,">'}));
  await page.goto(server.root+'/');
  const report = {};
  let epoch = 0;
  for (const app of ['cad-studio','customizer']) {
    report[app] = {};
    for (const kind of ['build','display-v1']) {
      const result = await page.evaluate(exercise, {app, kind, epoch:++epoch, good, bad});
      for (const [name, text] of Object.entries(good))
        assert.deepEqual(result.opened[name], JSON.parse(text), `${app} ${kind} ${name}: authored configuration`);
      assert.deepEqual(result.failures, rejected, `${app} ${kind}: CLI diagnostic parity`);
      report[app][kind] = result;
    }
  }
  assert.deepEqual(errors, []);
  writeFileSync(`${root}/workers.json`, JSON.stringify(report,null,2), {flag:'wx'});
  console.log(browser.version(), Object.keys(good).length, 'accepted,', Object.keys(bad).length,
    'refusals with recovery per protocol and app');
} finally {
  await browser.close();
  server.close();
}
