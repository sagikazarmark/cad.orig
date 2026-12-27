// Shared by the native fixture and the standalone WebAssembly worker.
const identifier=/^[A-Za-z][A-Za-z0-9_]{0,63}$/;
export function callFor({part,descriptor},values) {
  const keys=descriptor.field_order;
  if(!identifier.test(part) || !values || typeof values!=='object' || Array.isArray(values) ||
      Object.keys(values).length!==keys.length)throw Error('Expected all published parameters');
  const args=[];
  for(const key of keys){
    const field=descriptor.schema.properties[key];
    if(!identifier.test(key) || !field || !Object.hasOwn(values,key))
      throw Error(`Missing µcad parameter: ${key}`);
    const value=values[key];
    const bounded=Number.isFinite(value) && field.minimum<=value && value<=field.maximum;
    const unit=field['x-unit'];
    if(field.type==='number' && (unit==='mm' || unit==='°') && bounded)
      args.push(`${key} = ${value}${unit}`);
    else if(field.type==='integer' && !('x-unit' in field) && bounded && Number.isSafeInteger(value))
      args.push(`${key} = ${value}`);
    else if(field.type==='boolean' && !('x-unit' in field) && typeof value==='boolean')
      args.push(`${key} = ${value}`);
    // Only literal catalog tokens, never free text or µcad interpolation.
    else if(field.type==='string' && !('x-unit' in field) && typeof value==='string' &&
        identifier.test(value) && Array.isArray(field.enum) && field.enum.includes(value))
      args.push(`${key} = "${value}"`);
    else throw Error(`Invalid µcad parameter: ${key}`);
  }
  return `${part}(${args.join(', ')});`;
}

// Only an assertion explicitly naming a public field can attach to that input.
export function fieldIssue(descriptor,diagnostic) {
  const match=/^Assertion failed: ([A-Za-z][A-Za-z0-9_]*): (.{1,256})$/.exec(diagnostic);
  if(!match || !descriptor.field_order.includes(match[1]))return null;
  return {path:`/${match[1]}`,code:'microcad.clearance',warning:false,message:match[2]};
}

// Binary STL is an internal bridge to Packet, never a manufacturing export.
// Leave normals zero so the viewport reconstructs them from the winding.
export function previewMesh(count,triangle,{skipRepeatedVertices=false}={}) {
  // Allow the eight collapsed closing faces in the reviewed WASM meshes
  // without increasing the viewport packet limit.
  const limit=2048,rawLimit=limit+(skipRepeatedVertices?8:0);
  if(!Number.isInteger(count) || count<4 || count>rawLimit)throw Error('Invalid µcad mesh envelope');
  const bytes=new Uint8Array(84+50*count);
  const data=new DataView(bytes.buffer);
  const edges=new Set();
  let volume=0,kept=0;
  for(let i=0;i<count;i++){
    const points=triangle(i).map(v=>v.map(Math.fround));
    if(points.length!==3 || points.some(p=>p.length!==3 ||
      p.some(v=>!Number.isFinite(v) || Math.abs(v)>1000)))throw Error('Invalid µcad coordinate');
    // 0.7.1 extrudes repeated closing points on both the outline and bore.
    // Discard only exact coincidences. Every remaining edge must still pair.
    if(skipRepeatedVertices && new Set(points.map(String)).size<3)continue;
    if(kept===limit)throw Error('Too many µcad triangles');
    points.forEach((p,j)=>p.forEach((v,k)=>data.setFloat32(96+kept*50+j*12+k*4,v,true)));
    kept++;
    const [a,b,c]=points;
    for(let k=0;k<3;k++){
      const edge=`${points[k]}:${points[(k+1)%3]}`;
      if(edges.has(edge))throw Error('Repeated µcad mesh edge');
      edges.add(edge);
      const j=(k+1)%3,l=(k+2)%3;
      volume+=a[k]*(b[j]*c[l]-b[l]*c[j])/6;
    }
  }
  for(const edge of edges){
    const [a,b]=edge.split(':');
    if(a===b || !edges.has(`${b}:${a}`))throw Error('Open µcad mesh');
  }
  if(kept<4 || !(volume>0))throw Error('Invalid µcad volume');
  data.setUint32(80,kept,true);
  return {bytes:[...bytes.subarray(0,84+50*kept)],volume,discarded:count-kept};
}

// Keep at most one active build and one pending edit. The form associates
// each promise with its own DraftId and ignores superseded replies.
export function latest(render) {
  let running=false,pending;
  async function drain(job) {
    running=true;
    while(job) {
      try { job.done(await render(job.values)); }
      catch(error) {
        console.error('µcad preview failed:',error.message);
        job.done(null);
      }
      job=pending;
      pending=undefined;
    }
    running=false;
  }
  return values=>new Promise(done=>{
    if(!running) return void drain({values,done});
    pending?.done(null);
    pending={values,done};
  });
}
