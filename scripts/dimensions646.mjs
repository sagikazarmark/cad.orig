// Run in a disposable CAD Studio integration tree, with a matching release worker.
import {serve, session} from './browser05.mjs';
import assert from 'node:assert/strict';

const server=await serve(process.env.DIST);
const {page,browser,errors}=await session({noGpu:true});
try {
  await page.setViewportSize({width:1550,height:980});
  await page.goto(server.root+'/cad-studio/?parts&debug&model=solid-part');
  await page.waitForFunction(()=>JSON.parse(document.querySelector('main')?.dataset.engine||'{}').can_export);
  const rows=page.locator('.part-row');
  const ids=await rows.evaluateAll(items=>items.map(item=>item.id));
  console.log(browser.version(),ids);
  await page.getByText('Preview options',{exact:true}).click();
  const show=page.getByRole('checkbox',{name:/Show applied box dimensions/});
  for(const id of ids) {
    if(await show.count())break;
    await page.locator('#'+id).click();
  }
  await show.check();
  const panel=page.locator('.cad-viewport').filter({has:page.locator('button[title^="Width "]')}).first();
  await panel.waitFor();
  const labels=panel.locator('button[title$=" mm"]');
  assert.equal(await labels.count(),3);
  const revision=()=>page.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine).revision);
  const before=await revision();
  for(const key of ['width','depth','height']){
    await panel.getByRole('button',{name:new RegExp(`^${key} `,'i')}).click();
    await page.waitForFunction(key=>document.activeElement?.id===`dim-${key}`,key);
    console.log(key,await page.evaluate(()=>document.activeElement.value));
  }
  await panel.evaluate(el=>{el.style.height='96px';});
  // CSS layout is synchronous. The projection changes on a later submitted frame.
  await page.waitForFunction(()=>{
    const list=document.querySelector('.cad-viewport button[title^="Width "]')?.parentElement;
    const panel=list?.closest('.cad-viewport');
    return list?.clientHeight===72 && list.scrollHeight>72 &&
      panel.querySelector('canvas').height===96 && !panel.querySelector('line[stroke-dasharray="3 3"]');
  });
  const list=labels.first().locator('..');
  assert.equal(await panel.locator('line[stroke-dasharray="3 3"]').count(),0);
  const draws=()=>panel.evaluate(el=>JSON.parse(el.closest('[data-frame]').dataset.frame).draws);
  await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r()))));
  const initial=await draws();
  await list.evaluate(el=>el.scrollTop=0);
  await list.hover();
  await page.mouse.wheel(0,60);
  await page.waitForFunction(()=>document.querySelector('.cad-viewport button[title^="Width "]').parentElement.scrollTop>0);
  assert.equal(await draws(),initial);
  assert.equal(await revision(),before);
  assert.deepEqual(errors,[]);
  console.log('scroll moved list, camera draws and applied revision unchanged');
} finally {
  await browser.close();
  server.close();
}
