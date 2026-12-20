import init,{smoke,Job} from '../cad/cad_worker.js';
const wasm=await init();
let job,revision=0;
const send=(kind,fields={},bytes)=>postMessage({kind,revision,bytes,...fields,capacity:wasm.memory.buffer.byteLength,sent:performance.timeOrigin+performance.now()},bytes?[bytes.buffer]:[]);
onmessage=({data:d})=>{
 try{
  if(d.kind==='build'&&d.revision>revision){
   revision=d.revision;job?.free();job=null;
   const design={format_version:1,model:'nuc-gauge',model_version:1,
                 parameters:{device:d.model,clearance:d.gap===''?null:Number(d.gap)}};
   job=new Job(JSON.stringify(design),revision);
   send('preview',{manifest:JSON.parse(job.manifest())},job.packet());
  }else if(d.kind==='export'&&job&&d.revision===revision){
   const t=performance.now(),bytes=job.export(d.ext);
   send('artifact',{ext:d.ext,ms:performance.now()-t},bytes);
  }else throw Error('Invalid or obsolete request');
 }catch(e){send('error',{message:String(e),revision:d.revision,fatal:e instanceof WebAssembly.RuntimeError})}
};
send('ready',{coupon:smoke().length});
