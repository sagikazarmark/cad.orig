// Real revision conflict on a local project, two tabs, one origin.
import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const [out,part]=process.argv.slice(2);
const server=await serve(process.env.DIST||'dist');
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const context=await browser.newContext({viewport:{width:1440,height:960}});
await context.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
const errors=[];
const open=async(route='')=>{
  const p=await context.newPage();
  p.setDefaultTimeout(15000);
  p.on('dialog',d=>d.accept(d.defaultValue()));
  p.on('pageerror',e=>errors.push(String(e)));
  await p.goto(server.root+'/cad-studio/?parts&debug'+route);
  await p.locator('#export:enabled').waitFor();
  return p;
};
const saved=p=>p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally');
const button=(p,name)=>p.getByRole('button',{name,exact:true});
const preview=async(p,width)=>{
  await p.click('#edit-component');await p.click('#shared-edit');
  await p.fill('#component-p1',width+'mm');await p.click('#preview-component');
  await p.locator('#confirm-component:enabled').waitFor();
  assert(await p.isDisabled('#prepare'));
};
const volume=p=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine).manifest.parts[0].volume_mm3);
let a,b;
try{
  a=await open('&model=solid-part');
  await a.setInputFiles('#import',part);await a.locator('#edit-component:enabled').waitFor();
  await a.click('#projects');await button(a,'New local project').click();await saved(a);
  await a.click('#close-projects');
  await a.click('#prepare');await a.click('#arrange');await a.click('#save-plan');
  await saved(a);await button(a,'← Design').click();
  await preview(a,149);await a.click('#confirm-component');await saved(a);
  await a.click('#prepare');await button(a,'Review and reconcile').waitFor();
  assert(await a.isDisabled('#export-plate'));
  await button(a,'← Design').click();
  await button(a,'Undo').click();await saved(a);
  await a.click('#prepare');await button(a,'Review and reconcile').waitFor();
  assert(await a.isDisabled('#export-plate'));
  await button(a,'← Design').click();
  b=await open();await saved(b);
  await preview(a,145);await preview(b,148);
  await b.click('#confirm-component');await b.locator('#export:enabled').waitFor();await saved(b);
  await a.click('#confirm-component');
  await a.getByText(/Conflict/).first().waitFor();
  await a.click('#projects');await button(a,'Save as copy').click();await saved(a);
  await a.click('#close-projects');await a.locator('#export:enabled').waitFor();
  const copy=await volume(a),winner=await volume(b);
  assert(Math.abs(winner-110462.126849)<.001);
  assert(Math.abs(copy-108122.126849)<.001);
  assert.deepEqual(errors,[]);
  fs.writeFileSync(out,JSON.stringify({errors,copy,winner,stalePlan:['confirm','undo']}));
}catch(e){if(a)console.error(errors,(await a.locator('body').innerText()).slice(0,1200));throw e;}
finally{await browser.close();server.close();}
