// DIST=dist node scripts/late-stock7.mjs RESULTS_DIR
// Hold real browser completions. All navigation goes through visible Customizer controls.
import assert from 'node:assert/strict';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {chromium} from 'playwright';
import {args, serve} from './browser05.mjs';
import {observe} from './gestures3.mjs';

const dir = process.argv[2];
assert(dir, 'Usage: node scripts/late-stock7.mjs RESULTS_DIR');
mkdirSync(dir, {recursive:true});
const washer = {format_version:1, model:'washer', model_version:1,
  parameters:{outside_diameter:12, bore:5.4, thickness:2}};
const file = 'examples/gridfinity-layout.json';
const grid = JSON.parse(readFileSync(file, 'utf8'));
const [a,b] = [washer,grid].map((design,i) => ({
  design, id:String(i+1).repeat(32), name:design.model, revision:1, trashed:false, origin:null,
}));
const server = await serve(process.env.DIST || 'dist');
const url = server.root + '/customizer/?debug&model=washer';
const browser = await chromium.launch({executablePath:process.env.CHROME, args});
const report = {browser:browser.version(), cases:[]};

function intercept() {
  Object.defineProperty(navigator, 'gpu', {value:undefined});
  window.held = [];
  window.Worker = class extends Worker {
    constructor(...args) {
      super(...args);
      this.addEventListener('message', event => {
        const {data} = event;
        if (!window.holdExt || !data.meta) return;
        const {kind,ext} = JSON.parse(data.meta);
        if (kind !== 'artifact' || ext !== window.holdExt) return;
        event.stopImmediatePropagation();
        window.holdExt = null;
        const {epoch,revision,request} = data;
        const source = ext === 'stock' ? JSON.parse(new TextDecoder().decode(data.bytes)).source : null;
        held.push({
          ticket:{epoch,revision,request,ext}, source,
          send:(fault) => {
            if (fault === 'worker') {
              this.dispatchEvent(new ErrorEvent('error', {cancelable:true, message:'injected stock failure'}));
              return;
            }
            const reply = fault === 'malformed' ? {...data, bytes:new TextEncoder().encode('{')} : data;
            this.dispatchEvent(new MessageEvent('message', {data:reply}));
          },
        });
      }, true);
    }
  };
}

