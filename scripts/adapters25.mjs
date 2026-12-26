// Isolate JS evaluation from WebAssembly compilation and inline bootstrap policy.
import {serve, session, frames} from './browser05.mjs';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import {resolve} from 'node:path';

const dist = resolve(process.argv[2] || 'dist');
const hashes = ['forms','customizer'].map(name => {
  const html = readFileSync(`${dist}/${name}/index.html`, 'utf8');
  const script = html.match(/<script type="module">([^]*?)<\/script>/)[1];
  return `'sha256-${createHash('sha256').update(script).digest('base64')}'`;
});
const policy = `default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; worker-src 'self'; script-src 'self' 'wasm-unsafe-eval' ${hashes.join(' ')}`;
const logs = [];
for (const strict of [true,false]) {
  const csp = policy + (strict ? '' : " 'unsafe-eval'");
  const server = await serve(dist, {'Content-Security-Policy':csp});
  const {browser,page:p,errors} = await session({noGpu:process.env.NO_GPU==='1'});
  const log = {strict, csp, browser:browser.version(), errors};
  logs.push(log);
  try {
    await p.addInitScript(()=>{
      window.violations = [];
      document.addEventListener('securitypolicyviolation', e => {
        violations.push([e.effectiveDirective,e.blockedURI]);
      });
      // Force both fractional durations in the actual flattened worker decoder.
      window.Worker = class extends Worker {
        constructor(...args) {
          super(...args);
          this.addEventListener('message', ({data})=>{
            if (!data.meta) return;
            const m = JSON.parse(data.meta);
            if (m.kind==='preview') m.encoding = 0.125;
            if (m.kind==='artifact') m.ms = 0.375;
            data.meta = JSON.stringify(m);
          });
        }
      };
    });
    await p.goto(server.root+'/forms/');
    await p.waitForFunction(()=>window.violations.length || document.querySelector('output[data-valid]'));
    if (strict) {
      await p.waitForFunction(()=>window.violations.length);
      log.violations = await p.evaluate(()=>window.violations);
      assert(log.violations.every(([d,b])=>d==='script-src' && b==='eval'));
      continue;
    }
    const preset = p.getByRole('combobox',{name:'Preset'});
    const tempo = p.locator('input[name="/tempo"]');
    const focused = field => field.evaluate(el=>document.activeElement===el);
    for (let i=0;i<2;i++) {
      await tempo.fill('5.');
      await preset.focus();
      await preset.selectOption({label:'Slow warm-up'});
      await p.waitForFunction(()=>Number(document.querySelector('[name="/tempo"]').value)===64);
      assert(await focused(preset));
      assert.equal(await preset.inputValue(),'');
    }
    log.preset = 'repeated after invalid edit; placeholder and focus restored';
    await tempo.focus();
    await tempo.dispatchEvent('keydown',{key:'ArrowUp',isComposing:true,bubbles:true});
    assert.equal(Number(await tempo.inputValue()),64);
    log.formsViolations = await p.evaluate(()=>window.violations);
    assert.deepEqual(log.formsViolations,[]);
    await p.goto(server.root+'/customizer/?model=assembly&debug');
    const ready = revision => p.waitForFunction(prev=>{
      const e = JSON.parse(document.querySelector('main')?.dataset.engine || 'null');
      return e?.can_export && e.accepted>prev &&
        JSON.parse(document.querySelector('section')?.dataset.frame || 'null')?.revision===e.accepted;
    },revision);
    await ready(0);
    const engine = ()=>p.evaluate(()=>JSON.parse(document.querySelector('main').dataset.engine));
    const start = await engine();
    assert.equal(start.encoding,0.125);
    await p.context().setOffline(true);
    const view = p.locator('#orientation');
    const front = async (popup=true) => {
      const draws = (await frames(p))[0].draws;
      await view.focus();
      // The customizable picker opens on the first arrow. A classic
      // select after orbit advances from the placeholder to Isometric.
      await p.keyboard.press('ArrowDown');
      await p.keyboard.press('ArrowDown');
      if (popup) await p.keyboard.press('Enter');
      assert.equal(await view.inputValue(),'Front');
      await p.waitForFunction(n=>JSON.parse(document.querySelector('section').dataset.frame).draws>n,draws);
      assert(await focused(view));
      assert.equal((await frames(p))[0].uploaded,0);
    };
    await front();
    const image = ()=>p.locator('canvas').screenshot();
    const a = await image();
    await p.click('#reset-view');
    await p.waitForFunction(()=>document.querySelector('#orientation').value==='Isometric');
    assert(!(await image()).equals(a));
    await front();
    assert((await image()).equals(a));
    const box = await p.locator('canvas').boundingBox();
    await p.mouse.move(box.x+100,box.y+100);
    await p.mouse.down();
    await p.mouse.move(box.x+160,box.y+125,{steps:5});
    await p.mouse.up();
    await p.waitForFunction(()=>!document.querySelector('#orientation').value);
    assert(!(await image()).equals(a));
    await p.addStyleTag({content:'select.select,select.select::picker(select){appearance:auto}'});
    await front(false);
    assert((await image()).equals(a));
    log.view = 'Front, reset, Front, orbit, classic ArrowDown twice; same pixels and focus';
    const field = name=>p.locator(`input[name="${name}"]`);
    const name = field('name');
    await name.selectText();
    const cdp = await p.context().newCDPSession(p);
    await cdp.send('Input.imeSetComposition',{text:'面', selectionStart:1, selectionEnd:1});
    await name.dispatchEvent('keydown',{key:'Escape', isComposing:true,bubbles:true});
    assert.equal(await name.inputValue(),'面');
    await cdp.send('Input.insertText',{text:'面板'});
    assert(await focused(name));
    assert.equal(await name.inputValue(),'面板');
    await field('x').fill('-1.');
    await field('x').pressSequentially('05');
    assert.equal(await field('x').inputValue(),'-1.05');
    await p.getByRole('button',{name:'Apply',exact:true}).click();
    await ready(start.accepted);
    const applied = (await engine()).manifest.instances[0];
    assert.equal(applied.pose.translation[0],-1.05);
    assert.equal(applied.name,'面板');
    log.offline = {name:applied.name,x:applied.pose.translation[0]};
    const [download] = await Promise.all([p.waitForEvent('download'),p.click('#export')]);
    assert.equal(await download.failure(),null);
    assert.equal((await engine()).artifact.ms,0.375);
    log.durations = [start.encoding,(await engine()).artifact.ms];
    log.customizerViolations = await p.evaluate(()=>window.violations);
    assert.deepEqual(log.customizerViolations,[]);
    assert.deepEqual(errors,[]);
  } finally {
    await browser.close();
    server.close();
    console.error(JSON.stringify(log).slice(0,600));
  }
}
console.log(JSON.stringify(logs,null,2));
