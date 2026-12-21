import {serve,session,ready,frames} from './browser05.mjs';
import assert from 'node:assert/strict';
const server=await serve();
const {page:p,browser,errors}=await session({noGpu:true});
try {
  await p.addInitScript(()=>{
    // Restrict fault injection to this test page.
    window.workerCount=0;
    window.Worker=class extends Worker {
      constructor(...args){
        super(...args);
        window.lastWorker=this;
        window.workerCount++;
        this.builds=0;
        this.startFault=window.startFault;
        window.startFault=null;
        // Register before the Rust onmessage callback sees the ready reply.
        this.addEventListener('message',({data})=>{
          const meta=JSON.parse(data.meta);
          this.startReply=meta.kind;
          if(this.startFault==='legacy worker') delete meta.protocol;
          if(this.startFault==='wrong worker') meta.protocol++;
          data.meta=JSON.stringify(meta);
        },{once:true});
      }
      postMessage(d,...args) {
        if(d.kind==='start'){
          if(this.startFault==='legacy UI') delete d.protocol;
          if(this.startFault==='wrong UI') d.protocol++;
        }
        if(d.kind==='build') this.builds++;
        if(d.kind==='build'&&window.fault){
          const fault=window.fault; window.fault=null;
          if(fault==='delay-invalid'){
            const design=JSON.parse(d.design);
            design.parameters.clearance='NaN';
            setTimeout(()=>super.postMessage({...d,design:JSON.stringify(design)},...args),600);
          }else if(fault==='worker'){
            setTimeout(()=>this.dispatchEvent(new ErrorEvent('error',{message:'injected worker failure',cancelable:true})),10);
          }else if(fault==='malformed'){
            setTimeout(()=>this.dispatchEvent(new MessageEvent('message',{data:{...d,meta:'{'}})),10);
          }else if(fault==='trap'){
            setTimeout(()=>this.dispatchEvent(new MessageEvent('message',{data:{...d,trap:'injected trap'}})),10);
          }
          window.injected=fault;
          return;
        }
        super.postMessage(d,...args);
      }
    };
  });
  const field=p.locator('[name=gap]');
  const step=p.getByText('STEP',{exact:true});
  const restart=p.getByText('Restart CAD',{exact:true});
  const settled=width=>p.waitForFunction(width=>document.querySelector('.dimensions')?.innerText.includes(width)
    &&[...document.querySelectorAll('button')].some(b=>b.innerText==='STEP'&&!b.disabled),width);
  const inject=async(fault,gap)=>{
    await p.evaluate(f=>{window.fault=f;window.injected=null},fault);
    await field.fill(gap);
    await p.waitForFunction(()=>window.injected);
  };
  await p.goto(server.root+'/auto/?cad');await ready(p);await settled('123.60');
  await inject('delay-invalid','0.4');
  await field.fill('0.8');
  await settled('124.60');
  assert.equal(await p.evaluate(()=>window.workerCount),1);
  console.log('PASS obsolete recoverable error with pending valid request; same worker');
  await inject('delay-invalid','0.5');
  await p.waitForFunction(()=>JSON.parse(document.querySelector('[data-engine]').dataset.engine).failure==='Modeling');
  assert(await step.isDisabled());
  await field.fill('0.45');await settled('123.90');
  assert.equal(await p.evaluate(()=>window.workerCount),1);
  console.log('PASS current recoverable error; edit recovered without worker replacement');
  await inject('delay-invalid','0.3');
  await restart.click();await settled('123.60');
  await p.waitForTimeout(800);
  await settled('123.60');
  console.log('PASS restart with pending request');
  const engine=async()=>JSON.parse(await p.locator('[data-engine]').getAttribute('data-engine'));
  const previous=await p.innerText('.dimensions');
  for(const [fault,reply,binding] of [
    ['legacy UI','error'],['wrong UI','error'],['legacy worker','ready'],['wrong worker','ready'],
    ['legacy WASM','error','export default async function init(){return {}}'],
    ['wrong WASM','error','export default async function init(){return {}} export function protocol(){return 0}'],
    // Old JS can skip negotiation entirely. Exercise the real WASM scene guard.
    ['unversioned scene','ready',`
      import {Job as CurrentJob} from './cad_worker.js?current';
      export {default, protocol, smoke} from './cad_worker.js?current';
      export class Job extends CurrentJob { scene(){return super.scene()} }`],
  ]){
    if(binding) await p.context().route('**/cad/cad_worker.js',
      route=>route.fulfill({contentType:'text/javascript',body:binding}),{times:1});
    const before=await engine();
    await p.evaluate(f=>window.startFault=f,fault);
    await restart.click();
    await p.waitForFunction(epoch=>{
      const e=JSON.parse(document.querySelector('[data-engine]').dataset.engine);
      return e.epoch>epoch && e.failure;
    },before.epoch);
    const failed=await engine();
    assert.equal(failed.failure,'Serialization',fault);
    assert.match(failed.status,/protocol mismatch.*reload.*update/i,fault);
    assert.equal(failed.accepted,before.accepted);
    assert.equal(await p.innerText('.dimensions'),previous);
    assert(await step.isDisabled());
    assert.deepEqual(await p.evaluate(()=>[lastWorker.startReply,lastWorker.builds]),
      [reply,fault==='unversioned scene'?1:0],fault);
    console.log('PASS',fault,failed.status);
  }
  const failed=await engine();
  await restart.click();await settled('123.60');
  const recovered=await engine();
  assert.equal(recovered.epoch,failed.epoch+1);
  assert(recovered.accepted>failed.revision && recovered.can_export);
  console.log('PASS matching worker after protocol mismatch; fresh revision and exports restored');
  for(const [fault,gap,width,kind] of [['worker','0.65','124.30','Worker'],['malformed','0.55','124.10','Serialization'],['trap','0.40','123.80','Trap'],['timeout','0.35','123.70','Timeout']]){
    const previous=await p.innerText('.dimensions');
    const count=await p.evaluate(()=>window.workerCount);
    await inject(fault,gap);
    await p.waitForFunction(()=>/retry|timed out|timeout|failed|restart|serializ/i.test(document.querySelector('[role=status]').innerText),null,{timeout:22000});
    const status=await p.innerText('[role=status]');
    assert.equal(JSON.parse(await p.locator('[data-engine]').getAttribute('data-engine')).failure,kind);
    assert.equal(await p.innerText('.dimensions'),previous);
    assert(await step.isDisabled());
    await restart.click();await settled(width);
    assert.equal(await p.evaluate(()=>window.workerCount),count+1);
    console.log('PASS',fault,status,'retained preview and explicit restart');
  }
  const [before]=await frames(p);
  await p.evaluate(()=>document.querySelector('canvas').getContext('webgl2').getExtension('WEBGL_lose_context').loseContext());
  await p.waitForSelector('[role=alert]');
  assert(await step.isEnabled());
  await p.getByText('Unmount',{exact:true}).click();
  await p.getByText('Mount',{exact:true}).click();
  await ready(p);
  assert.equal((await frames(p))[0].revision,before.revision);
  console.log('PASS real WebGL context loss, export remains enabled, fresh canvas recovered');
  assert.deepEqual(errors,[]);
}finally{await browser.close();server.close()}
