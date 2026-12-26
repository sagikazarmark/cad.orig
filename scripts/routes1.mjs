// Open the user-facing routes without enabling Studio instrumentation.
import assert from 'node:assert/strict';
import {serve,session,ready} from './browser05.mjs';
const server=process.env.ROOT ? {root:process.env.ROOT,close(){}} : await serve();
const {page,browser,errors}=await session();
try {
  await page.goto(server.root+'/forms/');
  await page.waitForSelector('output[data-valid=true]');
  assert.equal(page.workers().length,0);
  console.log('PASS /forms/');
  for(const [model,views] of [['nuc-rackmount',1],['enclosure',1],['enclosure',3],['washer',1],['nuc-gauge',1],['assembly',3]]) {
    const path='/customizer/?model='+model+(views===3?'&multi':'');
    await page.goto(server.root+path);
    await page.waitForSelector('#export:enabled');
    await page.waitForFunction(n=>document.querySelectorAll('canvas').length===n,views);
    assert.equal(await page.inputValue('#model'),model);
    assert.equal(page.workers().length,1);
    assert.equal(await page.locator('.debug').count(),0);
    assert.equal(await page.locator('main').getAttribute('data-engine'),'');
    console.log('PASS',path);
  }
  await page.goto(server.root+'/auto/?bench');
  await ready(page);
  assert.deepEqual(errors,[]);
  console.log('PASS /auto/?bench');
} finally {
  await browser.close();
  server.close();
}
