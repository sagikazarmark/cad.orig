// Shared acceptance for the native launcher and the static WASM example.
import assert from 'node:assert/strict';
import {mkdir,mkdtemp,readFile,writeFile} from 'node:fs/promises';
import {pixels,serve,session} from './browser05.mjs';
import {latest} from '../web/mucad/bindings.mjs';

const interactive=process.env.HEADED==='1';
const wasm=process.env.MUCAD_WASM==='1';
await mkdir('out',{recursive:true});
const dir=process.env.RESULTS || await mkdtemp('out/model-forms-m5.');
if(process.env.RESULTS)await mkdir(dir);
const {page,browser,errors}=await session({noGpu:true});
const server=await serve(wasm?'target/mucad-0.7.1/site':`${process.env.DIST || 'dist'}/model-forms-m5`);
const url=server.root+(interactive?'/':'/?debug');
const report={browser:browser.version(),wasm,errors,requests:[],jobs:[],previews:[]};

async function check() {
  await page.waitForFunction(()=>window.microcadDescriptor || document.querySelector('[role=alert]'));
  const model=await page.evaluate(()=>window.microcadDescriptor);
  assert.equal(model?.identity.source,wasm?'mucad-wasm-0.7.1':'microcad-0.5.1');
  await writeFile(`${dir}/descriptor.json`,JSON.stringify(model,null,2)+'\n');
  const native=JSON.parse(await readFile('examples/sketch/mount.json','utf8'));
  const parameters=Object.fromEntries(native.parameters.parameters.map(p=>[p.id,p.expr]));
  const mm=id=>parameters[id].literal.value;
  const offset=parameters.x.binary.right.literal.value;
  assert.deepEqual(model.defaults,{width:mm('width'),height:mm('height'),thickness:mm('depth'),diameter:mm('dia')});
  const width=page.locator('.parameter-form input[name="/width"]');
  const preset=page.getByRole('combobox',{name:'Preset'});
  const frame=()=>page.locator('section[data-frame]').evaluate(el=>JSON.parse(el.dataset.frame).revision);
  async function sample(w,h=50,t=6,d=8) {
    const handle=await page.waitForFunction(after=>{
      const root=document.querySelector('main')?.dataset;
      const view=JSON.parse(document.querySelector('section[data-frame]')?.dataset.frame || 'null');
      return root?.current==='true' && Number(root.revision)>after && view?.revision===Number(root.revision)
        && {revision:view.revision,points:JSON.parse(root.positions)};
    },report.previews.at(-1)?.revision ?? 0);
    const {revision,points}=await handle.jsonValue();
    for(const [i,n] of [w,h,t].entries()){
      const axis=points.map(p=>p[i]);
      assert.equal(Math.min(...axis),0);
      assert.equal(Math.max(...axis),n);
    }
    const rim=points.filter(([x,y])=>x>0 && x<w && y>0 && y<h);
    assert(rim.length>12);
    const xs=rim.map(p=>p[0]);
    const center=(Math.max(...xs)+Math.min(...xs))/2;
    assert(Math.abs(w-center-offset)<1e-4);
    for(const [x,y] of rim)assert(Math.abs(Math.hypot(x-center,y-mm('y'))-d/2)<1e-4);
    const volume=Number.parseFloat(await page.locator('#volume').textContent());
    assert(Math.abs(volume-t*(w*h-Math.PI*(d/2)**2))<1);
    assert.equal(await page.locator('#stale-preview,[data-finding]').count(),0);
    report.previews.push({revision,width:w,height:h,thickness:t,diameter:d,center,offset:w-center,volume});
    return volume;
  }
  const base=await sample(80);
  if(wasm){
    assert.equal(page.workers().length,1);
    assert(page.workers()[0].url().endsWith('/mucad-worker.mjs'));
    assert(report.requests.some(path=>path.endsWith('/mucad_wasm_bg.wasm')));
    await page.context().setOffline(true);
    report.offlineRequests=[];
    page.on('request',req=>report.offlineRequests.push(req.url()));
  }
  assert.deepEqual(await page.locator('.parameter-form input').evaluateAll(nodes=>nodes.map(n=>n.name)),
    ['/width','/height','/thickness','/diameter']);
  await width.fill('100');
  assert.equal(await sample(100)-base,6000);
  report.render=await pixels(page);
  await page.screenshot({path:`${dir}/plate.png`});
  const last=await frame();
  for(const [text,code] of [['-'],['0','minimum'],['12','microcad.clearance']]){
    await width.fill(text);
    if(code)await page.locator(`[data-path="/width"] [data-finding="${code}"]`).waitFor();
    await page.locator('#stale-preview').waitFor();
    assert.equal(await frame(),last);
    assert.equal(await width.inputValue(),text);
  }
  if(wasm)report.jobs=await page.evaluate(()=>window.jobs);
  assert.deepEqual(report.jobs.map(v=>v.width),[80,100,12]);
  await page.screenshot({path:`${dir}/clearance.png`});
  await preset.selectOption({label:'Compact'});
  await sample(60,40,4,6);
  await preset.selectOption({label:'Wide'});
  await sample(100);
  await page.locator('.parameter-form').getByRole('button',{name:'Reset',exact:true}).click();
  await sample(80);
  // Hold real replies after evaluation to exercise out-of-order delivery.
  await page.evaluate(()=>{
    const call=window.microcadPreview;
    window.microcadPreview=async values=>{
      const result=await call(values);
      if([110,14].includes(values.width))
        await new Promise(resolve=>{window.release=resolve;});
      if(values.width===111)return {bytes:[0],volume:1};
      return result;
    };
  });
  for(const [held,next] of [[110,90],[14,100.125]]){
    await width.fill(String(held));
    await page.waitForFunction(()=>window.release);
    await width.fill(String(next));
    await sample(next);
    await page.evaluate(async ()=>{
      window.release();
      delete window.release;
      await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done())));
    });
    assert.equal(await frame(),report.previews.at(-1).revision);
    assert.equal(await page.locator('[data-finding],#stale-preview').count(),0);
  }
  await width.fill('111');
  await page.locator('[data-finding="microcad.preview"]').waitFor();
  await page.locator('#stale-preview').waitFor();
  assert.equal(await frame(),report.previews.at(-1).revision);
  await width.fill('100');
  await sample(100);
  await page.setViewportSize({width:375,height:812});
  await page.screenshot({path:`${dir}/mobile.png`,fullPage:true});
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  if(wasm){
    report.jobs=await page.evaluate(()=>window.jobs);
    report.discarded=await page.evaluate(()=>window.discarded);
    assert.equal(report.discarded[0],8);
    assert.deepEqual(report.offlineRequests,[]);
    assert(report.requests.every(path=>path.startsWith(server.root+'/') && !path.includes('engine-worker')));
  }else assert(report.requests.every(path=>!path.includes('worker')));
  assert.deepEqual(errors,[]);
  report.pass=true;
  console.log('model-forms-m5 PASS',report.previews);
}

