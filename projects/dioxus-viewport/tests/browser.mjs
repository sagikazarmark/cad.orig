import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {createServer} from 'node:http';
import {extname, resolve, sep} from 'node:path';
import {chromium} from 'playwright';
import {PNG} from 'pngjs';

const root = resolve(process.argv[2] ?? 'demo/dist/public');
const triangle = process.argv[3] === 'triangle';
const mime = {'.wasm':'application/wasm', '.js':'text/javascript', '.css':'text/css',
  '.html':'text/html', '.svg':'image/svg+xml', '.ico':'image/x-icon'};
const server = createServer(async (req,res) => {
  try {
    const url = new URL(req.url,'http://localhost');
    const file = resolve(root,'.' + (url.pathname === '/' ? '/index.html' : url.pathname));
    if (!file.startsWith(root+sep) || req.method !== 'GET') throw Error();
    const bytes = await readFile(file);
    res.writeHead(200, {'Content-Type':mime[extname(file)] ?? 'application/octet-stream'});
    res.end(bytes);
  } catch { res.writeHead(404); res.end(); }
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
const origin = `http://127.0.0.1:${server.address().port}`;
let browser;
try {
  browser = await chromium.launch({executablePath:process.env.CHROME,
    args:['--enable-unsafe-swiftshader','--use-angle=swiftshader']});
  const page = await browser.newPage({viewport:{width:1280,height:840}});
  const errors = [];
  page.setDefaultTimeout(10000);
  if (process.env.SNAPSHOT) page.on('console',msg=>console.log(msg.text()));
  let wasm = 0;
  page.on('pageerror', e=>errors.push(String(e)));
  page.on('worker', ()=>errors.push('unexpected worker'));
  await page.route('**/*', route=>{
    const req = route.request();
    if (new URL(req.url()).origin !== origin || req.method() !== 'GET') {
      errors.push(req.url());
      return route.abort();
    }
    return route.continue();
  });
  page.on('response', r=>{
    if (r.status() !== 200) errors.push(`${r.status()} ${r.url()}`);
    if (r.url().endsWith('.wasm')) {
      assert.equal(r.headers()['content-type'],'application/wasm');
      wasm++;
    }
  });
  await page.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
  const canvas = page.locator('canvas');
  const button = name=>page.getByRole('button',{name,exact:true});
  async function ready() {
    await page.waitForFunction(count=>document.querySelectorAll('canvas').length===count &&
      [...document.querySelectorAll('canvas')].every(c=>c.width>300 && c.height>150) &&
      document.querySelectorAll('svg').length>=count,triangle?1:3);
    assert.equal(await page.locator('[role=alert]').count(),0);
  }
  await page.goto(origin);
  await ready();
  await page.reload();
  await ready();
  assert.equal(wasm,2);
  // Sample a solid interior pixel away from text, axes and handles.
  if (process.env.SNAPSHOT) await page.screenshot({path:process.env.SNAPSHOT});
  const image = PNG.sync.read(await canvas.first().screenshot());
  let point;
  for (let y=65;y<image.height-65 && !point;y+=4) {
    for (let x=60;x<image.width-60;x+=4) {
      const i=4*(y*image.width+x);
      if ([-5,0,5].every(dx=>[-5,0,5].every(dy=>{
        const p=i+4*(dx+dy*image.width);
        return image.data[p+1]-image.data[p]>55 && image.data[p+2]>120;
      }))) {
        point={x,y}; break;
      }
    }
  }
  assert(point,'missing shaded geometry');
  await canvas.first().click({position:point,force:true});
  if (!triangle) {
    await page.waitForFunction(()=>document.querySelector('output').textContent.includes('Face'));
    for (const name of ['Whole copy','Top','Edges','Fit','Isometric']) await button(name).click();
    const pivot = page.locator('#position');
    const initial = await pivot.innerText();
    for (const cancel of [true,false]) {
      const grip = page.locator('[data-handle=tx]').first();
      const b = await grip.boundingBox();
      await page.mouse.move(b.x+b.width/2,b.y+b.height/2);
      await page.mouse.down();
      await page.mouse.move(b.x+50,b.y-40,{steps:6});
      await page.waitForFunction(s=>document.querySelector('#position').textContent!==s,initial);
      if (cancel) await page.keyboard.press('Escape');
      await page.mouse.up();
      await page.waitForFunction(()=>!document.querySelector('nav button').disabled);
      assert.equal((await pivot.innerText())===initial,cancel);
    }
    const open = buffer=>page.locator('input').setInputFiles({
      name:'local.stl', mimeType:'application/octet-stream',buffer
    });
    const facet = Buffer.alloc(134);
    facet.writeUInt32LE(1,80);
    facet.writeFloatLE(70,108);
    facet.writeFloatLE(30,124);
    await open(facet);
    await page.waitForFunction(()=>document.querySelector('output').textContent.includes('Select'));
    const valid = await pivot.innerText();
    for (const bytes of [Buffer.alloc(10),Buffer.alloc(4194305)]) {
      await open(bytes);
      await page.getByRole('alert').filter({hasText:bytes.length===10 ? /invalid/ : /exceeds/}).waitFor();
      assert.equal(await pivot.innerText(),valid);
    }
    await button('Sample').click();
    for (let n=0;n<6;n++) {
      const old = await canvas.first().elementHandle();
      await button('Remount').click();
      await old.waitForElementState('hidden');
      await old.dispose();
      await ready();
    }
  }
  assert.deepEqual(errors,[]);
  console.log(browser.version(), triangle?'triangle':'demo', 'rendered via WebGL2; reload and local-only checks passed');
} finally {
  await browser?.close();
  server.close();
}
