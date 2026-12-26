// Separate Chromium edit history from application-owned draft retention.
import {serve,session} from './browser05.mjs';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const server=await serve(process.argv[2]||'dist');
const log=[];
try {
  for(const mode of ['plain','synthetic','fill']){
    const {page:p,browser,errors}=await session({noGpu:true});
    const cdp=await p.context().newCDPSession(p);
    try {
      if(mode==='plain'){
        await p.setContent('<input id="bay-slot" value="0" onkeydown="if(event.key===`Escape`)this.value=`0`">');
      }else{
        await p.goto(server.root+'/customizer/?model=modular-subrack&debug');
        await p.waitForFunction(()=>JSON.parse(document.querySelector('main')?.dataset.engine||'null')?.can_export);
      }
      const sample=async i=>{
        await cdp.send('HeapProfiler.collectGarbage');
        const dom=await cdp.send('Memory.getDOMCounters');
        const row={mode,i,...dom,heap:(await cdp.send('Runtime.getHeapUsage')).usedSize};
        log.push(row);
        console.log(row);
      };
      await sample(0);
      for(let i=1;i<=1300;i++){
        if(mode==='synthetic'){
          await p.evaluate(()=>{
            const el=document.querySelector('#bay-slot');
            el.focus();
            el.value='5.';
            el.dispatchEvent(new Event('input',{bubbles:true}));
          });
          await p.locator('#rack [role=alert]').waitFor();
          await p.keyboard.press('Escape');
        }else{
          await p.fill('#bay-slot','5.');
          await p.keyboard.press('Escape');
        }
        if(i%100===0){
          assert.equal(await p.inputValue('#bay-slot'),'0');
          await sample(i);
        }
      }
      assert.deepEqual(errors,[]);
    } finally {await browser.close();}
  }
  fs.writeFileSync(`${process.env.RESULTS||'out/m4'}/cancel.json`,JSON.stringify(log,null,1)+'\n');
}finally{server.close();}
