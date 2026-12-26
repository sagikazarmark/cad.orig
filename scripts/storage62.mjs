// On-disk, synthetic, same-origin restart and rollback. Observe only via UI
// and downloaded backups. No profile contents are copied into the archive.
import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import {resolve} from 'node:path';
import fs from 'node:fs';

const root=resolve(process.argv[2]),dist=resolve(process.env.DIST||'dist');
fs.mkdirSync(root,{recursive:true});
const profile=fs.mkdtempSync(root+'/restart-');
const server=await serve(dist,{'Cache-Control':'no-store'});
let context,p;
const button=name=>p.getByRole('button',{name,exact:true});
const saved=()=>p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally');
const ready=()=>p.locator('#export:enabled').waitFor();
const click=id=>p.locator('#'+id).click();
const volume=()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine).manifest.parts[0].volume_mm3);
const rev=()=>p.locator('.inputs').getAttribute('data-revision');
async function start(route,previous){
  // Only the optional preserved M6.1 reader uses its historical entry point.
  const folder=previous?resolve(previous):dist;
  const app=previous?'studio':'cad-studio';
  await context?.close();
  context=await chromium.launchPersistentContext(profile,{executablePath:process.env.CHROME,args,
    viewport:{width:1280,height:840}});
  p=await context.newPage();
  p.on('dialog',d=>d.accept(d.defaultValue()));
  await p.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
  await p.route('**/*',r=>{
    const url=new URL(r.request().url());
    const file=resolve(folder,'.'+url.pathname+(url.pathname.endsWith('/')?'index.html':''));
    if(url.origin!==server.root||!file.startsWith(folder+'/')||!fs.existsSync(file))return r.abort();
    return r.fulfill({path:file,headers:{'Cache-Control':'no-store'}});
  });
  await p.goto(`${server.root}/${app}/?debug${route}`);
  if(route.includes('&new')||previous)return;
  await saved();await ready();
}
async function backup(){
  await click('projects');
  const [file]=await Promise.all([p.waitForEvent('download'),click('backup')]);
  const data=JSON.parse(fs.readFileSync(await file.path()));
  await click('close-projects');
  return data;
}
try{
  await start('&parts&new');
  // Smoke the ordinary entry point on a separate tab with no diagnostics.
  const plain=await context.newPage();
  await plain.setViewportSize({width:390,height:844});
  await plain.goto(server.root+'/cad-studio/?parts&new');
  await plain.getByRole('button',{name:'Cylinder',exact:true}).click();
  await plain.locator('#part-apply').click();
  await plain.locator('#show-export').click();
  await plain.locator('#export:enabled').waitFor();
  await plain.locator('#theme').click();
  await plain.locator('#show-history').click();
  await plain.locator('#row-p1').click();
  await plain.locator('#part-text').fill('12mm');
  await plain.locator('#part-apply').click();
  await plain.locator('#show-export').click();
  await plain.locator('#export:enabled').waitFor();
  assert.equal(await plain.locator('main').getAttribute('data-engine'),'');
  assert.equal(await plain.locator('.inputs').getAttribute('data-command'),'');
  const [source]=await Promise.all([plain.waitForEvent('download'),plain.locator('#save').click()]);
  const design=JSON.parse(fs.readFileSync(await source.path()));
  assert.equal(design.model_version,2);
  assert.equal(design.parameters.parameters[0].expr.literal.value,12);
  assert.equal(design.parameters.history.length,1);
  await plain.close();
  await button('Box').click();await click('part-apply');await ready();
  await click('projects');await button('New local project').click();await saved();await click('close-projects');
  await click('row-p1');
  const field=p.locator('#part-text');
  await field.press('Control+a');await p.keyboard.type('54mm');await field.press('Control+z');
  assert.notEqual(await field.inputValue(),'54mm');
  assert.equal(await rev(),'0');
  await p.keyboard.press('Escape');
  assert.equal(await field.inputValue(),'40.0mm');
  await field.press('Control+a');
  const cdp=await context.newCDPSession(p);
  await cdp.send('Input.imeSetComposition',{text:'52mm',selectionStart:4,selectionEnd:4});
  assert.equal(await rev(),'0');assert(await p.locator('#export').isDisabled());
  await cdp.send('Input.insertText',{text:'52mm'});
  await field.press('Enter');await ready();await saved();
  assert.equal(await rev(),'1');
  assert(Math.abs(await volume()-7800)<.001);
  await click('row-p1');await p.keyboard.press('Control+z');await ready();await saved();
  assert.equal(await rev(),'2');assert(Math.abs(await volume()-6000)<.001);
  await p.keyboard.press('Control+Shift+z');await ready();await saved();
  assert.equal(await rev(),'3');
  await click('new-part');await button('Cylinder').click();await click('part-cancel');await click('part-cancel');
  await ready();assert.equal(await rev(),'3');
  assert(Math.abs(await volume()-7800)<.001);
  await click('prepare');await click('arrange');await click('save-plan');await saved();
  await button('← Design').click();
  const original=await backup();
  assert.equal(original.project_version,2);
  assert.equal(original.documents[0].design.model_version,2);
  await start('',process.env.READER_DIST);
  if(process.env.READER_DIST){
    // The preserved M6.1 reader only knows solid-part v1.
    await ready();
    if(!await p.locator('#library').count())await click('projects');
    await p.getByText(/\/documents\/0\/design\/model_version: model\.version/).first().waitFor();
    assert.equal(await p.locator('#backup:enabled').count(),0);
  }else{
    await p.getByText(/Read-only preview/).waitFor();
    assert.equal(await p.locator('#new-part').count(),0);
    assert.deepEqual(await backup(),original);
  }
  await start('&parts');
  assert.deepEqual(await backup(),original);
  assert.equal(await rev(),'0');assert(await p.locator('#part-undo').isDisabled());
  await click('prepare');await p.locator('#export-plate:enabled').waitFor();await button('← Design').click();
  await click('projects');
  for(let i=2;i<=8;i++){
    await button('Duplicate document').click();
    await p.locator('[data-document]').nth(i-1).waitFor();await saved();
  }
  await click('close-projects');await ready();
  const full=await backup();
  await click('new-part');await button('Cylinder').click();await click('part-apply');
  await p.locator('.output [role=alert]').first().waitFor();
  assert(await p.locator('#part-apply').isVisible());
  await click('part-cancel');await click('part-cancel');await ready();
  assert.deepEqual(await backup(),full);
  await start('&parts');assert.deepEqual(await backup(),full);
  const result={processes:4,reader:process.env.READER_DIST?'previous refused v2':'current without flag',
    noDebugDiameter:12,preservedPlan:true,ime:'52mm',volume:await volume(),documents:full.documents.length,overflow:'rejected, unchanged'};
  console.log(result);
  fs.writeFileSync(root+'/restart.json',JSON.stringify(result,null,2));
}finally{
  await context?.close();server.close();
}
