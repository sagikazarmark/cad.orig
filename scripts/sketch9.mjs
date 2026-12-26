// Feed the raw native corpus to both worker entry points. Never normalize
// duplicate keys, overflow tokens or enum spellings before Rust sees them.
import {serve, session} from './browser05.mjs';
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';

const root = process.argv[2];
const read = name => readFileSync(`${root}/${name}.json`, 'utf8');
const cases = JSON.parse(read('cases'));
const rejected = {};
for (const [name, d] of Object.entries(cases)) {
  if (!d.code || d.code === 'project' ||
      ['rollback','duplicate-command','delete-driver','reserved-id'].includes(name)) continue;
  rejected[name] = {design:read(name), code:d.code, path:d.path};
}
assert(Object.keys(rejected).length >= 40);
const good = Object.fromEntries(['plate','insert/design','redo/design','resize/design',
  'rules','48-rows','192-rows','128-scalars','assembly'].map(name => [name, read(name)]));
const server = await serve(process.env.DIST);
const {page,browser,errors} = await session({noGpu:true});
const report = {};
try {
  await page.route(server.root+'/', r => r.fulfill({contentType:'text/html',
    body:'<!doctype html><link rel="icon" href="data:,">'}));
  await page.goto(server.root+'/');
  for (const app of ['cad-studio','customizer']) {
    report[app] = await page.evaluate(async ({app,good,rejected}) => {
      const results = [];
      for (const kind of ['build','display-v1']) {
        const worker = new Worker(`/${app}/engine-worker.js`, {type:'module'});
        const check = (ok,why) => {if (!ok) throw Error(`${app} ${kind}: ${why}`);};
        let revision = 0, request = 0;
        const call = (action,fields={},rev=revision) => new Promise((resolve,reject) => {
          const ticket = {kind:action,revision:rev,request:++request,epoch:1,protocol:1};
          const timer = setTimeout(()=>reject(Error(`Timeout ${action} ${rev}`)),15000);
          worker.onmessage = ({data}) => {
            clearTimeout(timer);
            if (data.trap || data.request!==request || data.epoch!==1 || data.revision!==rev)
              return reject(Error(data.trap || 'stale response'));
            resolve({...JSON.parse(data.meta),bytes:data.bytes});
          };
          worker.onerror = e => reject(Error(e.message));
          worker.postMessage({...ticket,...fields});
        });
        const preview = async name => {
          ++revision;
          const r = await call(kind,{design:good[name],fine:false});
          check(r.kind==='preview' && r.bytes?.length, name+JSON.stringify(r.diagnostics));
          const m = JSON.parse(r.manifest);
          check(m.revision===revision && m.parts.length===1, 'manifest');
          const volume = m.parts[0].volume_mm3;
          check(Math.abs(volume-(name==='resize/design'?1728:1000))<.001, `${name}: ${volume}`);
          return m.configuration;
        };
        const artifact = rev => call('export',{ext:'json'},rev);
        try {
          check((await call('start')).kind==='ready','startup');
          const opened = {};
          for (const name of Object.keys(good)) {
            opened[name] = await preview(name);
            const r = await artifact(revision);
            if (kind==='build') {
              check(r.kind==='artifact','missing design');
              check(JSON.stringify(JSON.parse(new TextDecoder().decode(r.bytes)))===
                    JSON.stringify(opened[name]),'export changed design');
            } else check(r.kind==='error','display allowed export');
          }
          const failures = {};
          for (const [name,{design,code,path}] of Object.entries(rejected)) {
            const prior = revision++;
            const r = await call(kind,{design,fine:false});
            const d = r.diagnostics?.[0];
            const overflow = name==='nonfinite' && r.kind==='error' && /number out of range/.test(r.message);
            check(!r.bytes && !r.manifest && (overflow || (r.kind==='modeling' && d?.warning===false &&
              d.code===code && d.path===path)), name+': '+JSON.stringify(r));
            failures[name] = d || r.message;
            for (const ticket of [prior,revision]) {
              const refused = await artifact(ticket);
              check(refused.kind==='error' && !refused.bytes,'export after rejection');
            }
            const recovery = name.endsWith('assembly')?'assembly':'plate';
            check(JSON.stringify(await preview(recovery))===JSON.stringify(opened[recovery]),'recovery');
          }
          results.push({kind,opened,failures,request});
        } finally { worker.terminate(); }
      }
      return results;
    }, {app,good,rejected});
    for (const {opened} of report[app]) {
      for (const [name,text] of Object.entries(good)) assert.deepEqual(opened[name],JSON.parse(text),name);
    }
  }
  await page.unrouteAll();
  for (const [app,flags] of [['customizer',''],['cad-studio',''],['cad-studio','&parts']]) {
    await page.goto(`${server.root}/${app}/?debug&model=washer${flags}`);
    const ready = model => page.waitForFunction(model => {
      const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
      return e.can_export && e.manifest.configuration.model===model;
    },model);
    await ready('washer');
    await page.setInputFiles('#import',`${root}/plate.json`);
    await ready('solid-part');
    if (flags) {
      await page.click('#row-outline');
      await page.getByText('XY plane',{exact:true}).waitFor();
      await page.locator('#edit-sketch:enabled').waitFor();
      for (const name of ['Translate','Rectangular pattern']) {
        await page.fill('#find-operation',name);
        await page.getByRole('button',{name,exact:true}).click();
        await page.locator('#port-0').waitFor();
        assert.deepEqual(await page.locator('#port-0 option').evaluateAll(opts=>opts.map(o=>o.value)),['','block']);
        await page.click('#part-cancel');
        await ready('solid-part');
      }
    } else assert.equal(await page.locator('#row-outline').count(),0);
    const state = () => page.locator('main').evaluate(el => {
      const e = JSON.parse(el.dataset.engine);
      return [e.can_export,e.manifest.revision,e.manifest.configuration];
    });
    const before = await state();
    assert.deepEqual(before[2],JSON.parse(good.plate));
    for (const name of ['v1','v1-assembly','v3','v3-assembly']) {
      await page.setInputFiles('#import',`${root}/${name}.json`);
      await page.getByText(`${cases[name].path}: Solid part requires version 2`,{exact:true}).waitFor();
      assert.deepEqual(await state(),before);
    }
    const [download] = await Promise.all([page.waitForEvent('download'),page.click('#save')]);
    assert.deepEqual(JSON.parse(readFileSync(await download.path())),before[2]);
    console.log(app,flags,'sketch open, protected import, save passed');
  }
  assert.deepEqual(errors,[]);
  writeFileSync(`${root}/workers.json`,JSON.stringify(report,null,2),{flag:'wx'});
  console.log(browser.version(),Object.keys(good).length,'accepted,',Object.keys(rejected).length,
    'refusals with recovery per protocol and app');
} finally {
  await browser.close();
  server.close();
}
