import {serve,session,diagnostics,frames} from './browser05.mjs';
import {mkdir,readFile,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import {PNG} from 'pngjs';

const dir=process.env.RESULTS||'out/studio';
await mkdir(dir,{recursive:true});
const server=await serve();
const {page:p,browser,errors}=await session({replaceDesign:true});
const log={browser:browser.version(),errors,checks:[],artifacts:[]};
const engine=()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
const ready=async(model,n=1)=>{
  await p.waitForFunction(([model,n])=>{
    const raw=document.querySelector('main')?.dataset.engine;
    if(!raw)return false;
    const e=JSON.parse(raw);
    const fs=[...document.querySelectorAll('section')];
    return e.can_export&&e.manifest.configuration.model===model&&
      !document.querySelector('#export').disabled&&fs.length===n&&
      fs.every(f=>f.dataset.frame&&JSON.parse(f.dataset.frame).revision===e.revision);
  },[model,n],{timeout:45000});
};
async function save(id,file){
  const [dl]=await Promise.all([p.waitForEvent('download',{timeout:90000}),p.click(id)]);
  await dl.saveAs(dir+'/'+file);
  log.artifacts.push({file,name:dl.suggestedFilename(),bytes:(await readFile(dir+'/'+file)).length});
}
async function shot(name,width=1440,height=900){
  await p.setViewportSize({width,height});
  await p.waitForTimeout(300);
  assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),'horizontal overflow');
  await p.screenshot({path:`${dir}/${name}.png`,fullPage:width<=740});
  const image=PNG.sync.read(await p.locator('canvas').first().screenshot());
  const colors=new Set();
  for(let i=0;i<image.data.length;i+=16) colors.add(image.data.readUInt32LE(i));
  assert(colors.size>=10,`empty viewport: ${colors.size} colors`);
}
const passed=s=>{log.checks.push(s);console.log('PASS',s)};
try{
  await p.addInitScript(()=>{
    window.builds=0;
    window.Worker=class extends Worker{
      postMessage(data,...rest){
        if(data.kind==='build')window.builds++;
        if(data.kind==='export'&&window.delay){
          window.delay=false;
          window.delayed=true;
          setTimeout(()=>super.postMessage(data,...rest),500);
        }else super.postMessage(data,...rest);
      }
    };
  });
  await p.goto(server.root+'/customizer/?debug');
  await ready('nuc-rackmount');
  log.device=await diagnostics(p);
  await shot('rack');
  await save('#save','rack.json');
  await save('#bundle','rack.zip');
  await ready('nuc-rackmount');
  const design=JSON.parse(await readFile(dir+'/rack.json'));
  assert.deepEqual(design,(await engine()).manifest.configuration);
  const input=p.getByLabel('Side clearance (mm)',{exact:true});
  const rev=(await engine()).accepted;
  await input.fill('-');
  await p.waitForFunction(()=>document.querySelector('#export').disabled);
  assert.equal((await engine()).accepted,rev);
  assert.equal(await input.inputValue(),'-');
  await input.fill('0.4');
  await ready('nuc-rackmount');
  assert.equal((await engine()).manifest.configuration.parameters.side_clearance,0.4);
  await p.setInputFiles('#import',dir+'/rack.json');
  await p.waitForFunction(()=>document.querySelector('[name="/side_clearance"]').value==='0.2');
  await ready('nuc-rackmount');
  assert.deepEqual((await engine()).manifest.configuration,design);
  await p.setInputFiles('#import',{name:'future.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify({...design,format_version:2}))});
  await p.waitForSelector('.inputs [role=alert]');
  assert.deepEqual((await engine()).manifest.configuration,design);
  passed('rack, invalid draft, edit, config round trip, future version rejected');
  await p.getByLabel('Layout',{exact:true}).selectOption({label:'coupon'});
  await ready('nuc-rackmount');
  assert(await input.isDisabled());
  assert(await p.locator('[name="/recess_depth"]').isEnabled());
  assert.equal((await engine()).manifest.parts[0].id,'coupon');
  await p.getByLabel('Layout',{exact:true}).selectOption({label:'paired'});
  await ready('nuc-rackmount');
  assert(await input.isEnabled());
  assert.deepEqual((await engine()).manifest.configuration,design);
  await p.evaluate(()=>{window.delay=true;window.downloads=0;});
  let obsolete=false;
  const watch=()=>{obsolete=true};
  p.on('download',watch);
  await p.click('#export');
  await p.waitForFunction(()=>window.delayed);
  await p.selectOption('#model','enclosure');
  await ready('enclosure');
  assert(!obsolete);
  p.off('download',watch);
  passed('model switch suppressed pending export');
  const vents=p.locator('[name="/vent_count"]');
  const ventilation=p.getByRole('checkbox',{name:'Ventilation'});
  await vents.fill('-');
  await ventilation.uncheck();
  assert(await vents.isVisible() && await vents.isEnabled() && await p.isDisabled('#export'));
  await vents.fill('8');
  await vents.waitFor({state:'detached'});
  await ready('enclosure');
  assert.equal((await engine()).manifest.configuration.parameters.vent_count,8);
  await ventilation.check();
  assert.equal(await vents.inputValue(),'8');
  await vents.fill('3.');
  await p.getByRole('combobox',{name:'Preset'}).selectOption({label:'Pocket'});
  await ready('enclosure');
  assert.equal((await engine()).manifest.configuration.parameters.width,56);
  await p.locator('.parameter-form').getByRole('button',{name:'Reset dimensions',exact:true}).click();
  await ready('enclosure');
  assert.equal(await vents.inputValue(),'9');
  passed('invalid hidden repair, retained geometry, preset over interrupted draft and reset');
  await shot('enclosure');
  await save('#bundle','enclosure.zip');
  await ready('enclosure');
  const builds=await p.evaluate(()=>window.builds);
  await p.click('#explode');
  await shot('exploded');
  await p.click('#explode');
  await p.click('#multi');
  await ready('enclosure',3);
  await p.click('[data-part=lid]');
  await p.waitForFunction(()=>[...document.querySelectorAll('section')].every(f=>JSON.parse(f.dataset.frame).hit?.part===1));
  assert((await frames(p)).every(f=>f.uploaded===0));
  await shot('multi');
  const box=await p.locator('canvas').nth(1).boundingBox();
  await p.mouse.click(box.x+box.width/2,box.y+box.height/2);
  await p.waitForFunction(()=>JSON.parse(document.querySelectorAll('section')[1].dataset.frame).pickMs!=null);
  const hits=await frames(p);
  assert(hits[1].hit);
  for(const f of hits)assert.deepEqual(f.hit,hits[1].hit);
  const toggle=p.locator('.part').getByRole('checkbox').last();
  await toggle.uncheck();
  assert(await p.locator('[data-part=lid]').isDisabled());
  const first=p.locator('.part').getByRole('checkbox').first();
  await first.uncheck();
  await p.getByText('All parts hidden').waitFor();
  await first.check();
  await toggle.check();
  await p.click('#edges');
  await p.click('#projection');
  await p.selectOption('#orientation','Front');
  await p.click('#fit');
  assert.equal(await p.evaluate(()=>window.builds),builds);
  await p.fill('[name="/width"]','105');
  await ready('enclosure',3);
  assert.equal((await engine()).manifest.configuration.parameters.width,105);
  await p.click('#multi');
  await ready('enclosure');
  await p.click('#reset-view');
  await ready('enclosure');
  passed('three live cameras, synchronized hits, visibility, display-only edits, replacement and remount');
  await p.selectOption('#target','lid');
  for(const format of ['step','stl','glb','3mf','manifest']){
    await p.selectOption('#format',format);
    await save('#export','lid.'+format);
    await ready('enclosure');
  }
  const manifest=JSON.parse(await readFile(dir+'/lid.manifest'));
  assert.equal(manifest.configuration.parameters.width,105);
  await shot('mobile',390,844);
  await shot('tablet',960,768);
  await p.setViewportSize({width:1280,height:800});
  passed('individual exports, current manifest, phone and tablet layout');
  for(const model of ['nuc-gauge','washer']){
    await p.selectOption('#model',model);
    await ready(model);
    await save('#bundle',model+'.zip');
    await ready(model);
    if(model==='nuc-gauge'){
      await p.selectOption('[name="/device"]',{label:'nuc8'});
      await ready(model);
      await save('#bundle','nuc8.zip');
      await ready(model);
    }else await shot('washer');
    passed(model+' discovery, build and ZIP download');
  }
  assert.deepEqual(errors,[]);
  log.pass=true;
}catch(error){
  console.log(errors,(await p.locator('body').innerText()).slice(0,2000));
  await p.screenshot({path:dir+'/failure.png'});
  throw error;
}finally{
  await writeFile(dir+'/browser.json',JSON.stringify(log,null,2));
  await browser.close();server.close();
}
