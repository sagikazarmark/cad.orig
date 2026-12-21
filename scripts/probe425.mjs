import {serve,session} from './browser05.mjs';
import assert from 'node:assert/strict';
import {writeFile} from 'node:fs/promises';
const server=await serve(process.argv[2]);
const {page,browser,errors}=await session();
const results={browser:browser.version()};
try {
  await page.route('**/favicon.ico', route=>route.fulfill({status:204}));
  for (const kind of ['internal','stats','plain']) {
    await page.goto(`${server.root}/${kind}/`);
    await page.waitForFunction(()=>window.meter && document.querySelector('#tick'));
    const r=results[kind]=await page.evaluate(async kind=>{
      const {snapshot,hold,churn}=window.meter;
      const cycle=[];
      const record=()=>cycle.push(snapshot());
      const delta=(a,b)=>({bytes:b.bytes-a.bytes,blocks:b.blocks-a.blocks});
      hold(0); record();
      hold(4); record();
      hold(0); record();
      const held=delta(cycle[0],cycle[1]),freed=delta(cycle[0],cycle[2]);
      churn(10000);
      const times=[];
      for (let i=0;i<20;i++) {
        const start=performance.now();
        churn(100000);
        times.push(performance.now()-start);
      }
      if (kind==='plain') return {times,profiled:!!meter.live_count};
      const rerender=[],mount=[];
      for (const [id,rows] of [['tick',rerender],['show',mount]]) {
        const button=document.getElementById(id);
        for (let i=1;i<=200;i++) {
          button.click();
          await new Promise(resolve=>requestAnimationFrame(()=>resolve()));
          if (id==='tick' ? button.textContent!==String(i%2===1) :
            !!document.querySelector('output')!==(i%2===1)) throw Error('missing render');
          if (i%20===0) rows.push(snapshot());
        }
      }
      return {cycle,held,freed,times,rerender,mount,
        marks:performance.getEntriesByType('mark').length,
        measures:performance.getEntriesByType('measure').length};
    },kind);
    if(kind==='plain') assert.equal(r.profiled,false);
    else {
      assert.deepEqual(r.held,{bytes:16384,blocks:4});
      assert.deepEqual(r.freed,{bytes:0,blocks:0});
      assert.equal(r.marks+r.measures,0);
    }
  }
  assert.deepEqual(errors,[]);
  await writeFile(`${process.argv[2]}/results.json`,JSON.stringify(results,null,2)+'\n');
  console.log(JSON.stringify(results));
} finally {
  await browser.close();
  server.close();
}
