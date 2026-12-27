import assert from 'node:assert/strict';
import test from 'node:test';
import {descriptor,mesh} from './microcad.mjs';
import {callFor,fieldIssue,latest,previewMesh} from '../web/mucad/bindings.mjs';

const doc=`# Mount

Example plate.

## Parameters

- height = 50mm
- width = 81.25mm
- thickness = 6mm
- diameter = 8mm
`;
const dims={height:50,width:81.25,thickness:6,diameter:8};
const argumentsFor=values=>callFor({part:'Mount',descriptor:descriptor(doc)},values);

test('resolved order and defaults come from µcad, binding uses argument names',()=>{
  const model=descriptor(doc);
  assert.deepEqual(model.defaults,dims);
  assert.deepEqual(model.field_order,Object.keys(dims));
  assert.equal(model.schema.properties.width['x-unit'],'mm');
  assert.equal(argumentsFor(model.defaults),
    'Mount(height = 50mm, width = 81.25mm, thickness = 6mm, diameter = 8mm);');
});

test('unexpected declarations and ambiguous documentation fail closed',()=>{
  for(const name of ['height','span','width: Length','Width'])
    assert.throws(()=>descriptor(doc.replace('width',name)));
  for(const value of ['1cm','0mm','201mm','a + b','42','80mm\n- count = 2'])
    assert.throws(()=>descriptor(doc.replace('81.25mm',value)));
  assert.throws(()=>descriptor(doc.replace('## Parameters','## Inputs')));
});

test('only complete bounded numeric calls can cross the process boundary',()=>{
  for(const width of ['80','80mm);',Infinity,NaN,null,{},[],true,9.999,201])
    assert.throws(()=>argumentsFor({...dims,width}));
  for(const invalid of [null,[],{width:80},{...dims,file:'part'}, {width:80,height:50,thickness:6,dia:8}])
    assert.throws(()=>argumentsFor(invalid));
});

test('signed degrees and positive millimetres bind with their own units',()=>{
  const properties={
    angle:{type:'number',minimum:-90,maximum:90,'x-unit':'°'},
    length:{type:'number',minimum:16,maximum:50,'x-unit':'mm'},
  };
  const entry={part:'Slot',descriptor:{field_order:['angle','length'],schema:{properties}}};
  const call=angle=>callFor(entry,{angle,length:32});
  for(const angle of [-90,-22.25,0,90])assert.equal(call(angle),`Slot(angle = ${angle}°, length = 32mm);`);
  for(const angle of [-91,90.01,NaN,Infinity,'-45','30°',false,null])assert.throws(()=>call(angle));
  properties.angle['x-unit']='rad';
  assert.throws(()=>call(0));
});

test('integer counts and booleans stay unitless and never coerce strings',()=>{
  const properties={
    sides:{type:'integer',minimum:3,maximum:12},
    drilled:{type:'boolean'},
    height:{type:'number',minimum:2,maximum:60,'x-unit':'mm'},
  };
  const entry={part:'Standoff',descriptor:{field_order:Object.keys(properties),schema:{properties}}};
  const call=edits=>callFor(entry,{sides:5,drilled:false,height:10.25,...edits});
  assert.equal(call({}),'Standoff(sides = 5, drilled = false, height = 10.25mm);');
  for(const sides of [0,2,13,3.5,'5',true,null,Infinity])assert.throws(()=>call({sides}));
  for(const drilled of [0,1,'false',null,[],{}])assert.throws(()=>call({drilled}));
  properties.sides['x-unit']='mm';
  assert.throws(()=>call({}));
});

test('only exact listed choice tokens can become quoted µcad arguments',()=>{
  const profile={type:'string',enum:['Square','Round']};
  const entry={part:'Socket',descriptor:{field_order:['profile'],schema:{properties:{profile}}}};
  const call=value=>callFor(entry,{profile:value});
  assert.equal(call('Square'),'Socket(profile = "Square");');
  for(const value of ['square','Other',null,1,false,['Square'],{}])assert.throws(()=>call(value));
  for(const value of ['{size}','"','Round\n','A B','a\\b','X'.repeat(65)]){
    profile.enum.push(value);
    assert.throws(()=>call(value));
  }
  delete profile.enum;
  assert.throws(()=>call('Round'));
});

