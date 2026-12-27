// Shared acceptance for the native launcher and the static WASM example.
import assert from 'node:assert/strict';
import {mkdir,mkdtemp,readFile,writeFile} from 'node:fs/promises';
import {pixels,serve,session} from './browser05.mjs';
import {latest} from '../web/mucad/bindings.mjs';
import {downloadConfig,checkConfigs,changedCatalog} from './mucad-config.mjs';
import {checkStandoff} from './mucad-standoff.mjs';
import {checkSocket} from './mucad-socket.mjs';
import {checkGuide} from './mucad-guide.mjs';
import {checkSlot} from './mucad-slot.mjs';
import {checkTube} from './mucad-tube.mjs';
import {checkFrame} from './mucad-recess.mjs';
import {checkTray} from './mucad-tray.mjs';
import {checkBin} from './mucad-bin.mjs';
import {displayedMesh,restore} from './mucad-frame.mjs';
import {pin,restorePin,clearPin,paused,comparison,plateComparison} from './mucad-compare.mjs';
import {availability,step,plateHistory,historyLimit} from './mucad-history.mjs';
import {plateOverlay,overlay,overlayPath,noOverlay} from './mucad-overlay.mjs';
import {saveVariation,plateVariations,pausedVariations,confirmVariation,emptyVariations,variationLimit} from './mucad-variations.mjs';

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
  await page.waitForFunction(()=>window.microcadCatalog || window.microcadDescriptor || document.querySelector('[role=alert]'));
  const model=await page.evaluate(()=>window.microcadCatalog?.[0].descriptor ?? window.microcadDescriptor);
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
  async function sample(w,h=50,t=6,d=8,after=report.previews.at(-1)?.revision ?? 0) {
    const handle=await page.waitForFunction(after=>{
      const root=document.querySelector('main')?.dataset;
      const view=JSON.parse(document.querySelector('section[data-frame]')?.dataset.frame || 'null');
      return root?.current==='true' && Number(root.revision)>after && view?.revision===Number(root.revision)
        && {revision:view.revision,points:JSON.parse(root.positions)};
    },after);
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
  await availability(page,false,false);
  const download=page.getByRole('button',{name:'Download JSON'});
  assert.equal(await download.count(),wasm?1:0);
  assert.equal(await page.locator('#compare-config').count(),wasm?1:0);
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
  await pin(page);
  await saveVariation(page,'  Original  ');
  await width.fill('100');
  assert.equal(await sample(100)-base,6000);
  report.comparison=await plateComparison(page);
  report.render=await pixels(page);
  await page.screenshot({path:`${dir}/plate.png`});
  report.overlay=await plateOverlay(page,dir,report.previews);
  const last=await frame();
  for(const [text,code] of [['-'],['0','minimum'],['12','microcad.clearance']]){
    await width.fill(text);
    if(code)await page.locator(`[data-path="/width"] [data-finding="${code}"]`).waitFor();
    await page.locator('#stale-preview').waitFor();
    await paused(page);
    await pausedVariations(page,'Original');
    await availability(page,false,false);
    assert.equal(await frame(),last);
    assert.equal(await width.inputValue(),text);
    if(wasm){
      assert(await download.isDisabled());
      assert(await page.locator('#compare-config').isDisabled());
    }
  }
  if(wasm)report.jobs=await page.evaluate(()=>window.jobs);
  assert.deepEqual(report.jobs.map(v=>v.width),[80,100,12]);
  await page.screenshot({path:`${dir}/clearance.png`});
  report.restores=[await restore(page)];
  await overlayPath(page);
  await plateComparison(page);
  assert.equal(await width.inputValue(),'100');
  if(wasm)assert(await download.isEnabled());
  await width.fill('-');
  await page.locator('input[name="/height"]').fill('65');
  report.restores.push(await restore(page));
  assert.equal(await width.inputValue(),'100');
  assert.equal(await page.locator('input[name="/height"]').inputValue(),'50');
  report.history=await plateHistory(page,dir,report.previews);
  await overlayPath(page);
  report.variations=await plateVariations(page,dir,report.previews);
  if(!wasm)assert.deepEqual(report.jobs.map(v=>v.width),[80,100,12]);
  await pin(page,true);
  await preset.selectOption({label:'Compact'});
  await sample(60,40,4,6);
  const compact=await comparison(page);
  assert.deepEqual(compact.measures.map(row=>row[2]),['-40.00','-10.00','-2.00','-20211.81']);
  assert.equal(compact.changes.length,4);
  await page.screenshot({path:`${dir}/comparison.png`});
  const restored=await restorePin(page);
  assert.equal(restored,report.previews[1].revision);
  assert.deepEqual(await page.locator('.parameter-form input').evaluateAll(nodes=>nodes.map(n=>n.value)),
    ['100','50','6','8']);
  await step(page,'Undo',report.previews.at(-1).revision);
  assert.deepEqual(await comparison(page),compact);
  if(!wasm)assert.deepEqual(report.jobs.map(v=>v.width),[80,100,12,60]);
  await preset.selectOption({label:'Wide'});
  await sample(100);
  await availability(page,true,false);
  assert.deepEqual((await comparison(page)).changes,[]);
  await clearPin(page);
  await page.locator('.parameter-form').getByRole('button',{name:'Reset',exact:true}).click();
  await sample(80);
  await step(page,'Undo',report.previews.at(-2).revision);
  assert.equal(await width.inputValue(),'100');
  await step(page,'Redo',report.previews.at(-1).revision);
  assert.equal(await width.inputValue(),'80');
  await pin(page);
  await saveVariation(page,'Default plate');
  await overlay(page,true);
  // Hold real replies after evaluation to exercise out-of-order delivery.
  await page.evaluate(()=>{
    const call=window.microcadPreview;
    window.microcadPreview=async (values,id)=>{
      const result=await call(values,id);
      if((id==='mount' && [110,14].includes(values.width)) || (id==='tube' && values.wall===4.5)
        || (id==='bin' && values.height===32))
        await new Promise(resolve=>{window.release=resolve;});
      if(id==='mount' && values.width===111)return {bytes:[0],volume:1};
      return result;
    };
  });
  for(const [held,next] of [[110,90],[14,100.125]]){
    await width.fill(String(held));
    await page.waitForFunction(()=>window.release);
    await paused(page);
    await pausedVariations(page,'Default plate');
    await availability(page,false,false);
    assert.equal(await page.getByRole('button',{name:'Restore last valid'}).count(),0);
    if(wasm)assert(await download.isDisabled());
    await width.fill(String(next));
    await sample(next);
    await page.evaluate(async ()=>{
      window.release();
      delete window.release;
      await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done())));
    });
    assert.equal(await frame(),report.previews.at(-1).revision);
    assert.deepEqual((await comparison(page)).changes,[['Plate width',`80 mm → ${next} mm`]]);
    assert.equal(await page.locator('[data-finding],#stale-preview').count(),0);
  }
  if(wasm)await downloadConfig(page,dir,'mount',{width:100.125,height:50,thickness:6,diameter:8});
  await width.fill('111');
  await page.locator('[data-finding="microcad.preview"]').waitFor();
  await page.locator('#stale-preview').waitFor();
  assert.equal(await frame(),report.previews.at(-1).revision);
  report.restores.push(await restore(page));
  assert.equal(await width.inputValue(),'100.125');
  // An older successful reply must not replace the recovered form.
  await width.fill('110');
  await page.waitForFunction(()=>window.release);
  await width.fill('-');
  report.restores.push(await restore(page));
  await page.evaluate(async ()=>{
    window.release();delete window.release;
    await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done())));
  });
  assert.equal(await width.inputValue(),'100.125');
  assert.equal(await frame(),report.previews.at(-1).revision);
  await width.fill('100');
  await sample(100);
  if(wasm){
    const models=page.getByRole('combobox',{name:'Model',exact:true});
    const registry=await page.evaluate(()=>window.microcadCatalog.map(entry=>entry.descriptor));
    assert(registry.some(m=>m.identity.id==='spacer'));
    assert(registry.every(m=>!('source' in m) && !m.description.startsWith('///')));
    await writeFile(`${dir}/descriptors.json`,JSON.stringify(registry,null,2)+'\n');
    const bore=page.locator('input[name="/bore"]');
    report.spacers=[];
    async function spacer(outer,bore,length){
      const {revision,points}=await displayedMesh(page,'spacer',report.spacers.at(-1)?.revision);
      const radii=points.map(([x,y])=>Math.hypot(x,y));
      assert(Math.abs(Math.max(...radii)-outer/2)<1e-4);
      assert(Math.abs(Math.min(...radii)-bore/2)<1e-4);
      const z=points.map(p=>p[2]);
      assert.equal(Math.max(...z)-Math.min(...z),length);
      const volume=Number.parseFloat(await page.locator('#volume').textContent());
      assert(Math.abs(volume-Math.PI/4*(outer**2-bore**2)*length)<2);
      const triangles=Number(await page.locator('dt:has-text("Triangles") + dd').textContent());
      report.spacers.push({revision,outer,bore,length,volume,triangles});
    }
    // Both editors begin with revision 1. Complete a plate job only after
    // a different model's first frame has been accepted.
    await width.fill('110');
    await page.waitForFunction(()=>window.release);
    const switchModel=()=>models.selectOption({label:'Tubular spacer'});
    await confirmVariation(page,switchModel,false);
    assert.equal(await models.locator('option:checked').innerText(),'Mounting plate');
    assert.equal(await width.inputValue(),'110');
    await confirmVariation(page,switchModel,true);
    await spacer(20,8,12);
    await noOverlay(page);
    await emptyVariations(page);
    await availability(page,false,false);
    assert.equal(await page.getByRole('button',{name:'Clear pin'}).count(),0);
    await page.evaluate(()=>{window.release();delete window.release;});
    assert.deepEqual(await page.locator('.parameter-form input').evaluateAll(nodes=>nodes.map(n=>n.name)),
      ['/length','/outer','/bore']);
    assert.equal(await page.locator('[data-finding],#stale-preview').count(),0);
    await bore.fill('21');
    await page.locator('[data-path="/bore"] [data-finding="microcad.clearance"]').waitFor();
    assert.equal(await frame(),report.spacers[0].revision);
    await preset.selectOption({label:'Long'});
    await spacer(24,10,16);
    await page.screenshot({path:`${dir}/spacer.png`});
    await bore.fill('12');
    await spacer(24,12,16);
    await bore.fill('22');
    await spacer(24,22,16);
    assert.equal(report.spacers.at(-1).triangles,2048);
    await downloadConfig(page,dir,'spacer',{outer:24,bore:22,length:16});
    await bore.fill('-');
    await page.locator('#stale-preview').waitFor();
    report.standoffs=await checkStandoff(page,dir);
    report.sockets=await checkSocket(page,dir);
    report.guides=await checkGuide(page,dir);
    report.slots=await checkSlot(page,dir);
    report.tubes=await checkTube(page,dir);
    report.frames=await checkFrame(page,dir);
    report.trays=await checkTray(page,dir);
    report.bins=await checkBin(page,dir);
    await models.selectOption({label:'Mounting plate'});
    await page.locator('[data-model="mount"]').waitFor();
    assert.equal(await page.locator('#derived-dimensions').count(),0);
    assert.equal(await page.getByRole('form',{name:'Size by capacity'}).count(),0);
    await sample(80,50,6,8,0);
    assert.equal(await width.inputValue(),'80');
    assert.equal(await bore.count(),0);
    report.configurations=await checkConfigs(page,dir,sample);
    report.history.limit=await historyLimit(page);
    report.variations.limit=await variationLimit(page,report.configurations.middle);
    assert.equal(page.workers().length,1);
  }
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
          if(values!==null)window.jobs.push({id:values.id,revision:values.revision,...values.values});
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
  else {
    await check();
    if(wasm){
      await changedCatalog(browser,url,dir);
      report.configurations.freshProfile=true;
      report.configurations.changedDefinitionRejected=true;
    }
    report.pass=true;
    console.log('model-forms-m5 PASS',report.previews);
  }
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