const button = (p,name) => p.locator('.prepare').getByRole('button', {name,exact:true});
const engine = p => p.evaluate(() => probe.engine());
const ready = (p,model) => p.waitForFunction(model => {
  const e = probe.engine();
  return e?.can_export && e.accepted === e.revision && e.manifest.configuration.model === model &&
    probe.frames()[0]?.revision === e.accepted && document.querySelector('#prepare:enabled');
}, model);
const saved = p => p.waitForFunction(() => document.querySelector('#save-status')?.textContent === 'Saved locally');
const stored = p => p.evaluate(async () => {
  const read = req => new Promise((resolve,reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
  const db = await read(indexedDB.open('part-studio'));
  try {
    const rows = await read(db.transaction('projects').objectStore('projects').getAll());
    if (rows.length !== 1) throw Error(`Expected one project, got ${rows.length}`);
    // Navigation is stored separately so it doesn't consume the undo record.
    const project = JSON.parse(rows[0].body);
    project.active = rows[0].selected ?? project.active;
    return project;
  } finally { db.close(); }
});

async function install(p, active) {
  const project = {project_version:1, id:'0'.repeat(32), name:'Target', active:active.id, documents:[a,b]};
  await p.click('#projects');
  await p.getByLabel('Import project', {exact:true}).setInputFiles({
    name:'target.cadproject.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(project)),
  });
  await p.locator(`[data-document="${active.id}"][aria-pressed=true]`).waitFor();
  await saved(p);
  await p.click('#close-projects');
  await ready(p,active.design.model);
  const local = await stored(p);
  assert.deepEqual(local, {...project,id:local.id});
  return local;
}

async function hold(p, row, ext = 'stock') {
  const index = await p.evaluate(ext => { window.holdExt = ext; return held.length; },ext);
  await p.click(ext === 'stock' ? '#prepare' : '#export-plate');
  await p.waitForFunction(i => !!held[i],index);
  await p.evaluate(() => probe.settle());
  const ticket = await p.evaluate(i => held[i].ticket,index);
  row.tickets.push(ticket);
  const e = await engine(p);
  assert.equal(e.can_export,false);
  const {kind,part,...active} = e.active;
  assert.equal(kind,'export');
  assert.deepEqual(active,ticket);
  if (ext === 'stock') assert.equal(part,null);
  else {
    const [plan,plate] = JSON.parse(part);
    assert.equal(plate,1);
    assert.equal(plan.source,await p.evaluate(() => held[0].source));
  }
  assert.equal(ticket.revision,e.accepted);
  assert.equal(await p.locator('main[inert]').count(),1);
  if (ext === 'stock') {
    await p.locator('.prepare').getByText(/Measuring manufacturing geometry/).waitFor();
    assert.equal(await p.locator('#workspace').count(),0);
  }
  return index;
}
const send = (p,index,fault) => p.evaluate(async ([i,f]) => {
  held[i].send(f);
  await probe.settle();
}, [index,fault]);

async function close(p, row, loading = false, failed = false) {
  await button(p,loading ? 'Back to Design' : '← Design').click();
  await p.locator('.prepare').waitFor({state:'detached'});
  await p.locator('main:not([inert])').waitFor();
  await p.evaluate(() => probe.settle());
  if (failed) assert(await p.isDisabled('#prepare'));
  else if (!loading) assert(await p.isEnabled('#prepare'));
  const expected = await p.isDisabled('#prepare') ? 'projects' : 'prepare';
  // Keep the remaining assertions running on controls that lack focus restoration.
  row.focus.push({expected, actual:await p.evaluate(() => document.activeElement?.id)});
}

// Closing alone must discard the measurement, even when the ticket revision
// and the source digest would be valid for another opening.
async function reopen(p,row) {
  const old = await hold(p,row);
  await close(p,row,true);
  assert(await p.isDisabled('#prepare'));
  await send(p,old);
  await ready(p,'washer');
  assert.equal((await engine(p)).artifact,null);
  assert.equal(await p.locator('.prepare').count(),0);
  const fresh = await hold(p,row);
  assert.equal(row.tickets[1].revision,row.tickets[0].revision);
  assert.notEqual(row.tickets[1].request,row.tickets[0].request);
  const pending = (await engine(p)).active;
  await send(p,old);
  assert.deepEqual((await engine(p)).active,pending);
  assert.equal(await p.locator('#workspace').count(),0);
  await send(p,fresh);
  await p.locator('#workspace:focus').waitFor();
  await close(p,row);
}

async function switchSource(p,row,roundTrip) {
  const initial = await install(p,a);
  const old = await hold(p,row);
  await close(p,row,true);
  assert(await p.isDisabled('#prepare'));
  await p.click('#projects');
  let revision = row.tickets[0].revision;
  for (const doc of roundTrip ? [b,a] : [b]) {
    await p.click(`[data-document="${doc.id}"]`);
    await p.locator(`[data-document="${doc.id}"][aria-pressed=true]`).waitFor();
    await p.waitForFunction(r => probe.engine().revision > r,revision);
    revision = (await engine(p)).revision;
    await saved(p);
    assert(await p.isDisabled('#prepare'));
  }
  await p.click('#close-projects');
  // Single-flight: the superseded reply releases the slot for the latest build.
  await send(p,old);
  const current = roundTrip ? a : b;
  await ready(p,current.design.model);
  const accepted = await engine(p);
  assert.equal(accepted.accepted,revision);
  assert.deepEqual(accepted.manifest.configuration,current.design);
  assert.equal(accepted.failure,null);
  assert.equal(accepted.artifact,null);
  assert.equal(await p.locator('.prepare').count(),0);
  assert.deepEqual(await stored(p),{...initial,active:current.id});

  const fresh = await hold(p,row);
  assert.equal(row.tickets[1].revision,revision);
  assert.notEqual(row.tickets[0].request,row.tickets[1].request);
  const sources = await p.evaluate(() => held.map(h => h.source));
  assert.equal(sources[0] === sources[1],roundTrip);
  const pending = (await engine(p)).active;
  await send(p,old); // A duplicate must not consume the new ticket, even for A → B → A.
  assert.deepEqual((await engine(p)).active,pending);
  assert.equal(await p.locator('#workspace').count(),0);
  await send(p,fresh);
  await p.locator('#workspace:focus').waitFor();
  await p.click('#arrange');
  await p.locator('#export-plate:enabled').waitFor();
  assert.equal(await p.locator('.prep-copy').count(),roundTrip ? 1 : 5);
  await p.click('#save-plan');
  await p.locator('#delete-plan:enabled').waitFor();
  await saved(p);
  const project = await stored(p);
  assert.equal(project.active,current.id);
  const plan = project.documents.find(d => d.id === current.id).plan;
  assert.equal(plan.document,current.id);
  assert.equal(plan.revision,current.revision);
  assert.equal(plan.source,sources[1]);
  assert.deepEqual(plan.copies.map(c => c.occurrence),roundTrip ? ['washer:1'] : ['plate','a','b','c','d']);
  assert.deepEqual(project.documents.find(d => d.id !== current.id),roundTrip ? b : a);
  await close(p,row);
}

async function lateRead(p,row,phase) {
  const projectRead = phase === 'export';
  let target,plate;
  if (projectRead) {
    target = await install(p,b);
    await p.goto(url); // Explicit standalone route; keep the local project available.
    await ready(p,'washer');
    await p.evaluate(id => {
      const get = IDBObjectStore.prototype.get;
      IDBObjectStore.prototype.get = function(key) {
        const tx = this.transaction;
        if (this.name === 'projects' && key === id && tx.mode === 'readonly') {
          IDBObjectStore.prototype.get = get;
          const done = tx.oncomplete;
          tx.oncomplete = event => { window.finishRead = () => done.call(tx,event); };
        }
        return get.call(this,key);
      };
    },target.id);
    await p.click('#projects');
    await p.getByRole('button',{name:`Open Target · ${target.id.slice(-6)}`,exact:true}).click();
    await p.waitForFunction(() => !!window.finishRead);
    await p.click('#close-projects');
  } else {
    await p.evaluate(() => {
      const read = File.prototype.arrayBuffer;
      File.prototype.arrayBuffer = async function() {
        const value = await read.call(this);
        if (this.name === 'gridfinity-layout.json') {
          delete File.prototype.arrayBuffer;
          await new Promise(resolve => { window.finishRead = resolve; });
        }
        return value;
      };
    });
    await p.setInputFiles('#import',file);
    await p.waitForFunction(() => !!window.finishRead);
  }
  const initial = await engine(p);
  const stock = await hold(p,row);
  if (phase !== 'measuring') {
    await send(p,stock);
    await p.click('#arrange');
    await p.locator('#copy-1').waitFor();
    await p.locator('.prepare-tools').getByText(/Plan unsaved/).waitFor();
  }
  if (projectRead) {
    plate = await hold(p,row,'plate');
    assert(await button(p,'← Design').isDisabled());
  }
  const pending = (await engine(p)).active;
  await p.evaluate(async () => { window.finishRead(); await probe.settle(); });
  const after = await engine(p);
  assert.equal(after.revision,initial.revision,'Prepare must supersede the earlier read');
  assert.deepEqual(after.active,pending);
  assert.deepEqual(after.manifest.configuration,washer);
  assert.equal(await p.locator('main[inert]').count(),1);
  assert.equal(await p.locator('#switch-document').count(),0);
  if (phase === 'measuring') {
    assert.equal(await p.locator('#workspace').count(),0);
    await send(p,stock);
    await p.locator('#workspace:focus').waitFor();
  } else {
    assert.equal(await p.locator('#copy-1').count(),1);
    assert.match(await p.innerText('.prepare-tools'),/Plan unsaved/);
    if (projectRead) {
      const [download] = await Promise.all([p.waitForEvent('download'),send(p,plate)]);
      assert.match(download.suggestedFilename(),/-[a-f0-9]{8}-plate-1\.3mf$/);
      assert.equal(await download.failure(),null);
      assert.deepEqual(await stored(p),target);
    }
    await p.click('#plan-undo');
    await p.locator('#copy-1').waitFor({state:'detached'});
  }
  await close(p,row);
  await ready(p,'washer');
  // A fresh user request for the same input still works after leaving Prepare.
  if (projectRead) {
    await p.click('#projects');
    await p.getByRole('button',{name:`Open Target · ${target.id.slice(-6)}`,exact:true}).click();
    await saved(p);
  } else await p.setInputFiles('#import',file);
  await ready(p,grid.model);
  assert.deepEqual((await engine(p)).manifest.configuration,grid);
}

async function delayedSave(p,row) {
  const project = await install(p,a);
  await p.click('#prepare');
  await p.click('#arrange');
  await p.locator('#copy-1').waitFor();
  await p.evaluate(id => {
    const get = IDBObjectStore.prototype.get;
    IDBObjectStore.prototype.get = function(key) {
      const tx = this.transaction;
      if (this.name === 'projects' && key === id && tx.mode === 'readwrite') {
        IDBObjectStore.prototype.get = get;
        const done = tx.oncomplete;
        tx.oncomplete = event => { window.finishSave = () => done.call(tx,event); };
      }
      return get.call(this,key);
    };
  },project.id);
  await p.click('#save-plan');
  await p.waitForFunction(() => !!window.finishSave);
  await p.locator('.prepare-tools').getByText(/Design: Saving…/).waitFor();
  const written = await stored(p);
  assert.equal(written.active,a.id);
  assert.equal(written.documents[0].plan.document,a.id);
  assert.equal(written.documents[0].plan.revision,a.revision);
  assert.deepEqual(written.documents[1],b);
  await close(p,row);
  await p.click('#projects');
  await p.click(`[data-document="${b.id}"]`);
  await p.click('#close-projects');
  await ready(p,grid.model);
  await p.click('#prepare');
  await p.locator('#bed').waitFor();
  assert.equal(await p.locator('#delete-plan').count(),0);
  assert.equal(await p.locator('.prep-row').count(),5);
  await p.evaluate(() => window.finishSave());
  await saved(p);
  assert.deepEqual(await stored(p),{...written,active:b.id});
  assert.equal(await p.locator('#delete-plan, .prep-copy').count(),0);
  await close(p,row);
}

async function recover(p,row,fault) {
  const original = await engine(p);
  const index = await hold(p,row);
  await send(p,index,fault);
  const overlay = p.locator('.prepare');
  if (fault === 'worker') {
    await overlay.getByText(/injected stock failure/).waitFor();
    assert.equal((await engine(p)).failure,'Worker');
    assert(await p.isDisabled('#prepare'));
  } else await overlay.getByText('Invalid manufacturing response. Reload the matching app and worker.', {exact:true}).waitFor();
  assert.equal(await overlay.locator('#workspace, #save-plan, #export-plate, #export-plates').count(),0);
  await close(p,row,true);
  await p.click('#restart');
  await p.waitForFunction(epoch => probe.engine().epoch > epoch,original.epoch);
  await ready(p,'washer');
  assert.deepEqual((await engine(p)).manifest.configuration,original.manifest.configuration);
  const retry = await hold(p,row);
  assert(row.tickets[1].epoch > row.tickets[0].epoch);
  await send(p,retry);
  await p.locator('#workspace:focus').waitFor();
  await p.click('#arrange');
  await p.locator('#export-plate:enabled').waitFor();
  await p.click('#plan-undo');
  await close(p,row);
}

async function failedTransfer(p,row) {
  const project = await install(p,a);
  const stock = await hold(p,row);
  await send(p,stock);
  await p.click('#arrange');
  await p.locator('#copy-1').waitFor();
  await p.click('#save-plan');
  await p.locator('#delete-plan:enabled').waitFor();
  await saved(p);
  const savedPlan = await stored(p);
  await p.locator('#copy-1').press('ArrowRight');
  const index = await hold(p,row,'plate');
  assert(await p.isDisabled('#save-plan'));
  await p.evaluate(() => {
    window.shortcutCount = 0;
    document.getElementById('project-shortcut').addEventListener('click',() => window.shortcutCount++);
  });
  await p.keyboard.press('Control+s');
  assert.equal(await p.evaluate(() => window.shortcutCount),0);
  assert.deepEqual(await stored(p),savedPlan);
  await send(p,index,'worker');
  await p.locator('#workspace').getByText(/injected stock failure/).waitFor();
  assert(await p.isDisabled('#export-plate'));
  assert(await p.isDisabled('#export-plates'));
  await p.click('#save-plan');
  await p.locator('.prepare-tools').getByText(/Design: Saved locally · Plan saved locally/).waitFor();
  const rescued = await stored(p);
  assert.equal(rescued.id,project.id);
  savedPlan.documents[0].plan.copies[0].xy[0] += 1000;
  assert.deepEqual(rescued,savedPlan);
  await close(p,row,false,true);
}

async function check(name,run,downloads = []) {
  const p = await browser.newPage({viewport:{width:1440,height:960}});
  const row = {name,tickets:[],focus:[],downloads:[],errors:[]};
  report.cases.push(row);
  p.setDefaultTimeout(20000);
  p.on('pageerror',e => row.errors.push(String(e)));
  p.on('console',m => { if (m.type() === 'error') row.errors.push(m.text()); });
  p.on('download',d => row.downloads.push(d.suggestedFilename()));
  p.on('dialog',d => {
    if (d.type() === 'confirm' && d.message().startsWith('Save locally in this profile')) return d.accept();
    row.errors.push(`Unexpected ${d.type()}: ${d.message()}`);
    return d.dismiss();
  });
  try {
    await p.addInitScript(observe);
    await p.addInitScript(intercept);
    await p.goto(url);
    await ready(p,'washer');
    await run(p,row);
    assert.deepEqual(row.downloads.map(name=>name.replace(/^.+-[a-f0-9]{8}-plate-1\.3mf$/,'plate.3mf')),downloads);
    assert.deepEqual(row.errors,[]);
    for (const {expected,actual} of row.focus) assert.equal(actual,expected,'Focus after leaving Prepare');
    row.pass = true;
    console.log('PASS',name);
  } catch (e) {
    row.pass = false;
    row.failure = e.message;
    console.error('FAIL',name,e,row.errors);
  } finally { await p.close(); }
}

try {
  await check('cancel and reopen the same source',reopen);
  await check('stock A → B',(p,r) => switchSource(p,r,false));
  await check('stock A → B → A',(p,r) => switchSource(p,r,true));
  for (const phase of ['measuring','edited'])
    await check(`late File.arrayBuffer while ${phase}`,(p,r) => lateRead(p,r,phase));
  await check('late project read during plate export',(p,r) => lateRead(p,r,'export'),['plate.3mf']);
  await check('late plan save after switching document',delayedSave);
  await check('retain plan on failed plate transfer',failedTransfer);
  for (const fault of ['worker','malformed'])
    await check(`${fault} stock recovery`,(p,r) => recover(p,r,fault));
  assert.deepEqual(report.cases.filter(c => !c.pass).map(c => c.name),[]);
} finally {
  await browser.close();
  server.close();
  writeFileSync(join(dir,'late-stock7.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
}
