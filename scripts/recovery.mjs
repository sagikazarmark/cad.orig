import {chromium} from 'playwright';
import assert from 'node:assert/strict';
const browser=await chromium.launch({executablePath:process.env.CHROME,args:['--disable-gpu']});
try{
 const p=await browser.newPage();p.setDefaultTimeout(20000);
 await p.addInitScript(()=>{
  Object.defineProperty(navigator,'gpu',{value:undefined});
  window.Worker=class extends Worker{
   constructor(...args){super(...args);window.instance=this}
   postMessage(d){
    if(window.stall)return;
    if(window.breakNext){window.breakNext=false;d={...d,gap:'NaN'}}
    super.postMessage(d);
   }
  };
 });
 const url=(process.env.URL||'http://127.0.0.1:8765')+'/b/';
 const ready=()=>p.waitForFunction(()=>window.metrics?.accepted&&metrics.accepted===metrics.revision&&!document.querySelector('#step').disabled);
 await p.goto(url+'?fixed');
 await p.waitForSelector('#start-cad');
 assert.equal(p.workers().length,0);
 await p.click('#start-cad');await ready();
 assert.equal(p.url(),url);
 assert.equal(p.workers().length,1);
 await p.reload();
 await ready();assert.match(await p.innerText('#gpu'),/WebGPU unavailable/);
 console.log('PASS fixed mode, load live gauge and automatic startup on reload');
 await p.fill('#gap','0.4');await p.fill('#gap','0.5');await ready();
 await p.evaluate(()=>instance.onmessage({data:{kind:'preview',revision:1,manifest:null}}));
 assert.match(await p.innerText('#details'),/124.00/);
 let downloads=0;p.on('download',()=>downloads++);
 await p.evaluate(()=>{download('step');document.querySelector('#gap').value='0.8';edit()});
 await ready();assert.equal(downloads,0);
 await Promise.all([p.waitForEvent('download'),p.click('#stl')]);assert.equal(downloads,1);
 console.log('PASS missing WebGPU, coalescing, late r1, stale export suppressed, new STL downloaded');
 for(const fault of ['breakNext','stall']){
  await p.evaluate(f=>{window[f]=true;edit()},fault);
  await p.waitForFunction(()=>document.querySelector('#status').textContent.includes('retry'));
  console.log(await p.innerText('#status'));
  assert(await p.isDisabled('#step'));await p.evaluate(()=>window.stall=false);await p.click('#retry');await ready();
  console.log('PASS recovered',await p.innerText('#status'));
 }
}finally{await browser.close()}
