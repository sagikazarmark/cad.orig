// Native-only experiment. Only the reviewed source below is executable.
// The browser supplies a complete object of numbers, never code or paths.
import {execFile} from 'node:child_process';
import {mkdtemp,readFile,rm,stat,writeFile} from 'node:fs/promises';
import {join,resolve} from 'node:path';
import {promisify,stripVTControlCharacters} from 'node:util';
import {callFor,previewMesh} from '../web/mucad/bindings.mjs';

const execute=promisify(execFile);
const cli=resolve('target/microcad-0.5.1/bin/microcad');
const fields=new Map([
  ['width',['Plate width',10,200,1]],
  ['height',['Plate height',25,150,1]],
  ['thickness',['Stock thickness',1,20,0.5]],
  ['diameter',['Bore diameter',1,16,0.5]],
]);

// 0.5.1 has no JSON interface for parameters. Its mdbook generator resolves
// the signature. Accept only the reviewed, defaulted mm arguments.
export function descriptor(doc) {
  const [title,description,heading,...rows]=doc.trim().split(/\n+/);
  if(title!=='# Mount' || !description || heading!=='## Parameters' || rows.length!==fields.size)
    throw Error('Unsupported µcad documentation layout');
  const defaults={},properties={},order=[];
  for(const row of rows){
    const match=/^- ([a-z]+) = (\d+(?:\.\d+)?)mm$/.exec(row);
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
  const model={
    identity:{source:'microcad-0.5.1',id:'mount',revision:'1'},
    name:'Mounting plate',description,field_order:order,defaults,presets,
    schema:{$schema:'https://json-schema.org/draft/2020-12/schema',type:'object',
      properties,required:order,additionalProperties:false},
  };
  for(const values of [defaults,...presets.map(p=>p.values)])callFor({part:'Mount',descriptor:model},values);
  return model;
}

export function mesh(text) {
  const lines=text.trimEnd().split('\n');
  if(lines[0]!=='solid' || lines.at(-1)!=='endsolid')throw Error('Invalid µcad mesh envelope');
  const vector=(line,tag)=>{
    const tokens=line.trim().split(/\s+/);
    const v=tokens.splice(-3).map(Number);
    if(tokens.join(' ')!==tag || v.length!==3 || !v.every(Number.isFinite))
      throw Error('Invalid µcad vector');
    return v;
  };
  return previewMesh((lines.length-2)/7,i=>{
    const line=1+7*i;
    vector(lines[line],'facet normal');
    if(lines[line+1].trim()!=='outer loop' || lines[line+5].trim()!=='endloop' ||
        lines[line+6]!=='endfacet')throw Error('Invalid µcad facet');
    return [0,1,2].map(j=>vector(lines[line+2+j],'vertex'));
  });
}

async function bounded(path,limit) {
  const info=await stat(path);
  if(!info.isFile() || !info.size || info.size>limit)throw Error('Unexpected µcad output size');
  return readFile(path,'utf8');
}

export async function openProvider(run) {
  const source=await bounded('examples/microcad/mount.µcad',16*1024);
  const home=await mkdtemp(join(resolve(run),'provider-'));
  const invoke=(cwd,...args)=>execute(cli,args,{
    cwd,env:{HOME:home,XDG_CONFIG_HOME:join(home,'.config')},
    timeout:10000,killSignal:'SIGKILL',maxBuffer:65536,
  });
  const {stdout}=await invoke(home,'--version');
  if(stdout.trim()!=='microcad 0.5.1')throw Error('Expected microcad 0.5.1');
  await writeFile(join(home,'mount.µcad'),source);
  const docs=await invoke(home,'doc','mount.µcad','--no-std','-g','mdbook','-o','docs');
  if(/error/i.test(docs.stderr))throw Error('µcad could not describe Mount');
  const model=descriptor(await bounded(join(home,'docs/src/Mount.md'),4096));
  async function render(values) {
    const call=callFor({part:'Mount',descriptor:model},values);
    const cwd=await mkdtemp(join(home,'build-'));
    try {
      await writeFile(join(cwd,'part.µcad'),`${source}\n${call}\n`);
      const {stderr}=await invoke(cwd,'export','part.µcad','part.stl','--resolution','0.1mm');
      // Both check and export can exit successfully after a model error.
      const message=stripVTControlCharacters(stderr).trim();
      if(message.includes('Assertion failed: Leave material around the bore.')){
        return {issue:{path:'/width',code:'microcad.clearance',warning:false,
          message:`Leave material around the bore. Set the width above ${12+values.diameter/2} mm.`}};
      }
      if(!message.endsWith('Exported `part.stl` successfully.') || /error:/i.test(message))
        throw Error('µcad did not confirm the export');
      return mesh(await bounded(join(cwd,'part.stl'),512*1024));
    } finally {
      await rm(cwd,{recursive:true,force:true});
    }
  }
  return {model,render};
}