try {
  if(wasm && !interactive){
    // Observe real worker traffic without providing a preview implementation.
    await page.addInitScript(()=>{
      window.jobs=[];
      window.discarded=[];
      window.Worker=class extends Worker {
        constructor(...args){
          super(...args);
          this.addEventListener('message',({data})=>{
            if(data.bytes)window.discarded.push(data.discarded);
          });
        }
        postMessage(values,...args){
          if(values!==null)window.jobs.push(values);
          super.postMessage(values,...args);
        }
      };
    });
  }else if(!wasm){
    const {openProvider}=await import('./microcad.mjs');
    const {model,render}=await openProvider(dir);
    const preview=latest(render);
    await page.addInitScript(model=>{window.microcadDescriptor=model;},model);
    await page.exposeBinding('microcadPreview',async ({frame},values)=>{
      if(frame!==page.mainFrame() || frame.url()!==url)return null;
      if(!interactive)report.jobs.push(values);
      return preview(values);
    });
  }
  page.on('request',req=>report.requests.push(req.url()));
  await page.goto(url);
  if(interactive)await page.waitForEvent('close',{timeout:0});
  else await check();
} catch(error) {
  report.failure=String(error);
  if(!page.isClosed()){
    console.error(errors,await page.locator('body').innerText());
    await page.screenshot({path:`${dir}/failure.png`});
  }
  throw error;
} finally {
  await browser.close();
  server.close();
  await writeFile(`${dir}/summary.json`,JSON.stringify(report,null,2)+'\n');
}
