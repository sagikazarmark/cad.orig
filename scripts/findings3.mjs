import assert from 'node:assert/strict';
import {serve, session} from './browser05.mjs';
const server = await serve();
const {page, browser, errors} = await session();
try {
  await page.addInitScript(() => {
    window.Worker = class extends Worker {
      constructor(...args) {
        super(...args);
        let previews = 0;
        this.addEventListener('message', ({data}) => {
          if (!data.meta) return;
          const meta = JSON.parse(data.meta);
          if (meta.kind === 'preview' && ++previews === 2) {
            data.meta = JSON.stringify({kind:'modeling',protocol:meta.protocol,capacity:meta.capacity,diagnostics:[
              {code:'test.bore',path:'/bore',warning:false,message:'Injected bore failure'}
            ]});
          }
        });
      }
    };
  });
  await page.goto(server.root+'/customizer/?model=washer&debug');
  await page.waitForSelector('#export:enabled');
  const bore = page.locator('input[name="/bore"]');
  await bore.fill('5.8');
  const error = page.locator('[data-finding="test.bore"]');
  await error.first().waitFor();
  assert(await page.locator('#export').isDisabled());
  assert.equal(await bore.getAttribute('aria-invalid'),'true');
  await bore.fill('5.9');
  await page.waitForSelector('#export:enabled');
  assert.equal(await error.count(),0);
  assert.deepEqual(errors,[]);
  console.log('PASS external diagnostic, stale export gate and repair');
} finally {
  await browser.close();
  server.close();
}
