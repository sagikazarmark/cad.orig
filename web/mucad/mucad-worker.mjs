import init,{Mucad,Severity} from './mucad_wasm.js';
import {argumentsFor,clearance,mountDescriptor,previewMesh} from './bindings.mjs';

async function load() {
  await init();
  if(Mucad.versionString()!=='0.7.1')throw Error('Expected µcad 0.7.1');
  const response=await fetch('./mount.mu');
  if(!response.ok)throw Error('Missing µcad fixture');
  const source=await response.text();
  if(source.length>16384)throw Error('Oversize µcad fixture');
  return source;
}

function evaluate(source,values) {
  const call=values===null?'Mount();':argumentsFor(values);
  const mu=new Mucad();
  try {
    mu.setResolution(0.1);
    const result=mu.compile(`${source}\n${call}\n`);
    try {
      if(!result.success){
        const diagnostics=result.diagnostics;
        try {
          const errors=diagnostics.filter(d=>d.severity===Severity.Error);
          if(values && errors.length===1 && errors[0].message==='Assertion failed: Leave material around the bore.')
            return clearance(values);
          throw Error(result.report);
        } finally {
          for(const d of diagnostics)d.free();
        }
      }
      if(result.modelType!=='3d')throw Error('Expected a 3D part');
      if(values===null){
        // The fixed model explicitly prints the evaluated default dimensions.
        // This is a small fixture contract, not arbitrary source reflection.
        const description=source.match(/^\/\/\/ (.+)$/m)?.[1];
        return mountDescriptor('mucad-wasm-0.7.1',description,result.output);
      }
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

let source;
self.onmessage=async ({data})=>{
  try {
    source ??= await load();
    self.postMessage(evaluate(source,data));
  } catch(error) {
    self.postMessage({error:String(error)});
  }
};
