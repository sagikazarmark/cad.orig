import {chromium} from 'playwright';
import {PNG} from 'pngjs';
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import {resolve, extname, sep} from 'node:path';

// Local, read-only static server. Use an ephemeral port to allow independent runs.
export async function serve(directory='dist', headers={}) {
  const root = resolve(directory);
  const server = createServer(async (req,res) => {
    try {
      const url = new URL(req.url,'http://localhost');
      const file = resolve(root,'.'+url.pathname+(url.pathname.endsWith('/')?'index.html':''));
      const type = {'.css':'text/css','.js':'text/javascript','.mjs':'text/javascript',
        '.mu':'text/plain','.wasm':'application/wasm','.html':'text/html'}[extname(file)];
      if (!file.startsWith(root+sep) || !type) throw Error();
      const bytes = await readFile(file);
      res.writeHead(200,{'Content-Type':type, 'Cache-Control':'max-age=600', ...headers});
      res.end(bytes);
    } catch { res.writeHead(404); res.end(); }
  });
  await new Promise(r=>server.listen(0,'127.0.0.1',r));
  return {root:`http://127.0.0.1:${server.address().port}`,close:()=>server.close()};
}

const swift = process.env.SOFTWARE === '1';
export const args = ['--enable-precise-memory-info',
  ...(swift ? ['--enable-unsafe-webgpu','--enable-unsafe-swiftshader','--enable-features=Vulkan','--use-vulkan=swiftshader','--use-angle=vulkan'] : []),
  ...(process.env.CHROME_ARGS || '').split(' ').filter(Boolean)];

export async function session({noGpu=false, nullAdapter=false, replaceDesign=false}={}) {
  const browser = await chromium.launch({executablePath:process.env.CHROME, args,headless:process.env.HEADED!=='1'});
  const page = await browser.newPage({viewport:{width:1280,height:800}});
  const errors = [];
  // Fixture tours explicitly replace edited standalone designs during replay.
  if(replaceDesign)page.on('dialog',dialog=>{
    if(dialog.type()==='confirm' && dialog.message().startsWith('Replace this generator'))return dialog.accept();
    if(dialog.type()==='beforeunload')return dialog.accept();
    errors.push(`Unexpected ${dialog.type()}: ${dialog.message()}`);
    return dialog.dismiss();
  });
  page.on('pageerror',e=>errors.push(String(e)));
  page.on('console',m=>{ if(m.type()==='error')errors.push(m.text()); });
  page.setDefaultTimeout(20000);
  // Test instrumentation, scoped to this page. Observe the actual device request.
  await page.addInitScript(({noGpu,nullAdapter})=>{
    if(noGpu) Object.defineProperty(navigator,'gpu',{value:undefined});
    if(nullAdapter && navigator.gpu) navigator.gpu.requestAdapter=async()=>null;
    if(window.GPUAdapter) {
      const request=GPUAdapter.prototype.requestDevice;
      GPUAdapter.prototype.requestDevice=async function(...args) {
        const device=await request.apply(this,args);
        const {vendor,architecture,device:id,description}=this.info;
        window.testGPU={vendor,architecture,id,description,queue:device.queue};
        return device;
      };
    }
    // Measure UI linear memory capacity without exposing app globals.
    const instantiate=WebAssembly.instantiateStreaming;
    WebAssembly.instantiateStreaming=async function(...args) {
      const value=await instantiate.apply(this,args);
      window.testMemory=value.instance.exports.memory;
      return value;
    };
  },{noGpu,nullAdapter});
  return {browser,page,errors};
}

export async function ready(p, count=1) {
  await p.waitForFunction(n=> document.querySelector('[role=alert]') ||
    [...document.querySelectorAll('section')].filter(s=>s.dataset.frame).length===n,count);
  const error=await p.locator('[role=alert]').allTextContents();
  assert.equal(error.length,0,error.join('; '));
}
export const frames=p=>p.locator('section').evaluateAll(nodes=>nodes.map(n=>JSON.parse(n.dataset.frame || 'null')));
export async function diagnostics(p) {
  return p.evaluate(()=>{
    const c=document.querySelector('canvas');
    let adapter;
    if(window.testGPU) {
      const {queue,...info}=window.testGPU;
      adapter=info;
    } else {
      const gl=c.getContext('webgl2');
      const ext=gl?.getExtension('WEBGL_debug_renderer_info');
      adapter=ext?gl.getParameter(ext.UNMASKED_RENDERER_WEBGL):gl?.getParameter(gl.RENDERER);
    }
    return {backend:document.querySelector('.adapter')?.innerText || 'three-d WebGL2',
      adapter,dpr:devicePixelRatio,pixels:[c.width,c.height],
      css:[c.clientWidth,c.clientHeight],navigatorGPU:!!navigator.gpu};
  });
}
export async function pixels(p,index=0) {
  const data = await p.locator('canvas').nth(index).screenshot();
  const png = PNG.sync.read(data);
  let teal=0,orange=0,point;
  for(let i=0;i<png.data.length;i+=4){
    const r=png.data[i],g=png.data[i+1],b=png.data[i+2];
    if(g>70 && g-r>35 && b>g-5) teal++;
    if(r>195 && r-g>28 && g-b>25) orange++;
  }
  // Require a solid patch in the rendered image, avoiding the axes and thin edges.
  outer:for(const radius of [3,1])for(let y=20;y<png.height-20;y+=radius+1)outerPatch:for(let x=20;x<png.width-20;x+=radius+1){
    if(x<100 && y>png.height-100) continue;
    for(let j=-radius;j<=radius;j++)for(let k=-radius;k<=radius;k++){
      const i=4*((y+j)*png.width+x+k);
      if(png.data[i+1]<70||png.data[i+1]-png.data[i]<35||png.data[i+2]<png.data[i+1]-5)continue outerPatch;
    }
    point=[x/png.width,y/png.height];break outer;
  }
  assert(teal>500 && point,`No visible surface (${teal} teal pixels)`);
  return {teal,orange,point};
}
