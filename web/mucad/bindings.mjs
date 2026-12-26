// Shared by the native fixture and the standalone WebAssembly worker.
const fields=new Map([
  ['width',['Plate width',10,200,1]],
  ['height',['Plate height',25,150,1]],
  ['thickness',['Stock thickness',1,20,0.5]],
  ['diameter',['Bore diameter',1,16,0.5]],
]);

export function mountDescriptor(source,description,rows) {
  if(!description || rows.length!==fields.size)throw Error('Missing µcad dimensions');
  const defaults={},properties={},order=[];
  for(const row of rows){
    const match=/^([a-z]+) = (\d+(?:\.\d+)?)mm$/.exec(row);
    if(!match || !fields.has(match[1]) || order.includes(match[1]))
      throw Error('Unexpected µcad parameter declaration');
    const [,key,literal]=match;
    const [label,minimum,maximum,step]=fields.get(key);
    properties[key]={type:'number',title:label,minimum,maximum,'x-unit':'mm','x-step':step};
    defaults[key]=Number(literal);
    order.push(key);
  }
  const presets=[
    {name:'Wide',values:{...defaults,width:100}},
    {name:'Compact',values:{width:60,height:40,thickness:4,diameter:6}},
  ];
  argumentsFor(defaults);
  for(const preset of presets)argumentsFor(preset.values);
  return {
    identity:{source,id:'mount',revision:'1'},
    name:'Mounting plate',description,field_order:order,defaults,presets,
    schema:{$schema:'https://json-schema.org/draft/2020-12/schema',type:'object',
      properties,required:order,additionalProperties:false},
  };
}

export function argumentsFor(values) {
  if(!values || typeof values!=='object' || Array.isArray(values) ||
      Object.keys(values).length!==fields.size)throw Error('Expected all four dimensions');
  const args=[];
  for(const [key,[,lo,hi]] of fields){
    const n=values[key];
    if(!Object.hasOwn(values,key) || !Number.isFinite(n) || n<lo || n>hi)
      throw Error(`Invalid µcad dimension: ${key}`);
    args.push(`${key} = ${n}mm`);
  }
  return `Mount(${args.join(', ')});`;
}

export function clearance(values) {
  return {issue:{path:'/width',code:'microcad.clearance',warning:false,
    message:`Leave material around the bore. Set the width above ${12+values.diameter/2} mm.`}};
}

// Binary STL is an internal bridge to Packet, never a manufacturing export.
// Leave normals zero so the viewport reconstructs them from the winding.
export function previewMesh(count,triangle,{skipRepeatedVertices=false}={}) {
  if(!Number.isInteger(count) || count<4 || count>2048)throw Error('Invalid µcad mesh envelope');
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