test('the STL adapter rejects missing, open, flipped, duplicate and malformed facets',()=>{
  const a='0 0 0',b='1 0 0',c='0 1 0',d='0 0 1';
  const faces=[[a,c,b],[a,b,d],[a,d,c],[b,c,d]];
  const stl=triangles=>`solid\n${triangles.map(([x,y,z])=>
    `facet normal 0 0 0\nouter loop\nvertex ${x}\nvertex ${y}\nvertex ${z}\nendloop\nendfacet\n`).join('')}endsolid`;
  const text=stl(faces);
  const {volume,bytes}=mesh(text);
  assert.equal(volume,1/6);
  assert.equal(Buffer.from(bytes).readUInt32LE(80),4);
  for(const bad of ['',text.slice(0,-1),stl(faces.slice(1)),stl([...faces,faces[0]]),
    stl(faces.map(face=>face.toReversed())),text.replace('vertex 1','vertex NaN'),
    text.replace('vertex 1','vertex 2'),text.replace('endloop','end')])
    assert.throws(()=>mesh(bad));
});

test('a burst keeps a single active invocation and the newest pending edit',async ()=>{
  const gate=Promise.withResolvers();
  const calls=[];
  const submit=latest(async value=>{
    calls.push(value);
    await gate.promise;
    return value;
  });
  const jobs=[80,81,82,83].map(submit);
  assert.deepEqual(calls,[80]);
  gate.resolve();
  assert.deepEqual(await Promise.all(jobs),[80,null,null,83]);
  assert.deepEqual(calls,[80,83]);
});

test('named bindings and assertion paths follow the published fields',()=>{
  const model=descriptor(doc);
  model.field_order=['diameter','height'];
  const values={height:45,diameter:8};
  const build=part=>callFor({part,descriptor:model},values);
  assert.equal(build('Sleeve'),'Sleeve(diameter = 8mm, height = 45mm);');
  assert.throws(()=>build('Other();'));
  const issue=key=>fieldIssue(model,`Assertion failed: ${key}: Try a larger value.`);
  assert.equal(issue('height').path,'/height');
  assert.equal(issue('width'),null);
  assert.equal(issue('size/height'),null);
  model.schema.properties.height['x-unit']='cm';
  assert.throws(()=>build('Sleeve'));
});

test('WASM preview drops exact repeats only and validates the remaining surface',()=>{
  const a=[0,0,0],b=[1,0,0],c=[0,1,0],d=[0,0,1];
  const faces=[[a,c,b],[a,b,d],[a,d,c],[b,c,d],[a,a,b]];
  const render=()=>previewMesh(faces.length,i=>faces[i],{skipRepeatedVertices:true});
  assert.throws(()=>previewMesh(faces.length,i=>faces[i]));
  const {volume,bytes,discarded}=render();
  assert.equal(volume,1/6);
  assert.equal(discarded,1);
  assert.equal(bytes.length,84+4*50);
  faces[4]=[a,a,[NaN,0,0]];
  assert.throws(render);
  faces[4]=[a,[0,0,1e-6],b];
  assert.throws(render);
  faces.pop();
  faces[0]=[a,a,b];
  assert.throws(render);
});

test('only collapsed faces may exceed the viewport triangle budget',()=>{
  const options={skipRepeatedVertices:true};
  const face=i=>{
    const x=Math.floor(i/4);
    const a=[x,0,0],b=[x+0.5,0,0],c=[x,1,0],d=[x,0,1];
    return [[a,c,b],[a,b,d],[a,d,c],[b,c,d]][i%4];
  };
  assert.throws(()=>previewMesh(2049,face),/envelope/);
  assert.throws(()=>previewMesh(2049,face,options),/Too many/);
  assert.throws(()=>previewMesh(2057,face,options),/envelope/);
});
