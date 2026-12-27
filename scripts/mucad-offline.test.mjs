// Run after the HTTP acceptance suite. No server, injected app scripts or
// cached profile: only the HTML and user-selected configurations cross over.
import assert from 'node:assert/strict';
import {copyFile,mkdir,mkdtemp,readFile,rm,stat,writeFile} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';
import {chromium} from 'playwright';
import {args,pixels} from './browser05.mjs';
import {downloadConfig} from './mucad-config.mjs';
import {standoff} from './mucad-standoff.mjs';
import {socket} from './mucad-socket.mjs';
import {guide} from './mucad-guide.mjs';
import {slot} from './mucad-slot.mjs';
import {tube} from './mucad-tube.mjs';
import {frame} from './mucad-recess.mjs';
import {tray} from './mucad-tray.mjs';
import {restore} from './mucad-frame.mjs';
import {pin,paused,plateComparison,compareFile,comparison,restorePin} from './mucad-compare.mjs';
import {availability,step} from './mucad-history.mjs';
import {overlay,overlayPath,noOverlay} from './mucad-overlay.mjs';
import {saveVariation,applyVariation,pinVariation,emptyVariations,confirmVariation} from './mucad-variations.mjs';

const run=process.argv[2];
assert(run,'Supply the M5 WASM results directory');
const dir=`${run}/offline`;
await mkdir(dir);
const root='target/mucad-0.7.1';
const isolated=await mkdtemp(`${root}/cold-`);
const file=`${isolated}/µcad preview.html`;
const url=pathToFileURL(file).href+'?debug';
const report={loads:[],plates:[],errors:[],unexpectedRequests:[]};
const failWorker=worker=>worker.evaluate(()=>{
  self.onmessage=()=>self.postMessage({error:'simulated worker failure'});
});

async function plate(page,width){
  const ready=await page.waitForFunction(w=>{
    const root=document.querySelector('main')?.dataset;
    const view=JSON.parse(document.querySelector('section[data-frame]')?.dataset.frame || 'null');
    if(root?.current!=='true' || view?.revision!==Number(root.revision))return false;
    const points=JSON.parse(root.positions);
    return Math.max(...points.map(p=>p[0]))===w && points;
  },width);
  const points=await ready.jsonValue();
  const rim=points.filter(([x,y])=>x>0 && x<width && y>0 && y<50);
  assert(rim.length>12);
  const xs=rim.map(p=>p[0]);
  const center=(Math.min(...xs)+Math.max(...xs))/2;
  assert(Math.abs(width-center-12)<1e-4);
  for(const [x,y] of rim)assert(Math.abs(Math.hypot(x-center,y-15)-4)<1e-4);
  const volume=parseFloat(await page.locator('#volume').textContent());
  assert(Math.abs(volume-6*(width*50-Math.PI*16))<1);
  report.plates.push({width,center,volume});
  return volume;
}

async function launch(test){
  const browser=await chromium.launch({executablePath:process.env.CHROME,args});
  report.browser=browser.version();
  try {
    const page=await browser.newPage({offline:true,serviceWorkers:'block'});
    page.setDefaultTimeout(20000);
    page.context().on('request',req=>{
      if(req.url()!==url && !req.url().startsWith('blob:'))report.unexpectedRequests.push(req.url());
    });
    page.on('pageerror',err=>report.errors.push(String(err)));
    page.on('console',message=>{
      if(message.type()!=='error')return;
      if(message.text()==='µcad preview failed: simulated worker failure')report.failureObserved=true;
      else report.errors.push(message.text());
    });
    const start=performance.now();
    await page.goto(url);
    const base=await plate(page,80);
    report.loads.push({firstPreviewMs:Math.round(performance.now()-start)});
    await test(page,base);
    assert.deepEqual(report.unexpectedRequests,[]);
    assert.deepEqual(report.errors,[]);
  } finally {await browser.close();}
}

