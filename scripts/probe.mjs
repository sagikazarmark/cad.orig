import {chromium} from 'playwright';
import {PNG} from 'pngjs';
for(const args of [[],['--enable-unsafe-webgpu','--use-angle=swiftshader'],['--use-webgpu-adapter=swiftshader'],['--enable-unsafe-webgpu','--enable-features=Vulkan','--use-vulkan=swiftshader','--use-angle=vulkan']]){
 console.log(args);
 const b=await chromium.launch({executablePath:process.env.CHROME,args:['--enable-unsafe-swiftshader',...args]});
 const p=await b.newPage();p.on('console',m=>console.log(m.text().slice(0,250)));
 await p.addInitScript(()=>{
 if(!window.GPUAdapter)return;
 const f=GPUAdapter.prototype.requestDevice;GPUAdapter.prototype.requestDevice=async function(...args){
 console.log(this.info.vendor,this.info.architecture);let d=await f.apply(this,args);
 d.lost.then(e=>console.log('LOST',performance.now(),e.reason,e.message));d.onuncapturederror=e=>console.log('ERROR',e.error.message);
 return d;};
 });
 await p.goto('http://127.0.0.1:8765/b/');await p.waitForTimeout(1500);
 const {data}=PNG.sync.read(await p.locator('#scene').screenshot());let count=0;
 for(let i=1;i<data.length;i+=4)if(data[i]>70&&data[i]-data[i-1]>45)count++;
 console.log(count,await p.locator('#gpu').innerText());await b.close();
}
