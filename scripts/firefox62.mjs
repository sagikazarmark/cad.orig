// Stock Firefox + geckodriver, ephemeral automation profile.
import {serve} from './browser05.mjs';
import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const server=await serve(process.env.DIST);
const driver=spawn('geckodriver',['--port','0'],{stdio:['ignore','pipe','inherit']});
let url;
async function request(path,data,method='POST'){
  const res=await fetch(url+path,{method,signal:AbortSignal.timeout(30000),
    headers:{'Content-Type':'application/json'},body:JSON.stringify(data)});
  const {value}=await res.json();
  if(!res.ok)throw Error(value.message);
  return value;
}
async function wait(selector){
  for(let i=0;i<150;i++){
    const list=await request('/elements',{using:'css selector',value:selector});
    if(list.length)return Object.values(list[0])[0];
    await delay(100);
  }
  throw Error(`Missing ${selector}`);
}
async function click(selector){await request('/element/'+await wait(selector)+'/click',{});}
try{
  for await(const line of createInterface({input:driver.stdout})){
    const match=line.match(/Listening on (127\.0\.0\.1:\d+)/);
    if(match){url=`http://${match[1]}/session`;break;}
  }
  const session=await request('',{capabilities:{alwaysMatch:{browserName:'firefox',
    'moz:firefoxOptions':{binary:process.env.FIREFOX,args:process.env.HEADED==='1'?[]:['-headless']}}}});
  url+='/'+session.sessionId;
  try{
    await request('/url',{url:server.root+'/cad-studio/?parts&debug&new'});
    await click('.inputs fieldset button');
    await click('#part-apply');
    await wait('#export:enabled');
    await click('#row-p1');
    const input='/element/'+await wait('#part-text');
    await request(input+'/clear',{});
    await request(input+'/value',{text:'50mm'});
    await click('#part-apply');
    await wait('.inputs[data-revision="1"]');
    await wait('#export:enabled');
    const e=await request('/execute/sync',{script:`return JSON.parse(document.querySelector('main').dataset.engine)`,args:[]});
    const volume=e.manifest.parts[0].volume_mm3;
    assert(Math.abs(volume-7500)<.001);
    let frame=null;
    for(let i=0;i<50;i++){
      frame=await request('/execute/sync',{script:`return JSON.parse(document.querySelector('section[data-frame]')?.dataset.frame||'{}').revision??null`,args:[]});
      if(frame===e.revision)break;
      await delay(100);
    }
    const result={version:session.capabilities.browserVersion,volume,revision:e.revision,frame};
    if(process.env.HEADED==='1')assert.equal(frame,e.revision);
    console.log(result);
    fs.writeFileSync(process.argv[2],JSON.stringify(result));
  }finally{await request('',undefined,'DELETE');}
}finally{driver.kill();server.close();}
