import {latest} from './bindings.mjs';

// Only one request at a time reaches this worker. Terminate it on timeout
// or trap, so its reply can never satisfy a subsequent request.
export async function open(createWorker=()=>new Worker('./mucad-worker.mjs',{type:'module'})) {
  let worker;
  function request(values) {
    return new Promise((resolve,reject)=>{
      worker ??= createWorker();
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
  const catalog=await request(null);
  window.microcadCatalog=catalog;
  // A restarted worker may have fetched a newer catalog than the open page.
  const bindings=new Map(catalog.map(({descriptor:{identity},definition})=>
    [identity.id,{revision:identity.revision,definition}]));
  const submit=latest(request);
  window.microcadPreview=(values,id)=>submit({id,...bindings.get(id),values});
}
