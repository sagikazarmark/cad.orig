// Rendered inspection and continuous camera traces. One disposable context.
import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const [out,part,mode]=process.argv.slice(2);
fs.mkdirSync(out,{recursive:true});
const server=await serve(process.env.DIST||'dist');
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const retina=process.env.RETINA==='1';
const p=await browser.newPage(retina?{viewport:{width:2050,height:1040},deviceScaleFactor:2}:{viewport:{width:1280,height:800}});
p.setDefaultTimeout(9000);
const errors=[];
p.on('pageerror',e=>errors.push(String(e)));
p.on('dialog',d=>d.accept(d.defaultValue()));
await p.addInitScript(webgpu=>{
  if(!webgpu)Object.defineProperty(navigator,'gpu',{value:undefined});
  window.builds=0;
  window.Worker=class extends Worker{
    postMessage(data,...rest){if(data.kind==='build')builds++;super.postMessage(data,...rest);}
  };
},process.env.WEBGPU==='1');
const frames=()=>p.locator('[data-frame]').evaluateAll(nodes=>nodes.map(el=>JSON.parse(el.dataset.frame||'{}')));
const canvas=p.locator('canvas').first();
const report={version:browser.version(),traces:[]};
const ready=()=>p.waitForFunction(()=>{
  const e=JSON.parse(document.querySelector('main')?.dataset.engine||'{}');
  return e.can_export&&JSON.parse(document.querySelector('[data-frame]')?.dataset.frame||'{}').revision===e.accepted;
});
const menu=()=>p.getByText('Display',{exact:true}).click();
const snap=async label=>{
  await p.waitForTimeout(300);
  await canvas.screenshot({path:`${out}/${label}.png`});
  report[label]=(await frames())[0];
};
async function trace(meter,multi,gesture='orbit'){
  const {x,y,width,height}=await canvas.boundingBox();
  await p.mouse.move(x+width/2,y+height/2);
  await p.waitForTimeout(1500);
  const initial=await frames();
  await p.waitForTimeout(500);
  assert.deepEqual(await frames(),initial);
  await p.evaluate(()=>{
    window.samples=Array.from(document.querySelectorAll('[data-frame]'),el=>{
      const times=[];
      const observer=new MutationObserver(()=>times.push(JSON.parse(el.dataset.frame).submitted));
      observer.observe(el,{attributes:true,attributeFilter:['data-frame']});
      return {observer,times};
    });
  });
  if(gesture==='zoom'){
    for(let i=0;i<120;i++)await p.mouse.wheel(0,i%20<10?-20:20);
  }else{
    if(gesture==='pan')await p.keyboard.down('Shift');
    await p.mouse.down();
    for(let i=0;i<180;i++)await p.mouse.move(x+width/2+90*Math.sin(i/23),y+height/2+35*Math.sin(i/14));
    await p.mouse.up();
    if(gesture==='pan')await p.keyboard.up('Shift');
  }
  const times=await p.evaluate(()=>samples.map(({observer,times})=>{observer.disconnect();return times;}));
  assert(times[0].length>70);
  if(meter){
    await p.locator('.fps').first().getByText(/FPS/).or(p.locator('.fps').first().filter({hasText:'FPS'})).first().waitFor();
    await p.screenshot({path:`${out}/fps-${multi}.png`});
    await p.locator('.fps').first().filter({hasText:'Idle'}).waitFor();
  }
  report.traces.push({meter,multi,times,initial,gesture});
}
try{
  await p.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');
  await ready();
  await p.locator('#import').setInputFiles(part);
  await p.locator('#row-f9').waitFor();
  await ready();
  if(retina){
    await p.addStyleTag({content:'.studio.modeling .stage{width:1200px;height:800px;flex:none}'});
    await p.waitForFunction(()=>document.querySelector('canvas').getBoundingClientRect().width===1200);
  }
  report.adapter=await p.locator('.adapter').first().textContent();
  const jobs=await p.evaluate(()=>builds);
  await snap('legacy');
  if(mode!=='before'){
    for(const preset of ['Fast','Balanced','High','Legacy reset','Studio','Matte']){
      await menu();await p.getByRole('button',{name:preset,exact:true}).click();await menu();await snap(preset.replace(' ','-'));
    }
    for(const id of ['shadow','msaa']){
      await menu();await p.click('#'+id);await menu();await snap(id);
    }
    await menu();await p.getByText('Legacy reset').click();await menu();
  }
  if(process.env.HIGH){
    await menu();await p.getByRole('button',{name:'High',exact:true}).click();
    if(process.env.SHADOW)await p.check('#directional');
    await menu();
  }
  for(const multi of [false,true]){
    if(multi)await p.click('#multi');
    if(process.env.GESTURES){
      for(const gesture of ['pan','zoom']){
        await trace(false,multi,gesture);await p.click('#reset-view');
      }
    }
    await trace(false,multi);
    if(mode!=='before'){
      await menu();await p.click('#meter');await menu();
      await trace(true,multi);
      await menu();await p.click('#meter');await menu();
    }
  }
  assert.equal(await p.evaluate(()=>builds),jobs);
  if(mode!=='before'){
    await p.click('#multi');await p.click('#row-p1');
    await p.click('.inspection-display summary');await p.check('#preview-draft');
    await p.fill('#part-text','148mm');
    await p.fill('#part-text','152mm');
    await p.getByText('Temporary draft · display only').waitFor();
    assert(await p.isDisabled('#export'));
    await snap('temporary');
    await p.fill('#part-text','width /');
    await p.getByText('Temporary draft · display only').waitFor({state:'hidden'});
    await p.press('#part-text','Escape');await ready();
    await p.click('#row-f6');await p.check('#isolate');
    await p.getByText(/Isolated .*display only/).waitFor();
    await snap('tool');await p.uncheck('#isolate');
    await ready();
    await p.check('#fine');
    await p.getByText('Fine mesh · display only').waitFor();
    await snap('fine');await p.uncheck('#fine');await ready();
    assert(report.fine.triangles>report.legacy.triangles);
  }
  assert.deepEqual(errors,[]);
}catch(e){console.error(errors, (await p.locator('body').innerText()).slice(-950));throw e;}
finally{
  fs.writeFileSync(out+'/view.json',JSON.stringify(report));
  await browser.close();server.close();
}
