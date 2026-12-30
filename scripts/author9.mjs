// DIST=isolated-studio CAD=matched-cli node scripts/author9.mjs FRESH_DIR
// Only the second, clean browser process receives the first process's download.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {existsSync, mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {serve, session} from './browser05.mjs';
import {plate} from './author_plate9.mjs';
import {bushing} from './author_bushing9.mjs';
import {inspectHistory} from './author_history9.mjs';
import {repair} from './author_repair9.mjs';

const [dir,only] = process.argv.slice(2), {DIST,CAD} = process.env;
assert(dir && CAD && DIST && !existsSync(join(DIST,'customizer')));
assert(!only || ['plate','bushing'].includes(only));
mkdirSync(dir);
const file = (...keys) => join(dir,...keys);
const write = (name,data) => writeFileSync(file(name),JSON.stringify(data,null,2)+'\n',{flag:'wx'});
const read = name => JSON.parse(readFileSync(file(name)));
// The replay parent separately enforces a 15 s child deadline per command.
const cli = (...args) => JSON.parse(execFileSync(CAD,['--json',...args],{
  timeout:args[0]==='solid' && args[1]==='replay' ? 60000 : 15000,killSignal:'SIGKILL',maxBuffer:4<<20,
}));
const report = {pass:false,runs:[],downloads:{},stages:{}};
const server = await serve(DIST,{'Cache-Control':'no-store'});

// Read the app's public debug receipts, including edits between exports.
function observe() {
  const trace = window.authorTrace = {states:[],jobs:[],stopped:[]};
  new MutationObserver(() => {
    const h = document.querySelector('.inputs[data-command]')?.dataset;
    if (!h || document.querySelector('.new-solid')) return;
    const e = JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
    const frame = JSON.parse(document.querySelector('.stage section')?.dataset.frame || '{}');
    if (!e.can_export || e.accepted!==e.revision || e.manifest?.revision!==e.accepted ||
        frame.revision!==e.accepted || e.manifest.configuration.model!=='solid-part' ||
        trace.states.at(-1)?.job===e.accepted) return;
    trace.states.push({job:e.accepted,revision:+h.revision,undo:+h.undo,redo:+h.redo,
      command:JSON.parse(h.command||'null'),ms:performance.now(),memory:window.testMemory?.buffer.byteLength,
      volume:e.manifest.parts[0].volume_mm3,design:e.manifest.configuration});
  }).observe(document,{subtree:true,attributes:true,childList:true,
    attributeFilter:['data-command','data-frame','data-engine','data-revision']});
  let serial=0;
  window.Worker = class extends Worker {
    constructor(...args) {
      super(...args);
      this.id=++serial;
      this.addEventListener('message',({data})=>{
        const job=trace.jobs.findLast(j=>j.worker===this.id && j.epoch===data.epoch &&
          j.request===data.request && j.revision===data.revision);
        if (job) Object.assign(job,{end:performance.now(),bytes:data.bytes?.byteLength});
      });
    }
    postMessage(data,...rest) {
      const {kind,epoch,request,revision}=data;
      trace.jobs.push({worker:this.id,kind,epoch,request,revision,start:performance.now()});
      super.postMessage(data,...rest);
    }
    terminate() {
      trace.stopped.push({worker:this.id,ms:performance.now()});
      super.terminate();
    }
  };
}

function replay(task,states,fresh=false) {
  const [first,...rest]=states;
  assert.deepEqual([first.revision,first.undo,first.redo,first.command],[0,0,0,null]);
  write(task+'-source.json',first.design);
  const commands=rest.map(({command,revision,undo,redo},i)=>{
    assert.equal(revision,i+1);
    assert.equal(command.expected_revision,i);
    const action=command.action;
    assert.equal(undo,states[i].undo+(action==='undo' ? -1 : 1));
    assert.equal(redo,action==='undo' ? states[i].redo+1 : action==='redo' ? states[i].redo-1 : 0);
    return command;
  });
  if (fresh) {
    assert.deepEqual(states.at(-1).design,first.design);
    assert.equal(states.at(-1).undo,0);
  } else {
    assert.deepEqual(commands.slice(-2).map(c=>c.action),['undo','redo']);
    assert.deepEqual(states.at(-1).design,states.at(-3).design);
    assert.deepEqual(states.at(-2).design,states.at(-4).design);
  }
  write(task+'-commands.json',commands);
  const out=task+'-replay';
  const result=cli('solid','replay',file(task+'-commands.json'),'--source',file(task+'-source.json'),
    '--evaluate','--out',file(out));
  assert.equal(result.accepted,commands.length);
  assert.equal(result.changes.length,commands.length);
  assert.deepEqual(read(out+'/design.json'),states.at(-1).design);
  for (const [i,row] of result.changes.entries()) {
    const state=rest[i], path=`${task}-r${state.revision}.json`;
    write(path,state.design);
    const {plan}=cli('solid','explain',file(path));
    assert.equal(row.signature,plan.signature);
    assert.equal(row.revision,state.revision);
    assert(row.work.kernel_calls>0 && Math.abs(state.volume-row.build.Ok)<.001);
  }
  write(out+'.json',result);
  return result.accepted;
}

