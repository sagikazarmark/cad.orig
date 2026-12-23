// Loopback rehearsal of a proposed static origin. No provider, account or deploy.
import {chromium} from 'playwright';
import {createServer} from 'node:http';
import {createHash} from 'node:crypto';
import {readFileSync,readdirSync,lstatSync} from 'node:fs';
import {extname,join} from 'node:path';
import assert from 'node:assert/strict';

const hash=b=>createHash('sha256').update(b).digest('hex');
function load(root){
  const files=new Map();
  for(const name of readdirSync(root,{recursive:true}).sort()){
    const file=join(root,name),s=lstatSync(file);
    if(s.isDirectory()){assert.equal(name,'assets');continue;}
    assert(s.isFile() && /^(index\.html|assets\/demo(_bg)?-dxh[a-f0-9]+\.(js|wasm))$/.test(name));
    files.set('/'+name,readFileSync(file));
  }
  const asset=ext=>{
    const matches=[...files.keys()].filter(k=>extname(k)===ext);
    assert.equal(matches.length,1);
    return matches[0];
  };
  const html=asset('.html'),js=asset('.js'),wasm=asset('.wasm');
  assert(files.get(html).includes('/.'+js));
  assert(files.get(js).includes('/.'+wasm));
  assert(WebAssembly.validate(files.get(wasm)));
  const hashes=Object.fromEntries([...files].map(([path,data])=>[path,hash(data)]));
  return {files,html,js,wasm,hashes};
}

const [previous,candidate]=process.argv.slice(2).map(load);
const policy="default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; "+
  "connect-src 'self'; img-src 'self' data:; base-uri 'none'; frame-ancestors 'none'; form-action 'none'";
