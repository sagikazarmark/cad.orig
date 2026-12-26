import {latest} from './bindings.mjs';

// Only one request at a time reaches this worker. Terminate it on timeout
// or trap, so its reply can never satisfy a subsequent request.
export async function open() {
  let worker;
  function request(values) {
    return new Promise((resolve,reject)=>{
      worker ??= new Worker('./mucad-worker.mjs',{type:'module'});
      const timer=setTimeout(()=>fail('µcad timed out'),15000);
      function fail(message) {
        clearTimeout(timer);
        worker.terminate();
        worker=undefined;
        reject(Error(message));
      }
      worker.onerror=event=>fail(event.message);
      worker.onmessageerror=()=>fail('Unreadable µcad reply');
      worker.onmessage=({data})=>{
        clearTimeout(timer);
        if(data.error)fail(data.error);
        else resolve(data);
      };
      worker.postMessage(values);
    });
  }
  window.microcadModels=await request(null);
  // A restarted worker may have fetched a newer catalog than the open page.
  const revisions=new Map(window.microcadModels.map(({identity})=>[identity.id,identity.revision]));
  const submit=latest(request);
  window.microcadPreview=(values,id)=>submit({id,revision:revisions.get(id),values});
}