try {
  await copyFile(`${root}/mucad-preview.html`,file);
  report.bytes=(await stat(file)).size;
  await launch(async (page,base)=>{
    const width=page.locator('input[name="/width"]');
    await pin(page);
    const baseRevision=await saveVariation(page,'Base');
    await width.fill('100');
    assert.equal(await plate(page,100)-base,6000);
    report.comparison=await plateComparison(page);
    report.render=await pixels(page);
    await downloadConfig(page,dir,'mount',{width:100,height:50,thickness:6,diameter:8});
    await page.screenshot({path:`${dir}/plate.png`});
    // Trip the real provider's termination path, then rebuild from the
    // embedded assets in a new worker. The old mesh stays visible meanwhile.
    const [old]=page.workers();
    await failWorker(old);
    await width.fill('99');
    await page.locator('[data-finding="microcad.preview"]').waitFor();
    await paused(page);
    assert.equal(await page.locator('#volume').textContent(),'29698.89 mm³');
    assert(await page.getByRole('button',{name:'Download JSON'}).isDisabled());
    report.restoredWithoutWorker=await restore(page);
    await plateComparison(page);
    assert.equal(await width.inputValue(),'100');
    assert.equal(page.workers().length,0);
    await plate(page,100);
    await step(page,'Undo',1);
    await plate(page,80);
    await downloadConfig(page,dir,'mount',{width:80,height:50,thickness:6,diameter:8});
    await step(page,'Redo',report.restoredWithoutWorker.revision);
    await plate(page,100);
    assert.equal(page.workers().length,0);
    report.historyWithoutWorker=true;
    assert.equal(await restorePin(page),1);
    await plate(page,80);
    await step(page,'Undo',report.restoredWithoutWorker.revision);
    await plate(page,100);
    assert.equal(page.workers().length,0);
    report.pinWithoutWorker=true;
    const wide=await saveVariation(page,'Wide');
    await pinVariation(page,'Wide');
    await applyVariation(page,'Base',baseRevision);
    await plate(page,80);
    await overlay(page,true);
    const wideOutline=await overlayPath(page);
    assert.deepEqual((await comparison(page)).changes,[['Plate width','100 mm → 80 mm']]);
    await applyVariation(page,'Wide',wide);
    await plate(page,100);
    assert.notEqual(await overlayPath(page),wideOutline);
    report.overlayWithoutWorker=true;
    assert.equal(page.workers().length,0);
    report.variationsWithoutWorker=true;
    await downloadConfig(page,dir,'mount',{width:100,height:50,thickness:6,diameter:8});
    const next=page.waitForEvent('worker');
    await width.fill('90');
    assert.notEqual(await next,old);
    await plate(page,90);
    assert(report.failureObserved);
    report.workerRecovered=true;
    // A failed comparison must leave both the old pin and the edited design
    // available. Check the actual download while the compiler is stopped.
    const previous=await comparison(page);
    await failWorker(await next);
    await compareFile(page,`${dir}/mount.mucad-config.json`,/preview failed/);
    assert.deepEqual(await comparison(page),previous);
    assert.equal(page.workers().length,0);
    await mkdir(`${dir}/compared`);
    await downloadConfig(page,`${dir}/compared`,'mount',{width:90,height:50,thickness:6,diameter:8});
    await compareFile(page,`${dir}/mount.mucad-config.json`);
    assert.deepEqual((await comparison(page)).changes,[['Plate width','100 mm → 90 mm']]);
    report.comparisonRecovered=true;
    await page.reload();
    await plate(page,80);
    await noOverlay(page);
    await emptyVariations(page);
    await availability(page,false,false);
    assert.equal(await page.getByRole('button',{name:'Clear pin'}).count(),0);
    await page.setInputFiles('#open-config',`${run}/runtime/spacer.mucad-config.json`);
    await page.locator('main[data-current="true"] [data-model="spacer"]').waitFor();
    assert.equal(await page.locator('input[name="/bore"]').inputValue(),'22');
    assert.equal(await page.locator('#volume').textContent(),'1155.99 mm³');
    report.reloadedSpacer=true;
    await page.setInputFiles('#open-config',`${run}/runtime/standoff.mucad-config.json`);
    const solid={sides:3,radius:6,height:12,drilled:false};
    report.reloadedStandoff=await standoff(page,solid);
    const triangle=await saveVariation(page,'Solid <3> & µ');
    await page.getByRole('combobox',{name:'Preset'}).selectOption({label:'Drilled octagon'});
    await standoff(page,{sides:8,radius:12,height:20,drilled:true},triangle);
    await applyVariation(page,'Solid <3> & µ',triangle);
    assert.deepEqual(await standoff(page,solid),report.reloadedStandoff);
    await confirmVariation(page,()=>page.setInputFiles('#open-config',`${run}/runtime/slot.mucad-config.json`),true);
    const clockwise={angle:-45,length:36,width:6,thickness:5};
    report.reloadedSlot=await slot(page,clockwise);
    await saveVariation(page,'Clockwise');
    await page.getByRole('slider',{name:'Slot angle slider'}).press('ArrowRight');
    report.adjustedSlot=await slot(page,{...clockwise,angle:-44.5},report.reloadedSlot.revision);
    await compareFile(page,`${run}/runtime/slot.mucad-config.json`);
    const diff=await comparison(page);
    assert.deepEqual(diff.changes,[['Slot angle','-45° → -44.5°']]);
    assert(diff.measures.every(row=>row[2]==='0.00'));
    await overlay(page,true);
    const slotOutline=await overlayPath(page);
    await failWorker(page.workers()[0]);
    await compareFile(page,`${run}/runtime/slot.mucad-config.json`,/preview failed/);
    assert.equal(await overlayPath(page),slotOutline);
    const restored=await restorePin(page);
    assert.notEqual(restored,report.reloadedSlot.revision);
    report.restoredFilePin=await slot(page,clockwise);
    assert.equal(await page.getByRole('slider',{name:'Slot angle slider'}).getAttribute('aria-valuenow'),'-45');
    await downloadConfig(page,dir,'slot',clockwise);
    await step(page,'Undo',report.adjustedSlot.revision);
    await slot(page,{...clockwise,angle:-44.5});
    await applyVariation(page,'Clockwise',report.reloadedSlot.revision);
    await slot(page,clockwise);
    await overlay(page,false);
    assert.equal(page.workers().length,0);
  });
  await launch(async page=>{
    await compareFile(page,`${dir}/mount.mucad-config.json`);
    await overlay(page,true);
    report.comparedFile=await comparison(page);
    assert.deepEqual(report.comparedFile.changes,[['Plate width','100 mm → 80 mm']]);
    assert.deepEqual(report.comparedFile.measures.at(-1),['Volume (mm³)','29698.89','-6000.00']);
    await plate(page,80);
    await availability(page,false,false);
    const imported=await restorePin(page);
    await plate(page,100);
    await step(page,'Undo',1);
    await plate(page,80);
    await step(page,'Redo',imported);
    await plate(page,100);
    await step(page,'Undo',1);
    // Saving a variation protects even an otherwise clean editor.
    await saveVariation(page,'Default');
    const open=()=>page.setInputFiles('#open-config',`${dir}/mount.mucad-config.json`);
    await confirmVariation(page,open,false);
    await page.locator('#config-message').waitFor({state:'detached'});
    await availability(page,false,true);
    await confirmVariation(page,open,true);
    await plate(page,100);
    await noOverlay(page);
    await emptyVariations(page);
    assert.equal(await page.locator('#pinned-file').count(),0);
    await page.setInputFiles('#open-config',`${run}/runtime/mount.mucad-config.json`);
    await plate(page,100.125);
    const saved=JSON.parse(await readFile(`${dir}/mount.mucad-config.json`,'utf8'));
    const served=JSON.parse(await readFile(`${run}/runtime/mount.mucad-config.json`,'utf8'));
    assert.equal(saved.definition,served.definition);
    await page.setInputFiles('#open-config',`${run}/runtime/socket.mucad-config.json`);
    const square={profile:'Square',size:12,outer:22,height:16};
    report.reloadedSocket=await socket(page,square);
    const deep=await saveVariation(page,'Deep square');
    await page.locator('select[name="/profile"]').selectOption({label:'Round'});
    await socket(page,{...square,profile:'Round'},deep);
    await applyVariation(page,'Deep square',deep);
    assert.deepEqual(await socket(page,square),report.reloadedSocket);
    await confirmVariation(page,()=>page.setInputFiles('#open-config',`${run}/runtime/guide.mucad-config.json`),true);
    const single={length:60,height:10,diameter:6,paired:false,pitch:37.5};
    report.reloadedGuide=await guide(page,single);
    await page.locator('input[name="/paired"]').check();
    report.restoredPair=await guide(page,{...single,paired:true},report.reloadedGuide.revision);
    await confirmVariation(page,()=>page.setInputFiles('#open-config',`${run}/runtime/tube.mucad-config.json`),true,/current edits/);
    const tubeValues={outer:20,wall:3.125,length:40};
    report.reloadedTube=await tube(page,tubeValues);
    const savedTube=await saveVariation(page,'Original tube');
    await page.locator('input[name="/outer"]').fill('24');
    report.widerTube=await tube(page,{...tubeValues,outer:24},savedTube);
    await applyVariation(page,'Original tube',savedTube);
    await tube(page,tubeValues);
    await downloadConfig(page,dir,'tube',tubeValues);
    await confirmVariation(page,()=>page.setInputFiles('#open-config',`${run}/runtime/frame.mucad-config.json`),true);
    const frameValues={outer:60,rim:8,ledge:5.125};
    report.reloadedFrame=await frame(page,frameValues);
    const savedFrame=await saveVariation(page,'Original frame');
    const rim=page.locator('input[name="/rim"]');
    await rim.fill('6');
    report.narrowRim=await frame(page,{...frameValues,rim:6},savedFrame);
    await failWorker(page.workers()[0]);
    await rim.fill('5');
    await page.locator('[data-finding="microcad.preview"]').waitFor();
    assert.deepEqual(await page.locator('#derived-dimensions output').allTextContents(),['—','—']);
    await restore(page);
    await frame(page,{...frameValues,rim:6});
    await applyVariation(page,'Original frame',savedFrame);
    await frame(page,frameValues);
    await downloadConfig(page,dir,'frame',frameValues);
    assert.equal(page.workers().length,0);
    await confirmVariation(page,()=>page.setInputFiles('#open-config',`${run}/runtime/tray.mucad-config.json`),true);
    const trayValues={width:80,depth:50,wall:5.125};
    report.reloadedTray=await tray(page,trayValues);
    await pin(page);
    await page.locator('input[name="/depth"]').fill('60');
    report.deeperTray=await tray(page,{...trayValues,depth:60},report.reloadedTray.revision);
    assert.deepEqual((await comparison(page)).changes,[
      ['Outside depth','50 mm → 60 mm'],['Inside depth','39.75 mm → 49.75 mm'],
      ['Floor area','2772.5625 mm² → 3470.0625 mm²'],
    ]);
    await failWorker(page.workers()[0]);
    await page.locator('input[name="/depth"]').fill('61');
    await page.locator('[data-finding="microcad.preview"]').waitFor();
    await restore(page);
    await restorePin(page);
    await tray(page,trayValues);
    await downloadConfig(page,dir,'tray',trayValues);
    assert.equal(page.workers().length,0);
    report.freshBrowser=true;
  });
  report.pass=true;
  console.log('µcad offline PASS',report.bytes,'bytes',report.loads);
} finally {
  await rm(isolated,{recursive:true});
  await writeFile(`${dir}/summary.json`,JSON.stringify(report,null,2)+'\n');
}
