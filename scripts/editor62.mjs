// Black box. Input only via rendered controls; debug attributes are read-only.
import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const root=process.argv[2], mode=process.argv[3]||'slice';
fs.mkdirSync(root,{recursive:true});
const server=await serve(process.env.DIST||'dist');
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const context=await browser.newContext({viewport:{width:1440,height:960}});
await context.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
let p;
const loc=s=>p.locator(s);
const button=name=>p.getByRole('button',{name,exact:true});
const click=async l=>l.click();
const press=id=>click(loc('#'+id));
const fill=(id,x)=>loc('#'+id).fill(String(x));
const engine=()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
const ready=()=>p.waitForFunction(()=>JSON.parse(document.querySelector('main')?.dataset.engine||'{}').can_export);
const saved=()=>p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally');
async function open(route=''){
  await p?.close();
  p=await context.newPage();
  p.on('dialog',d=>d.accept(d.defaultValue()));
  p.on('pageerror',e=>console.error(e.message.slice(0,200)));
  p.on('console',m=>{if(m.type()==='error')console.error(m.text().slice(0,200));});
  p.setDefaultTimeout(7500);
  await p.goto(server.root+'/studio/?parts&debug'+route);
  await loc('#projects').waitFor();
}
async function download(id,file){
  const [dl]=await Promise.all([p.waitForEvent('download'),press(id)]);
  await dl.saveAs(root+'/'+file);
}
async function saveLocal(){
  await press('projects');
  await click(button('New local project'));
  await saved();
  await press('close-projects');
  await ready();
}
async function apply(){
  await press('part-apply');
  await ready();
}
async function make(kind,fields){
  await click(button(kind));
  for(const [k,v] of Object.entries(fields))await fill('dim-'+k,v);
  await apply();
}
async function files(name){
  await loc('#target').selectOption('root');
  for(const ext of ['step','stl','3mf']){
    await loc('#format').selectOption(ext);
    await download('export',name+'.'+ext);
    await ready();
  }
}
async function slice(){
  await open('&new');
  await make('Box',{width:'48mm',depth:'32mm',height:'5mm'});
  await press('row-p3');
  await fill('part-text','6mm');
  await apply();
  await saveLocal();
  await open();
  await saved();await ready();
  assert.equal((await engine()).manifest.parts[0].volume_mm3,9216);
  await files('box');
}
try{
  if(mode==='slice')await slice();
  else throw Error(mode);
  console.log(mode,browser.version(),'passed');
}catch(e){
  console.error((await loc('body').innerText()).slice(0,1500));
  await p.screenshot({path:root+'/error.png'});
  throw e;
}finally{await browser.close();server.close();}
