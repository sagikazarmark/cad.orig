// Real worker and viewport; hold replies at the browser boundary for races.
import assert from 'node:assert/strict';
import {mkdir, readFile, writeFile} from 'node:fs/promises';
import {pixels, serve, session} from './browser05.mjs';

const dir = process.env.RESULTS;
assert(dir, 'Set RESULTS to a fresh directory');
await mkdir(dir);
const original = JSON.parse(await readFile('examples/sketch/mount.json','utf8'));
const server = await serve(process.env.DIST || 'dist');
const {page, browser, errors} = await session({noGpu:true});
const report = {browser:browser.version(), errors, previews:[]};
const input = name => page.locator(`.parameter-form input[name="/${name}"]`);
const engine = () => page.locator('main').evaluate(el => JSON.parse(el.dataset.engine));
const overrides = async () => JSON.parse(await page.locator('#overrides').textContent());

async function preview(after, width, diameter=8) {
  const ready = await page.waitForFunction(after => {
    const root = document.querySelector('main')?.dataset;
    const e = JSON.parse(root?.engine || 'null');
    const view = JSON.parse(document.querySelector('section[data-frame]')?.dataset.frame || 'null');
    return root?.current === 'true' && e.accepted > after && e.revision === e.accepted &&
      view?.revision === e.accepted && {e, points:JSON.parse(root.positions)};
  },after);
  const {e, points} = await ready.jsonValue();
  assert.equal(e.can_export,false);
  const expected = structuredClone(original);
  const params = expected.parameters.parameters;
  params.find(p=>p.id==='width').expr.literal.value = width;
  params.find(p=>p.id==='dia').expr.literal.value = diameter;
  assert.deepEqual(e.manifest.configuration,expected);
  // Measure the hole independently of the expression and the UI readout.
  const xs = points.map(p=>p[0]);
  assert.equal(Math.max(...xs),width);
  assert.equal(Math.min(...xs),0);
  const rim = points.filter(([x,y])=>x>0 && x<width && y>0 && y<50);
  assert(rim.length>12);
  // The vertical center is fixed at 15. Equate the squared radii of
  // opposite rim samples to solve for the horizontal center.
  const [[x1,y1],[x2,y2]] = [rim.reduce((a,b)=>a[0]<b[0]?a:b),rim.reduce((a,b)=>a[0]>b[0]?a:b)];
  const center = (x1+x2)/2 + ((y2-15)**2-(y1-15)**2)/(2*(x2-x1));
  assert(Math.abs(width-center-12)<1e-4);
  for (const [x,y] of rim) assert(Math.abs(Math.hypot(x-center,y-15)-diameter/2)<1e-4);
  const volume = e.manifest.parts[0].volume_mm3;
  assert(Math.abs(volume-6*(width*50-Math.PI*(diameter/2)**2))<1e-5);
  await page.getByText(`${center.toFixed(2)} mm`,{exact:true}).waitFor();
  assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
  const sample = {revision:e.accepted, width, center, edgeOffset:width-center, diameter, volume, rimVertices:rim.length};
  report.previews.push(sample);
  return sample;
}

async function stale(sample) {
  await page.locator('#stale-preview').waitFor();
  const e = await engine();
  assert.equal(e.accepted,sample.revision);
  assert(e.revision>e.accepted);
  assert.equal(e.manifest.parts[0].volume_mm3,sample.volume);
  assert.equal(await page.locator('section[data-frame]').evaluate(el=>JSON.parse(el.dataset.frame).revision),sample.revision);
  await page.getByText(`${sample.center.toFixed(2)} mm`,{exact:true}).waitFor();
}

