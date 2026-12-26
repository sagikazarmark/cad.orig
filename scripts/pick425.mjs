import {serve, session, diagnostics, frames} from './browser05.mjs';
import {writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';

const server = await serve(process.argv[2] || 'dist');
const {page, browser, errors} = await session({noGpu:true});
try {
  await page.addInitScript(()=>{
    document.addEventListener('pointerup',()=>{ window.released=performance.now(); },true);
  });
  await page.goto(server.root+'/customizer/?model=enclosure&multi&debug');
  await page.waitForFunction(()=>[...document.querySelectorAll('section[data-frame]')]
    .filter(s=>s.dataset.frame && JSON.parse(s.dataset.frame).triangles>0).length===3);
  const box=await page.locator('canvas').first().boundingBox();
  const samples=[];
  const first=await frames(page);
  for(let i=0;i<Number(process.env.PICK_COUNT || 20);i++) {
    // Alternate clear and pick so each view must submit a highlight change.
    for (const select of [true,false]) {
      const before=await frames(page);
      await page.mouse.click(box.x+(select?box.width*0.5:5),box.y+(select?box.height*0.5:5));
      await page.waitForFunction(({before,select})=>[...document.querySelectorAll('section[data-frame]')]
        .every((s,j)=>{
          const f=JSON.parse(s.dataset.frame);
          return f.draws>before[j].draws && !!f.hit===select;
        }),{before,select});
      const after=await frames(page);
      const release=await page.evaluate(()=>window.released);
      for (const [j,f] of after.entries()) {
        assert.deepEqual(f.hit,after[0].hit);
        assert.equal(f.revision,first[j].revision);
        assert.deepEqual(f.total.geometry, first[j].total.geometry);
        assert.equal(f.uploaded,0);
      }
      if (select) {
        assert(Number.isFinite(after[0].pickMs));
        samples.push({hit:after[0].hit,pick:after[0].pickMs,
          submit:after.map(f=>f.submitMs),toAll:Math.max(...after.map(f=>f.submitted))-release});
      }
    }
  }
  assert.deepEqual(errors,[]);
  await writeFile(`${process.env.RESULTS}/picks.json`,JSON.stringify({
    browser:browser.version(),device:await diagnostics(page),samples
  })+'\n');
} finally {
  await browser.close();
  server.close();
}
