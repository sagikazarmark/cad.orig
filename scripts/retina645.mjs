// CSS test fixture fixes the canvas area, never projection, mesh or settings.
import {serve,args} from './browser05.mjs';
import {chromium} from 'playwright';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const [out,part]=process.argv.slice(2);
const server=await serve(process.env.DIST||'dist');
const browser=await chromium.launch({executablePath:process.env.CHROME,args});
const report={version:browser.version(),rows:[]};
fs.mkdirSync(out,{recursive:true});
try{
  for(const dpr of [1,1.5,2]){
    const p=await browser.newPage({viewport:{width:2050,height:1040},deviceScaleFactor:dpr});
    p.setDefaultTimeout(18000);
    const errors=[];
    p.on('pageerror',e=>errors.push(String(e)));
    p.on('dialog',d=>d.accept(d.defaultValue()));
    await p.addInitScript(gpu=>{
      if(!gpu)Object.defineProperty(navigator,'gpu',{value:undefined});
      window.builds=0;
      window.Worker=class extends Worker{
        postMessage(d,...rest){if(d.kind==='build')builds++;super.postMessage(d,...rest);}
      };
    },process.env.WEBGPU==='1');
    await p.goto(server.root+'/studio/?parts&debug&model=solid-part');
    const ready=()=>p.waitForFunction(()=>{
      const e=JSON.parse(document.querySelector('main')?.dataset.engine||'{}');
      return e.can_export&&JSON.parse(document.querySelector('[data-frame]')?.dataset.frame||'{}').revision===e.accepted;
    });
    await ready();
    await p.locator('#import').setInputFiles(part);
    await p.locator('#row-f9').waitFor();
    await ready();
    await p.addStyleTag({content:'.studio.modeling .stage{width:1200px;height:800px;flex:none}'});
    await p.waitForFunction(()=>document.querySelector('canvas').getBoundingClientRect().width===1200);
    const frames=()=>p.locator('[data-frame]').evaluateAll(nodes=>nodes.map(el=>JSON.parse(el.dataset.frame||'{}')));
    const canvas=p.locator('canvas').first();
    const jobs=await p.evaluate(()=>builds);
    const backend=await p.locator('.adapter').first().textContent();
    const menu=()=>p.getByText('View · Quality',{exact:true}).click();
    const button=name=>p.getByRole('button',{name,exact:true}).click();
    const shot=async label=>{
      await p.waitForTimeout(500);
      const f=await frames();
      assert.equal(f[0].css[0],1200);
      assert.equal(f[0].css[1],800);
      report.rows.push({dpr,backend,label,f});
      if(dpr===2) {
        const {x,y}=await canvas.boundingBox();
        await p.screenshot({path:`${out}/${label}.png`,clip:{x:x+160,y:y+100,width:880,height:600}});
      }
      return f[0];
    };
    await shot('native');
    for(const [name,act] of [
      ['studio',()=>button('Studio')],
      ['native-aa',()=>p.check('#msaa')],
      ['high',()=>button('High')],
      ['reduced-aa',()=>p.locator('#resolution').press('Home')],
      ['supersample',async()=>{await p.uncheck('#msaa');await p.locator('#resolution').press('End');}],
    ]){
      await menu();await act();await menu();
      const f=await shot(name);
      if(name==='high'&&!process.env.LEGACY){
        assert.deepEqual(f.requested,[1500*dpr,1000*dpr]);
        assert(f.samples===4||f.unsupportedAA);
      }
    }
    if(!process.env.LEGACY){
      await menu();await button('High');await p.locator('#target-budget').press('End');await menu();
      const high=await shot('maximum');
      if(!high.unsupportedAA)assert.deepEqual(high.pixels,[1500*dpr,1000*dpr]);
      await menu();await button('Satin metal');await menu();await shot('satin');
      if(process.env.SHADOW){
        await menu();await p.check('#directional');await menu();
        const mapped=await shot('directional');
        assert.equal(mapped.targetBytes,high.targetBytes+4194304);
        if(dpr===2){
          await p.click('#edges');await shot('smooth');
          await p.selectOption('#orientation','Top');await shot('top');
          await p.click('#projection');await p.selectOption('#orientation','Isometric');
          await shot('perspective');
          await p.click('#projection');await p.click('#edges');await p.click('#fit');
        }
      }
      await p.click('#multi');
      await p.waitForFunction(()=>document.querySelectorAll('canvas').length===3);
      await p.waitForTimeout(950);
      const f=await frames();
      assert.equal(f.length,3);
      assert(f.reduce((n,v)=>n+2*v.targetBytes,0)<=512*1024*1024);
      report.rows.push({dpr,backend,label:'three',f});
      await p.waitForTimeout(500);assert.deepEqual(await frames(),f);
      await p.click('#multi');await ready();
      await menu();await button('Remember display on device');await menu();
      await menu();await button('Legacy reset');await menu();
    }
    assert.equal(await p.evaluate(()=>builds),jobs);
    assert.deepEqual(errors,[]);
    await p.close();
  }
}finally{
  fs.writeFileSync(out+'/targets.json',JSON.stringify(report,null,2));
  await browser.close();server.close();
}
