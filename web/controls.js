import {metrics as m,update} from './canvas.js';
const el=id=>document.getElementById(id);
const status=text=>el('status').textContent=text;
const enable=ok=>{for(const ext of ['step','stl','glb'])el(ext).disabled=!ok};
let worker,ready,active,pending,watch,timer,last;
let revision=0;
function close(){
 clearTimeout(timer);clearTimeout(watch);worker?.terminate();worker=null;active=pending=null;ready=false;
}
function fail(message){close();enable(false);status(`${message} · Restart CAD to retry`)}
function arm(){watch=setTimeout(()=>fail('CAD timeout (15 s)'),15000)}
function send(request){
 active=request;arm();m.start=performance.now();worker.postMessage(request);
}
function pump(){if(ready&&!active&&pending){send(pending);pending=null}}
function change(delay=150){
 clearTimeout(timer);pending=null;enable(false);m.edit=performance.now();m.revision=++revision;
 const field=el('gap'),gap=field.value,model=el('model').value;
 if(!gap||!field.validity.valid)return status('Enter a side gap from 0 to 1 mm');
 if(!worker)return status('Restart CAD to build');
 status(`${ready?'Building':'Starting CAD for'} r${revision}${last?' · last valid r'+last.revision:''}`);
 timer=setTimeout(()=>{pending={kind:'build',revision,model,gap};pump()},delay);
}
function receive({data:d}){
 if(d.kind==='ready'){
  clearTimeout(watch);ready=true;m.worker=performance.now();m.coupon=d.coupon;m.initialCapacity=d.capacity;pump();return;
 }
 if(!active||active.revision!==d.revision)return;
 clearTimeout(watch);active=null;m.capacity=d.capacity;
 if(d.kind==='error'&&d.fatal)return fail(d.message);
 if(d.revision!==revision){pump();return}
 if(d.kind==='error')return fail(d.message);
 if(d.kind==='preview'){
  m.transfer=performance.timeOrigin+performance.now()-d.sent;
  m.bytes=d.bytes.length;last=d;m.accepted=d.revision;
  const {dimensions,inputs,timings_ms:t}=d.manifest;m.timings=t;
  el('details').textContent=`${inputs.model.toUpperCase()} · ${dimensions.map(x=>x.toFixed(2)).join(' × ')} mm · solid ${t.solid.toFixed(1)} ms · mesh ${t.mesh.toFixed(1)} ms`;
  update(d);
 }else if(d.kind==='artifact'){
  const a=document.createElement('a');const url=URL.createObjectURL(new Blob([d.bytes]));
  a.href=url;a.download=`${last.manifest.inputs.model}-r${revision}.${d.ext}`;a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);
  m.artifact={ms:d.ms,bytes:d.bytes.length,ext:d.ext};
 }
 status(`Ready · r${revision}`);enable(true);
}
function restart(){
 close();enable(false);
 try{
  const w=worker=new Worker(new URL('./worker.js',import.meta.url),{type:'module'});
  w.onmessage=e=>{if(worker===w)receive(e)};
  w.onerror=e=>{e.preventDefault();if(worker===w)fail(e.message||'Worker load failed')};
  w.onmessageerror=()=>{if(worker===w)fail('Invalid worker message')};
  arm();change(0);
 }catch(e){fail(String(e))}
}
Object.assign(window,{
 fixed_mode:()=>new URLSearchParams(location.search).has('fixed'),
 start_cad(){
  const url=new URL(location.href);
  if(url.searchParams.has('fixed')){
   url.searchParams.delete('fixed');
   history.replaceState(history.state,'',url);
  }
  el('gap').value='0.30';
  restart();
 },
 stop_cad:close,
 edit:()=>change(),restart,
 reset_inputs(){el('model').value='nuc7';el('gap').value='0.30';window.fit();change()},
 download(ext){if(!active&&ready&&last?.revision===revision){enable(false);status(`Exporting ${ext}…`);send({kind:'export',ext,revision})}},
 stress(on){if(last)update({...last,stress:on})}
});