try {
  await page.addInitScript(()=>{
    window.jobs = [];
    window.Worker = class extends Worker {
      constructor(...args) {
        super(...args);
        this.addEventListener('message',event=>{
          const data = event.data;
          const meta = JSON.parse(data.meta);
          if (meta.kind!=='preview') return;
          if (window.rejectNext) {
            window.rejectNext = false;
            data.meta = JSON.stringify({kind:'modeling',protocol:meta.protocol,capacity:meta.capacity,
              diagnostics:[{path:'/history/3/op',code:'test.rejected',message:'Injected worker rejection',warning:false}]});
          } else if (window.holdNext) {
            window.holdNext = false;
            event.stopImmediatePropagation();
            window.held = data.revision;
            window.release = (reject=false)=>{
              window.held = null;
              window.rejectNext = reject;
              this.dispatchEvent(new MessageEvent('message',{data}));
            };
          }
        });
      }
      postMessage(data,...rest) {
        if (data.kind!=='start') window.jobs.push({kind:data.kind,revision:data.revision});
        super.postMessage(data,...rest);
      }
    };
  });
  await page.goto(server.root+'/model-forms-m2/?debug');
  const before = await preview(0,80);
  assert.deepEqual(await overrides(),{});
  assert.deepEqual(await page.locator('.parameter-form input').evaluateAll(nodes=>nodes.map(n=>n.name)),
    ['/width','/height','/thickness','/diameter']);
  await input('width').fill('100');
  const wider = await preview(before.revision,100);
  assert(Math.abs(wider.volume-before.volume-6000)<1e-5);
  assert.deepEqual(await overrides(),{width:100});
  report.render = await pixels(page);
  await page.screenshot({path:`${dir}/plate.png`});
  for (const [text,code] of [['-'],['0','exclusiveMinimum'],['12','sketch.branch'],['14','profile.clearance']]) {
    await input('width').fill(text);
    if (code) await page.locator(`[data-path="/width"] [data-finding="${code}"]`).waitFor();
    assert.equal(await input('width').inputValue(),text);
    await stale(wider);
  }
  assert.equal(await page.evaluate(()=>window.jobs.length),2);
  await input('width').fill('90');
  const recovered = await preview(wider.revision,90);
  // Exercise the structured worker-error path separately from native validation.
  await page.evaluate(()=>{window.rejectNext=true;});
  await input('diameter').fill('9');
  await page.locator('[data-path="/diameter"] [data-finding="test.rejected"]').waitFor();
  await stale(recovered);
  await input('diameter').fill('10');
  const edited = await preview(recovered.revision,90,10);
  assert.deepEqual(await overrides(),{width:90,diameter:10});
  await page.locator('.parameter-form').getByRole('button',{name:'Reset',exact:true}).click();
  const reset = await preview(edited.revision,80);
  assert.deepEqual(await overrides(),{});
  await page.evaluate(()=>{window.holdNext=true;});
  await input('width').fill('110');
  const obsolete = await page.waitForFunction(()=>window.held);
  await stale(reset);
  await page.getByRole('button',{name:'Reopen original'}).click();
  await page.locator('main[data-opening="1"] input[name="/width"]').waitFor();
  assert.equal(Number(await input('width').inputValue()),80);
  assert.equal((await engine()).accepted,null);
  assert.equal(await page.locator('canvas').count(),0);
  // Pause the new reply too: no transient publication of the abandoned mesh.
  await page.evaluate(()=>{window.release(); window.holdNext=true;});
  report.obsolete = await obsolete.jsonValue();
  await page.waitForFunction(old=>window.held>old,report.obsolete);
  assert.equal((await engine()).accepted,null);
  assert.equal(await page.locator('canvas,[data-finding]').count(),0);
  await page.evaluate(()=>window.release());
  const reopened = await preview(report.obsolete,80);
  assert.deepEqual(await overrides(),{});
  // Invalidate a running job without replacing the form. A late worker
  // error must not overwrite the blocked text or its parse finding.
  await page.evaluate(()=>{window.holdNext=true;});
  await input('width').fill('120');
  await page.waitForFunction(()=>window.held);
  await input('width').fill('-');
  await page.waitForFunction(()=>{
    const e = JSON.parse(document.querySelector('main').dataset.engine);
    return e.revision>window.held;
  });
  await page.evaluate(()=>window.release(true));
  await page.waitForFunction(()=>!JSON.parse(document.querySelector('main').dataset.engine).active);
  await stale(reopened);
  assert.equal(await input('width').inputValue(),'-');
  assert.deepEqual((await engine()).diagnostics,[]);
  assert.equal(await page.locator('[data-finding="test.rejected"]').count(),0);
  await input('width').fill('100');
  await preview(reopened.revision,100);
  report.jobs = await page.evaluate(()=>window.jobs);
  assert(report.jobs.every(j=>j.kind==='display-v1'));
  assert.deepEqual(errors,[]);
  report.pass = true;
  console.log('model-forms-m2 PASS',report);
} catch (error) {
  report.failure = String(error);
  console.error(errors,await page.locator('body').innerText());
  await page.screenshot({path:`${dir}/failure.png`});
  throw error;
} finally {
  await writeFile(`${dir}/previews.json`,JSON.stringify(report,null,2)+'\n');
  await browser.close();
  server.close();
}
