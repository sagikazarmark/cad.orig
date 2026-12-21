// Trusted local fixtures only. Every invocation creates a disposable profile.
import {chromium} from 'playwright';
import {serve,args} from './browser05.mjs';
import {observe} from './gestures3.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';

const mode=process.argv[2]||'tour', root=resolve(process.env.RESULTS||fs.mkdtempSync('out/grid5-'));
fs.mkdirSync(root,{recursive:true});
const profile=fs.mkdtempSync(`${root}/profile-`), dist=resolve(process.argv[3]||'dist');
const server=await serve(dist,{'Cache-Control':'no-store'});
const errors=[],samples=[],names=[];
let context,p;
const button=name=>p.getByRole('button',{name,exact:true});
const click=name=>button(name).click();
const engine=()=>p.evaluate(()=>probe.engine());
const ready=()=>p.waitForFunction(()=>probe.engine()?.can_export && probe.frames()[0]?.revision===probe.engine().accepted);
const saved=()=>p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally');
const open=async()=>{if(!await p.locator('#library').count())await p.click('#projects');};
const close=async()=>{if(await p.locator('#library').count())await p.click('#close-projects');};
const read=path=>JSON.parse(fs.readFileSync(path));
const write=()=>fs.writeFileSync(`${root}/grid-${mode}.json`,JSON.stringify(samples,null,1)+'\n');
async function start(route='?debug',base=false,restart=true){
  if(restart){
    if(context)await context.close();
    context=await chromium.launchPersistentContext(profile,{executablePath:process.env.CHROME,args,
      viewport:{width:1440,height:960}});
    await context.addInitScript(observe);
    await context.addInitScript(()=>{
      Object.defineProperty(navigator,'gpu',{value:undefined});
      new MutationObserver(records=>{
        for(const {target} of records)if(target.dataset.frame){
          const f=JSON.parse(target.dataset.frame);
          if(f.revision!==probe.first?.revision)probe.first=f;
        }
      }).observe(document,{subtree:true,attributes:true,attributeFilter:['data-frame']});
      for(const type of ['click','keydown','drop'])document.addEventListener(type,()=>probe.input=performance.now(),true);
      const orig=HTMLAnchorElement.prototype.click;
      HTMLAnchorElement.prototype.click=function(){probe.anchor=performance.now();return orig.call(this);};
    });
  }
  p=await context.newPage();
  p.on('dialog',d=>d.accept(d.type()==='prompt'?names.shift():undefined));
  p.on('pageerror',e=>{errors.push(e.message);console.error(e.message.slice(0,240));});
  p.on('console',m=>{if(m.type()==='error')console.error(m.text().slice(0,240));});
  const folder=base?resolve(process.env.M45_DIST):dist;
  // Select a matched distribution per page while sharing the origin.
  await p.route('**/*',async r=>{
    const url=new URL(r.request().url());
    if(url.origin!==server.root)return r.abort();
    const file=resolve(folder,'.'+url.pathname+(url.pathname.endsWith('/')?'index.html':''));
    if(!file.startsWith(folder+'/')||!fs.existsSync(file))return r.fulfill({status:404});
    return r.fulfill({path:file,headers:{'Cache-Control':'no-store'}});
  });
  await p.goto(server.root+'/studio/'+route);
  await p.locator('#projects').waitFor();
}
async function accept(action,op,warm=false){
  const [prev,uploads]=await p.evaluate(()=>[probe.engine().revision,probe.frames()[0].total.geometry.uploads]);
  await op();
  await p.waitForFunction(n=>probe.engine().failure || (probe.engine().can_export && probe.first?.revision>n),prev);
  const row=await p.evaluate(()=>{
    const e=probe.engine(), f=probe.first;
    if(e.failure)throw Error(e.status);
    const cache=e.manifest.cache;
    return {revision:e.accepted,ms:f.submitted-probe.input,dispatch:e.start-probe.input,
      worker:e.build,solid:e.timings.solid,mesh:e.timings.mesh,upload:f.upload_ms,submit:f.submit_ms,
      hits:cache.mesh_hits,builds:cache.solid_builds,uploads:f.total.geometry.uploads,
      violations:probe.violations.splice(0)};
  });
  row.uploads-=uploads;
  assert.equal(row.revision,prev+1,action);
  assert.deepEqual(row.violations,[]);
  if(warm)assert.deepEqual([row.uploads,row.builds],[0,0],action);
  if(mode!=='soak')samples.push({action,...row});
}
async function download(id,file){
  const [dl]=await Promise.all([p.waitForEvent('download'),p.click('#'+id)]);
  if(file)await dl.saveAs(`${root}/${file}`);
  samples.push({action:id,ms:await p.evaluate(()=>probe.anchor-probe.input)});
  await ready();
}
async function create(){
  await open();names.push('Drawer','Original');await click('New local project');
  await saved();await ready();await close();
}
async function backup(){
  await open();await download('backup','backup.json');
  return read(`${root}/backup.json`);
}
async function tour(){
  await start('?model=washer&debug');await ready();
  for(const kind of ['bin','baseplate','layout']){
    await p.click('#create');
    await accept(kind,()=>p.click(`#create-gridfinity-${kind}`));
    assert.deepEqual((await engine()).manifest.configuration,read(`examples/gridfinity-${kind}.json`));
  }
  const initial=(await engine()).manifest;
  assert.equal(initial.instances.length,5);
  assert.equal(initial.parts.length,4);
  await create();
  await p.click('#cell-0-1');
  for(const [key,re] of [['ArrowRight',/Overlap/],['ArrowLeft',/Outside/]]){
    await p.keyboard.press(key);
    await p.getByText(re).first().waitFor();
    assert.equal((await engine()).revision,initial.revision+1);
    await p.keyboard.press('Escape');
  }
  await accept('remove',()=>click('Remove'));
  await accept('drag',()=>p.dragAndDrop('#cell-1-1','#cell-0-1'),true);
  assert.equal((await engine()).manifest.configuration.parameters.bins.at(-1).x,0);
  await accept('undo',()=>click('Undo'),true);
  await accept('restore',()=>click('Undo'));
  assert.deepEqual((await engine()).manifest.configuration,initial.configuration);
  await saved();await open();
  names.push('Tall');await click('Duplicate document');await saved();await ready();await close();
  await p.click('#cell-0-1');await accept('height',()=>click('Height +'));await saved();
  await open();await p.locator('[data-compare]').first().click();
  assert.match(await p.innerText('#comparison'),/height/);
  const before=await backup();
  await start();await saved();await ready();
  assert.deepEqual(await backup(),before);await close();
  await accept('fork',()=>p.click('#grid-fork'),true);await saved();
  const fork=await backup();
  assert.equal(fork.documents.at(-1).design.model,'assembly');
  await close();
  const inactive=read('examples/reference.json');
  const asset=inactive.parameters.definitions.find(d=>d.component.model==='step-reference').component.parameters;
  asset.step=asset.step.replace('HEADER;','HEADER;\n').replace(/FILE_NAME\s*\(\s*'[^']*'/,"FILE_NAME('M5_PRIVATE'");
  assert(asset.step.includes('M5_PRIVATE'));
  asset.sha256=createHash('sha256').update(asset.step).digest('hex');
  await accept('reference',()=>p.setInputFiles('#import',{name:'reference.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(inactive))}));
  await saved();await open();
  await accept('original',()=>p.locator('[data-document]').first().click());await saved();
  assert(JSON.stringify(await backup()).includes('M5_PRIVATE'));
  await close();await download('bundle','worker.zip');
  await p.selectOption('#target','bin-3');
  await p.selectOption('#format','3mf');await download('export','single.3mf');
  await p.setViewportSize({width:360,height:800});await p.click('#theme');
  assert(await p.evaluate(()=>document.documentElement.scrollWidth<=360));
  await p.screenshot({path:`${root}/narrow.png`,fullPage:true});
  await start();await saved();await ready();
  assert.deepEqual((await backup()).documents[2],fork.documents[2]);
}
async function rollback(){
  await start('?model=modular-subrack&debug',true);await ready();await create();
  const original=await backup();
  await start();await saved();await ready();assert.deepEqual(await backup(),original);await close();
  const m5=p;
  await start('?debug',true,false);await saved();await ready();
  const old=p;p=m5;
  await accept('change',()=>click('+5 mm'));await saved();
  const winner=await backup();
  p=old;await click('+5 mm');await p.waitForFunction(()=>document.querySelector('#save-status').textContent.includes('Conflict'));
  await start();await saved();await ready();assert.deepEqual(await backup(),winner);
  await start('?debug',true);await saved();await ready();assert.deepEqual(await backup(),winner);
}
async function third(){
  await start('?model=test-stand&debug');await ready();
  await p.locator('.parameter-form input').first().waitFor();
  assert.equal((await engine()).manifest.configuration.model,'test-stand');
  await accept('fork',()=>click('Open as editable assembly'));
  assert.equal((await engine()).manifest.configuration.model,'assembly');
}
try{
  await ({tour,rollback,third})[mode]();
  assert.deepEqual(errors,[]);write();console.log(mode,'passed',root);
}catch(e){
  console.error(samples.at(-1),await p.locator('output,[role=alert]').allTextContents());
  await p.screenshot({path:`${root}/failure.png`,fullPage:true});throw e;
}finally{await context?.close();server.close();}