async function tour(task,author,expected) {
  const {browser,page:p,errors}=await session({noGpu:true});
  const label=task+(expected ? '-fresh' : '-blank');
  const run={label,browser:browser.version(),errors,requests:[],stages:[],downloads:0};
  report.runs.push(run);
  const url=server.root+'/cad-studio/?parts&debug&model=solid-part';
  const engine=()=>p.locator('main').evaluate(el=>JSON.parse(el.dataset.engine));
  const click=id=>p.click('#'+id);
  const shot=name=>p.screenshot({path:file(name+'.png'),animations:'disabled'});
  const ready=async(after=-1)=>{
    await p.waitForFunction(after=>{
      const e=JSON.parse(document.querySelector('main')?.dataset.engine || '{}');
      return e.can_export && e.accepted>after && e.revision===e.accepted &&
        e.manifest?.revision===e.accepted && document.querySelector('main:not([inert]) #prepare:enabled') &&
        JSON.parse(document.querySelector('.stage section')?.dataset.frame||'{}').revision===e.accepted;
    },after);
    return (await engine()).manifest;
  };
  async function download(control,name) {
    assert(!existsSync(file(name)));
    const [dl]=await Promise.all([p.waitForEvent('download'),control.click()]);
    await dl.saveAs(file(name));
    report.downloads[name]=dl.suggestedFilename();
    return readFileSync(file(name));
  }
  async function checkpoint(name) {
    const m=await ready(), doc=m.configuration;
    mkdirSync(file(name));
    assert.equal(doc.model,'solid-part');
    assert.equal(doc.model_version,2);
    assert.deepEqual(m.parts.map(part=>[part.id,part.reference]),[['root',false]]);
    const path=name+'/design.json';
    await download(p.locator('#save'),path);
    assert.deepEqual(read(path),doc);
    const {plan}=cli('solid','explain',file(path));
    const solutions=Object.values(plan.solutions);
    assert.equal(solutions.length,task==='plate' && name!=='plate-stock' ? 2 : 1);
    for (const s of solutions) {
      assert.deepEqual([s.freedom,s.redundant.length],[0,0]);
      assert(Number.isFinite(s.residual_mm) && s.residual_mm>=0 && s.residual_mm<=1e-7);
    }
    write(name+'/plan.json',plan);
    write(name+'/studio.json',m);
    await p.selectOption('#target','root');
    await p.selectOption('#format','step');
    const step=await download(p.locator('#export'),name+'/studio.step');
    assert.match(step.toString('ascii',0,40),/ISO-10303-21;/);
    assert.deepEqual(await ready(),m);
    const native=cli('generate',file(path),'--format','step,3mf','--out',file(name,'native'));
    assert.deepEqual(native.configuration,doc);
    const volume=m.parts[0].volume_mm3;
    assert(Math.abs(volume-native.parts[0].volume_mm3)<.001);
    const state=await p.evaluate(()=>authorTrace.states.at(-1));
    assert.deepEqual(state.design,doc);
    report.stages[name]={source:plan.source,signature:plan.signature,volume,job:m.revision,revision:state.revision};
    run.stages.push(name);
    await shot(name);
    console.log(name,state.revision,volume);
    return doc;
  }
  async function prepare(name,doc) {
    await click('prepare');
    const area=p.locator('#workspace');
    await p.locator('#bed').waitFor();
    assert.equal(await area.locator('.prep-row').count(),1);
    assert(await p.isDisabled('#export-plate'));
    await p.selectOption('#printer','Bambu Lab A1');
    await click('arrange');
    await area.getByText('Placement checked · 1 on this plate',{exact:true}).waitFor();
    await click('save-plan');
    await area.getByText('Plan committed to project',{exact:true}).waitFor();
    await p.waitForFunction(()=>document.querySelector('#save-status')?.textContent==='Saved locally');
    const backup=name+'/project.cadproject.json';
    await download(area.getByRole('button',{name:'Private backup',exact:true}),backup);
    const project=read(backup);
    assert.equal(project.project_version,2);
    assert.equal(project.documents.length,1);
    const [d]=project.documents;
    assert.deepEqual(d.design,doc);
    assert.deepEqual([d.id,d.plan.document,d.plan.revision],[project.active,d.id,d.revision]);
    const check=cli('prepare','validate',file(backup));
    assert(check.valid && !check.partial);
    assert.equal(check.prediction.status,'no_risk_detected');
    assert.deepEqual(check.plates,[{plate:1,quantity:1}]);
    write(name+'/validation.json',check);
    for (const folder of ['planned','planned-repeat'])
      assert.deepEqual(cli('prepare','export',file(backup),'--plate','1','--out',file(name,folder)),check);
    assert(readFileSync(file(name,'planned/plate-001.3mf')).equals(readFileSync(file(name,'planned-repeat/plate-001.3mf'))));
    await shot(name+'-arranged');
    const plate=p.locator('#export-plate:enabled');
    const bytes=await download(plate,name+'/prepare.3mf');
    assert(bytes.equals(await download(plate,name+'/repeat.3mf')));
    await area.getByRole('button',{name:'← Design',exact:true}).click();
    await area.waitFor({state:'detached'});
    const before=await ready();
    assert.deepEqual(before.configuration,doc);
    await click('assembly-snapshot');
    await p.locator('#extract-part').waitFor();
    const assembly=await ready(before.revision);
    assert.equal(assembly.configuration.model,'assembly');
    assert.equal(assembly.instances.length,1);
    assert.deepEqual(assembly.configuration.parameters.definitions.map(d=>d.component),[doc]);
    assert.equal(assembly.parts.length,1);
    assert(Math.abs(assembly.parts[0].volume_mm3-before.parts[0].volume_mm3)<.001);
    await download(p.locator('#save'),name+'/assembly.json');
    assert.deepEqual(read(name+'/assembly.json'),assembly.configuration);
    const generated=cli('generate',file(name,'assembly.json'),'--format','step,3mf','--out',file(name,'snapshot'));
    assert.deepEqual(generated.configuration,assembly.configuration);
    assert.equal(generated.instances.length,1);
    await shot(name+'-assembly');
  }
  try {
    await p.setViewportSize({width:1440,height:960});
    await p.addInitScript(observe);
    p.on('request',req=>run.requests.push(req.url()));
    p.on('download',()=>run.downloads++);
    p.on('dialog',d=>{
      if (d.type()==='confirm' && d.message().startsWith('Save locally in this profile and origin?'))
        return d.accept();
      errors.push(`${d.type()}: ${d.message()}`);
      return d.dismiss();
    });
    await p.goto(url+(expected ? '' : '&new'));
    let doc;
    if (!expected) {
      await p.locator('.new-solid').waitFor();
      await p.locator('#stage-parameters:enabled').waitFor();
      doc=await author({page:p,checkpoint,shot});
      run.trace=await p.evaluate(()=>authorTrace);
      run.commands=replay(task,run.trace.states);
      assert.equal(run.commands,task==='plate' ? 9 : 5);
      assert.deepEqual(doc,run.trace.states.at(-1).design);
    } else {
      const start=await ready();
      await p.setInputFiles('#import',file(task+'-redo','design.json'));
      assert.deepEqual((await ready(start.revision)).configuration,expected);
      doc=await checkpoint(task+'-reopened');
      assert.deepEqual(doc,expected);
      assert(await p.isDisabled('#part-undo') && await p.isDisabled('#part-redo'));
      const edit=doc.parameters.parameters.find(p=>p.symbol===(task==='plate' ? 'width' : 'radius'));
      await click('row-'+edit.id);
      await p.fill('#part-text',task==='plate' ? '80mm' : '7mm');
      const job=(await engine()).revision;
      await click('part-apply');
      const changed=await ready(job);
      assert.deepEqual(changed.configuration,read((task==='plate'?'plate-80':'bushing-full-7')+'/design.json'));
      await click('part-undo');
      assert.deepEqual((await ready(changed.revision)).configuration,expected);
      await inspectHistory({page:p,task,doc,ready,shot});
      if (task==='plate') await repair({page:p,task,doc,ready,shot});
      run.trace=await p.evaluate(()=>authorTrace);
      const imported=run.trace.states.findIndex(s=>s.job===report.stages[task+'-reopened'].job);
      assert(imported>=0);
      run.commands=replay(label,run.trace.states.slice(imported),true);
      assert.equal(run.commands,task==='plate' ? 22 : 2);
    }
    const name=task+(expected ? '-reopened' : '-redo');
    await prepare(name,doc);
    assert(!run.requests.some(url=>url.includes('/customizer/')));
    assert.deepEqual(errors,[]);
    return doc;
  } catch (e) {
    await shot(label+'-failure').catch(()=>{});
    run.failure=String(e);
    run.text=await p.locator('body').innerText().catch(()=>null);
    run.trace=await p.evaluate(()=>authorTrace).catch(()=>null);
    throw e;
  } finally { await browser.close(); }
}

try {
  for (const [task,author] of Object.entries({plate,bushing})) {
    if (only && only!==task) continue;
    const expected=await tour(task,author);
    await tour(task,author,expected);
    assert(readFileSync(file(task+'-redo','prepare.3mf')).equals(readFileSync(file(task+'-reopened','prepare.3mf'))));
  }
  assert.equal(report.runs.reduce((n,r)=>n+r.downloads,0),Object.keys(report.downloads).length);
  report.pass=true;
} finally {
  write('author9.json',report);
  server.close();
}