const mime={'.html':'text/html; charset=utf-8','.js':'text/javascript; charset=utf-8','.wasm':'application/wasm'};
const immutable='public, max-age=31536000, immutable';
const assets=new Map();
for(const bundle of [previous,candidate]){
  for(const name of [bundle.js,bundle.wasm]){
    assert(!assets.has(name));
    assets.set(name,bundle.files.get(name));
  }
}
let active=previous;
const requests=[];
const server=createServer((req,res)=>{
  const path=new URL(req.url,'http://127.0.0.1').pathname;
  const html=['/','/viewer/part','/index.html'].includes(path);
  const bytes=html?active.files.get(active.html):assets.get(path);
  requests.push(path);
  if(req.method!=='GET'||!bytes){res.writeHead(404,{'Cache-Control':'no-store'});res.end();return;}
  res.writeHead(200,{'Content-Type':mime[html?'.html':extname(path)],
    'Cache-Control':html?'no-cache':immutable,'Content-Security-Policy':policy,
    'Referrer-Policy':'no-referrer','X-Content-Type-Options':'nosniff',
    'Permissions-Policy':'camera=(), microphone=(), geolocation=()'});
  res.end(bytes);
});
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
const origin=`http://127.0.0.1:${server.address().port}`;
let browser;
try{
  browser=await chromium.launch({executablePath:process.env.CHROME,
    args:['--enable-unsafe-swiftshader','--use-angle=swiftshader','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1']});
  const page=await browser.newPage({viewport:{width:1280,height:840},reducedMotion:'reduce'});
  const cdp=await page.context().newCDPSession(page);
  const errors=[];
  page.setDefaultTimeout(10000);
  page.on('pageerror',e=>errors.push(String(e)));
  page.on('request',req=>{
    if(new URL(req.url()).origin!==origin||req.method()!=='GET')errors.push('unexpected request');
  });
  await page.addInitScript(()=>{
    Object.defineProperty(navigator,'gpu',{value:undefined});
    window.violations=[];
    addEventListener('securitypolicyviolation',e=>violations.push(e.violatedDirective));
  });
  const log=data=>console.log(JSON.stringify(data));
  log({browser:browser.version(),policy,previous:previous.hashes,candidate:candidate.hashes});
  const ready=async()=>{
    await page.waitForFunction(()=>document.querySelectorAll('section [data-handle=tx]').length===3);
    assert.deepEqual(await page.locator('[role=alert]').allTextContents(),[]);
    assert.deepEqual(await page.evaluate(()=>window.violations),[]);
    assert.deepEqual(errors,[]);
  };
  async function visit(name,bundle,path){
    active=bundle;
    const before=requests.length;
    const response=await page.goto(origin+path);
    assert.equal(response.status(),200);
    assert.equal(response.headers()['cache-control'],'no-cache');
    assert.equal(response.headers()['content-security-policy'],policy);
    assert.equal(hash(await response.body()),bundle.hashes[bundle.html]);
    await ready();
    const refs=await page.evaluate(()=>performance.getEntriesByType('resource')
      .map(e=>({path:new URL(e.name).pathname,transfer:e.transferSize,bytes:e.decodedBodySize})));
    for(const asset of [bundle.js,bundle.wasm]){
      assert(refs.some(r=>r.path===asset&&r.bytes===bundle.files.get(asset).length));
    }
    const seen=requests.slice(before);
    assert(seen.includes(path));
    log({name,path,seen,refs});
  }
  await visit('previous',previous,'/');
  await visit('candidate',candidate,'/');
  await visit('deep-link',candidate,'/viewer/part');
  await visit('rollback',previous,'/');
  await visit('restored',candidate,'/');
  for(const [path,data] of assets){
    const res=await fetch(origin+path);
    assert.equal(res.headers.get('content-type'),mime[extname(path)]);
    assert.equal(res.headers.get('cache-control'),immutable);
    assert.equal(res.headers.get('x-content-type-options'),'nosniff');
    assert.equal(hash(Buffer.from(await res.arrayBuffer())),hash(data));
  }
  assert.equal((await fetch(origin+'/assets/absent.wasm')).status,404);
  log({checked:assets.size,missingWasm:404});
  const focus=async(target,back=false)=>{
    for(let i=0;i<80;i++){
      if(await target.evaluate(el=>el===document.activeElement)){
        const visible=await target.evaluate(el=>{
          const s=getComputedStyle(el);
          return el.matches(':focus-visible')&&s.outlineStyle!=='none'&&parseFloat(s.outlineWidth)>=2;
        });
        assert(visible,'no focus outline on '+await target.evaluate(el=>el.outerHTML.slice(0,120)));
        return;
      }
      await page.keyboard.press(back?'Shift+Tab':'Tab');
    }
    throw Error('unreachable '+target);
  };
  const button=name=>page.getByRole('button',{name,exact:true});
  const activate=async(name,back=false)=>{
    await focus(button(name),back);
    await page.keyboard.press('Enter');
  };
  const axes=()=>page.locator('canvas').evaluateAll(all=>all.map(c=>
    [...c.parentElement.querySelectorAll('line[x1="50"][y1="50"]')].map(l=>
      [l.getAttribute('x2'),l.getAttribute('y2')])));
  const frame=()=>page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r()))));
  for(const width of [1280,390]){
    await page.setViewportSize({width,height:840});
    await page.emulateMedia({forcedColors:width===390?'active':'none',reducedMotion:'reduce'});
    await frame();
    const state=await page.evaluate(()=>({width:innerWidth,scroll:document.documentElement.scrollWidth,
      reduced:matchMedia('(prefers-reduced-motion: reduce)').matches,
      forced:matchMedia('(forced-colors: active)').matches,lang:document.documentElement.lang}));
    log({state});
    assert.equal(state.forced,width===390);
    assert(state.reduced&&state.scroll<=width);
    await activate('View tools');
    await button('Pick at pivot 1').waitFor();
    const {nodes}=await cdp.send('Accessibility.getFullAXTree');
    const names=nodes.filter(n=>!n.ignored&&n.role.value==='Canvas').map(n=>n.name.value);
    const controls=nodes.filter(n=>!n.ignored&&['button','combobox'].includes(n.role.value));
    log({width,names,controls:controls.length,unnamed:controls.filter(n=>!n.name?.value).length});
    assert.deepEqual(names.map(s=>s.split('.')[0]),['Orbit','Top','Front']);
    assert(controls.length>=20&&controls.every(n=>n.name?.value));
    await activate('Pick at pivot 1');
    await activate('Set mesh anchor',true);
    await activate('Pick at pivot 2');
    await page.locator('section').first().getByText(/mm \(mesh\)/).waitFor();
    await activate('Pick at pivot 1',true);
    const pivot=page.locator('#position'),original=await pivot.innerText();
    await activate('Move +1 mm X',true);
    await page.waitForFunction(v=>document.querySelector('#position').textContent!==v,original);
    await activate('Undo move',true);
    await page.waitForFunction(v=>document.querySelector('#position').textContent===v,original);
    await activate('View tools',true);
    await button('Pick at pivot 1').waitFor({state:'detached'});
    const initial=await axes();
    assert.deepEqual(initial.map(a=>a.length),[3,3,3]);
    for(let i=0;i<3;i++){
      await focus(page.locator('canvas').nth(i));
      await page.keyboard.press('ArrowRight');await frame();
      const moved=await axes();
      assert.notDeepEqual(moved[i],initial[i]);
      await page.keyboard.press('Home');await frame();
      assert.deepEqual(await axes(),initial);
    }
    await page.locator('canvas').last().evaluate(c=>c.getContext('webgl2').getExtension('WEBGL_lose_context').loseContext());
    await page.getByRole('alert').waitFor();
    await activate('Retry viewport');
    await page.getByRole('alert').waitFor({state:'detached'});
    await ready();
    log({width,retryFocus:await page.evaluate(()=>document.activeElement.tagName),keyboard:'complete'});
  }
  log({errors,result:'loopback checks complete'});
}finally{
  await browser?.close();
  server.close();
}
