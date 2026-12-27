import init,{Mucad,Severity} from './mucad_wasm.js';
import {callFor,fieldIssue,previewMesh} from './bindings.mjs';
import catalog from './catalog.mjs';

async function load() {
  await init();
  if(Mucad.versionString()!=='0.7.1')throw Error('Expected µcad 0.7.1');
  // Fail before presenting any options if a declaration, binding or preset
  // cannot produce a closed preview using the actual browser toolchain.
  for(const entry of catalog){
    // Bind saved dimensions to the installed source and interface even if a
    // catalog author accidentally reuses a revision. Keep source in the worker.
    const bytes=new TextEncoder().encode(JSON.stringify(entry));
    const digest=await crypto.subtle.digest('SHA-256',bytes);
    entry.definition=Array.from(new Uint8Array(digest),n=>n.toString(16).padStart(2,'0')).join('');
    const {defaults,presets}=entry.descriptor;
    for(const values of [defaults,...presets.map(p=>p.values)]){
      const {issue}=evaluate(entry,values);
      if(issue)throw Error(`${entry.part}: ${issue.message}`);
    }
  }
  return catalog.map(({descriptor,definition,derived})=>({descriptor,definition,derived}));
}

function evaluate(entry,values) {
  const call=callFor(entry,values);
  const mu=new Mucad();
  try {
    mu.setResolution(0.1);
    const result=mu.compile(`${entry.source}\n${call}\n`);
    try {
      if(!result.success){
        const diagnostics=result.diagnostics;
        try {
          const errors=diagnostics.filter(d=>d.severity===Severity.Error);
          const issue=errors.length===1 && fieldIssue(entry.descriptor,errors[0].message);
          if(issue)return {issue};
          throw Error(result.report);
        } finally {
          for(const d of diagnostics)d.free();
        }
      }
      if(result.modelType!=='3d')throw Error('Expected a 3D part');
    } finally {
      result.free();
    }
    const meshes=mu.renderMeshes();
    try {
      if(meshes.length!==1)throw Error('Expected one µcad mesh');
      const {positions,indices}=meshes[0];
      if(positions.length%3 || positions.length>2048*9)throw Error('Invalid µcad vertices');
      return previewMesh(indices.length/3,i=>[0,1,2].map(j=>{
        const start=indices[3*i+j]*3;
        if(start+2>=positions.length)throw Error('Invalid µcad index');
        return [positions[start],positions[start+1],positions[start+2]];
      }),{skipRepeatedVertices:true});
    } finally {
      for(const mesh of meshes)mesh.free();
    }
  } finally {
    mu.free();
  }
}

let descriptors;
self.onmessage=async ({data})=>{
  try {
    descriptors ??= await load();
    if(data===null)return self.postMessage(descriptors);
    const entry=catalog.find(item=>item.descriptor.identity.id===data.id);
    if(!entry || entry.descriptor.identity.revision!==data.revision || entry.definition!==data.definition)
      throw Error('Unknown µcad model or revision');
    self.postMessage(evaluate(entry,data.values));
  } catch(error) {
    self.postMessage({error:String(error)});
  }
};
