// Linux Studio checks. See docs/m2/baseline.md for browser setup.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import fs from 'node:fs';
import {resolve} from 'node:path';
import {createInterface} from 'node:readline';
import {setTimeout as delay} from 'node:timers/promises';
import {PNG} from 'pngjs';
import {webkit} from 'playwright';
import {serve} from './browser05.mjs';

const out = resolve(process.env.RESULTS || 'out/compat1');
const timeout = 30000;
const models = {enclosure:'lid', 'nuc-rackmount':'left'};

async function until(label, probe) {
  const end = Date.now() + timeout;
  do {
    const result = await probe();
    if (result) return result;
    await delay(100);
  } while (Date.now() < end);
  throw Error(`Timed out: ${label}`);
}

// Use stock Firefox with a disposable profile and a per-run download directory.
async function firefox(run) {
  const dir = fs.mkdtempSync(`${out}/downloads-`);
  const driver = spawn(process.env.GECKODRIVER || 'geckodriver', ['--port','0'],
    {stdio:['ignore','pipe','inherit']});
  const lines = createInterface({input:driver.stdout});
  try {
    const host = await new Promise((ok, fail) => {
      driver.on('error', fail);
      driver.on('exit', code => fail(Error(`geckodriver exited: ${code}`)));
      lines.on('line', line => {
        const address = line.match(/Listening on (127\.0\.0\.1:\d+)/);
        if (address) ok(address[1]);
      });
    });
    let url = `http://${host}/session`;
    async function request(path, data, method='POST') {
      const response = await fetch(url+path, {method, signal:AbortSignal.timeout(timeout),
        headers:{'Content-Type':'application/json'}, body:JSON.stringify(data)});
      const {value} = await response.json();
      if (!response.ok) throw Error(`${path}: ${value.message}`);
      return value;
    }
    const prefs = {
      'browser.download.folderList':2, 'browser.download.dir':dir,
      'browser.download.useDownloadDir':true, 'browser.download.alwaysOpenPanel':false,
      'browser.helperApps.neverAsk.saveToDisk':'application/json,application/octet-stream',
    };
    const session = await request('', {capabilities:{alwaysMatch:{
      browserName:'firefox', 'moz:firefoxOptions':{binary:process.env.FIREFOX,prefs},
    }}});
    url += '/'+session.sessionId;
    async function click(selector, using='css selector') {
      const el = await request('/element', {using, value:selector});
      await request(`/element/${el['element-6066-11e4-a52e-4f735466cecf']}/click`, {});
    }
    try {
      await run({
        version:session.capabilities.browserVersion,
        geckodriver:session.capabilities['moz:geckodriverVersion'],
      }, {
        goto:url => request('/url', {url}),
        evaluate:fn => request('/execute/sync', {script:`return (${fn})()`,args:[]}),
        screenshot:async () => Buffer.from(await request('/screenshot', undefined, 'GET'), 'base64'),
        click,
        clear:() => click('//button[normalize-space(.)="Clear selection"]', 'xpath'),
        resize:(width=1280,height=960) => request('/window/rect', {width,height}),
        async download(selector, name) {
          await click(selector);
          const file = `${dir}/${name}`;
          return until(name, () => {
            if (fs.readdirSync(dir).some(f => f.endsWith('.part'))) return;
            if (fs.existsSync(file) && fs.statSync(file).size) return fs.readFileSync(file);
          });
        },
      });
    } finally { await request('', undefined, 'DELETE'); }
  } finally {
    driver.kill();
    fs.rmSync(dir, {recursive:true,force:true});
  }
}

async function wpe(run) {
  const browser = await webkit.launch({headless:process.env.GTK !== '1', executablePath:process.env.WEBKIT});
  try {
    const page = await browser.newPage({viewport:{width:1280,height:800}, acceptDownloads:true});
    await run({version:browser.version()}, {
      goto:url => page.goto(url),
      evaluate:fn => page.evaluate(fn),
      screenshot:() => page.screenshot(),
      click:selector => page.locator(selector).click(),
      clear:() => page.getByRole('button',{name:'Clear selection',exact:true}).click(),
      resize:(width=1280,height=800) => page.setViewportSize({width,height}),
      readback:(url,part) => readback(browser,url,part),
      async download(selector, name) {
        const [file] = await Promise.all([page.waitForEvent('download'),page.locator(selector).click()]);
        assert.equal(file.suggestedFilename(), name);
        return fs.readFileSync(await file.path());
      },
    });
  } finally { await browser.close(); }
}

// On a screenshot failure, repeat in a separate, instrumented page. Read the
// WebGL drawing buffer before the RAF callback returns control to the browser.
// This synchronous read changes timing, so it cannot make the original case pass.
async function readback(browser, url, part) {
  const page = await browser.newPage({viewport:{width:1280,height:800}});
  try {
    await page.addInitScript(() => {
      const raf = window.requestAnimationFrame.bind(window);
      window.requestAnimationFrame = callback => raf(time => {
        callback(time);
        if (!window.inspectSelection) return;
        const gl = document.querySelector('canvas')?.getContext('webgl2');
        if (!gl) return;
        const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight;
        const data = new Uint8Array(w*h*4);
        const previous = gl.getParameter(gl.READ_FRAMEBUFFER_BINDING);
        gl.bindFramebuffer(gl.READ_FRAMEBUFFER,null);
        gl.readPixels(0,0,w,h,gl.RGBA,gl.UNSIGNED_BYTE,data);
        gl.bindFramebuffer(gl.READ_FRAMEBUFFER,previous);
        let orange = 0;
        for (let i=0; i<data.length; i+=4) {
          if (data[i]>195 && data[i]-data[i+1]>28 && data[i+1]-data[i+2]>25) orange++;
        }
        window.maxOrange = Math.max(window.maxOrange || 0, orange);
      });
    });
    await page.goto(url);
    await page.waitForFunction(() => document.querySelector('[data-frame]')?.dataset.frame);
    await page.evaluate(() => { window.inspectSelection = true; });
    await page.locator(`[data-part="${part}"]`).click();
    await page.waitForFunction(() => JSON.parse(document.querySelector('[data-frame]').dataset.frame).hit);
    return await page.evaluate(() => {
      window.inspectSelection = false;
      return window.maxOrange;
    });
  } finally { await page.close(); }
}

// Runs in the page. A completed worker build alone does not establish a draw.
function state() {
  const find = s => document.querySelector(s);
  const engine = JSON.parse(find('[data-engine]')?.dataset.engine || 'null');
  const views = [...document.querySelectorAll('[data-frame]')].map(panel => {
    const canvas = panel.querySelector('canvas');
    const rect = canvas?.getBoundingClientRect();
    const frame = JSON.parse(panel.dataset.frame || 'null');
    const sized = rect?.width > 0 && rect.height > 0 &&
      Math.abs(canvas.width - rect.width * devicePixelRatio) <= 1 &&
      Math.abs(canvas.height - rect.height * devicePixelRatio) <= 1;
    return {frame, sized, rect:rect?.toJSON(), pixels:canvas && [canvas.width,canvas.height]};
  });
  const {frame,pixels} = views[0] || {};
  const field = find('input[type="checkbox"]:is([name="/ventilation"],[name="ventilation"])');
  const styles = [...document.querySelectorAll('link[rel~="stylesheet"]')];
  const missing = styles.filter(link => !link.sheet || link.sheet.disabled || !link.sheet.cssRules.length);
  const adapter = find('[data-frame] [data-adapter], [data-frame] .adapter');
  const exportEnabled = find('#export')?.disabled === false;
  return {
    failure:engine?.failure, status:engine?.status, model:find('#model')?.value,
    revision:engine?.revision, accepted:engine?.accepted, exportEnabled,
    ready:engine?.can_export && engine.accepted === engine.revision &&
      exportEnabled && !missing.length && views.length > 0 &&
      views.every(v => v.sized && v.frame?.revision === engine.accepted),
    styles:styles.map(link => link.getAttribute('href')),
    missing:missing.map(link => link.getAttribute('href')),
    ventilation:field && {name:field.name, checked:field.checked, disabled:field.disabled},
    config:engine?.manifest?.configuration, artifact:engine?.artifact, frame,
    selected:find('[data-part][aria-pressed=true]')?.dataset.part,
    adapter:frame?.adapter || adapter?.dataset.adapter || adapter?.textContent, navigatorGPU:!!navigator.gpu,
    pixels, views, dpr:devicePixelRatio, viewport:[innerWidth,innerHeight],
  };
}

// Sample only the canvas interior in the browser's composited screenshot.
function count({data,width,height}, rect, viewport) {
  const sx = width/viewport[0], sy = height/viewport[1];
  let blue = 0, orange = 0;
  for (let y=Math.ceil(rect.top*sy)+10; y<rect.bottom*sy-10; y++) {
    for (let x=Math.ceil(rect.left*sx)+10; x<rect.right*sx-10; x++) {
      if (x<rect.left*sx+110 && y>rect.bottom*sy-110) continue; // axes
      const i = 4*(y*width+x);
      const r = data[i], g = data[i+1], b = data[i+2];
      if (b>118 && b-r>20 && g-r>15) blue++; // exclude #425569 clear color
      if (r>195 && r-g>28 && g-b>25) orange++;
    }
  }
  return {blue,orange};
}

async function check(p, root, model, part, result, filename) {
  const url = `${root}/studio/?model=${model}&debug`;
  await p.resize();
  await p.goto(url);
  const wait = (label, test) => until(label, async () => {
    const s = await p.evaluate(state);
    if (!s.failure && s.ready && test(s)) {
      delete result.waitingFor;
      return s;
    }
    result.waitingFor = {label,status:s.status,revision:s.revision,accepted:s.accepted,
      drawn:s.frame?.revision,exportEnabled:s.exportEnabled,field:s.ventilation,
      pixels:s.pixels,adapter:s.adapter,missingCSS:s.missing};
    if (s.failure) throw Error(s.status);
  });
  const first = await wait('first frame and form', s =>
    s.adapter && s.frame.totalBytes > 0 && s.ventilation && !s.ventilation.disabled);
  const {adapter,navigatorGPU,pixels,dpr,frame,styles,ventilation} = first;
  Object.assign(result, {adapter,navigatorGPU,pixels,dpr,styles,field:ventilation.name});
  // Inspect the existing context only after a submitted GL frame. An early
  // getContext would lock the canvas to a backend and override its options.
  if (adapter.startsWith('WebGL2')) {
    result.gl = await p.evaluate(() => {
      const gl = document.querySelector('[data-frame] canvas').getContext('webgl2');
      const {antialias,preserveDrawingBuffer} = gl.getContextAttributes();
      return {antialias,preserveDrawingBuffer,platform:navigator.platform,vendor:navigator.vendor};
    });
  }
  if (ventilation.name === '/ventilation') assert(styles.length, 'Missing Studio stylesheet link');
  assert.equal(ventilation.checked, true);
  assert.equal(first.model, model);
  assert.equal(first.config.model, model);
  assert.equal(first.config.parameters.ventilation, true);
  assert(frame.triangles > 0);
  assert(!frame.hit);
  const capture = (s, test) => {
    const deadline = Date.now() + 3000;
    return until('screenshot', async () => {
      const image = await p.screenshot();
      const png = PNG.sync.read(image);
      const views = s.views.map(v => count(png,v.rect,s.viewport));
      if (views.every(test) || Date.now() >= deadline) return {image,colors:views[0],views};
    });
  };
  const initial = await capture(first, c => c.blue > 1000);
  result.initial = {revision:frame.revision,triangles:frame.triangles,...initial.colors};
  assert(initial.colors.blue > 1000, 'No visible model');

  await p.click(`[data-part="${part}"]`);
  const picked = await wait('selection', s => s.selected === part && s.frame.hit);
  const highlighted = c => c.orange > initial.colors.orange + 500;
  const selected = await capture(picked, highlighted);
  result.selection = {part,hit:picked.frame.hit,draws:picked.frame.draws,...selected.colors};
  fs.writeFileSync(`${filename}.png`, selected.image);
  // Keep the failure and continue the independent edit and download checks.
  // A second draw can expose a previous frame in WPE screenshots.
  if (!highlighted(selected.colors)) {
    result.error = 'No visible highlight after selection';
    await p.click('#edges');
    const next = await wait('edges off', s => s.frame.draws > picked.frame.draws);
    const extra = await capture(next, highlighted);
    result.afterEdgesClick = {draws:next.frame.draws,...extra.colors};
    fs.writeFileSync(`${filename}-edges.png`, extra.image);
  }

  await p.click(`input[type="checkbox"][name="${ventilation.name}"]`);
  const edited = await wait('ventilation off', s => s.frame.revision > frame.revision &&
    s.config.parameters.ventilation === false && s.ventilation?.checked === false);
  assert(!edited.frame.hit);
  assert(edited.frame.triangles > 0 && edited.frame.triangles !== frame.triangles);
  const after = await capture(edited, c => c.blue > 1000 && c.orange === initial.colors.orange);
  const revision = edited.frame.revision;
  result.ventilationOff = {revision,draws:edited.frame.draws,triangles:edited.frame.triangles,...after.colors};
  assert(after.colors.blue > 1000 && after.colors.orange === initial.colors.orange,
    'No visible unselected model after edit');

  const json = await p.download('#save', `${model}.json`);
  assert.deepEqual(JSON.parse(json), edited.config);
  result.jsonBytes = json.length;
  const step = await p.download('#export', `${model}-r${revision}.step`);
  const {artifact} = await wait('STEP artifact', s => s.artifact?.revision === revision);
  assert.equal(artifact.ext, 'step');
  assert.equal(step.length, artifact.bytes);
  assert.match(step.toString('ascii'), /^ISO-10303-21;[\s\S]*MANIFOLD_SOLID_BREP[\s\S]*END-ISO-10303-21;\s*$/);
  result.stepBytes = step.length;
  if (result.error && p.readback) result.separateWebGLReadbackOrange = await p.readback(url,part);
  if (model === 'enclosure' && !result.error) {
    await checkResize(p, wait, capture, revision, result, filename);
  }
}

// Exercise all three mounted canvases after the edit, without another build.
async function checkResize(p, wait, capture, revision, result, filename) {
  const samples = result.threeViews = {};
  async function sample(label, selected, before) {
    const s = await wait(label, s => s.views.length === 3 &&
      (selected ? s.selected === 'lid' : !s.selected) &&
      s.views.every(({frame,pixels},i) =>
        (selected ? frame.hit?.part === 1 : !frame.hit) &&
        (!before || (frame.draws > before.views[i].frame.draws &&
          pixels.every((value,j) => value !== before.views[i].pixels[j])))));
    assert.equal(s.revision,revision);
    const visible = selected ? c => c.orange > 500 : c => c.orange === 0 && c.blue > 1000;
    const shot = await capture(s,visible);
    samples[label] = {viewport:s.viewport,revision:s.revision,views:s.views.map(({pixels,frame},i) =>
      ({pixels,draws:frame.draws,hit:frame.hit,uploaded:frame.uploaded,...shot.views[i]}))};
    if (label === 'resized' || !shot.views.every(visible)) {
      fs.writeFileSync(`${filename}-${label}.png`, shot.image);
    }
    assert(shot.views.every(visible), `${label}: unexpected highlight in three views`);
    for (const {frame} of s.views) {
      assert.deepEqual(frame.hit,s.frame.hit);
      if (label !== 'mounted') assert.equal(frame.uploaded,0);
    }
    return s;
  }
  await p.click('#multi');
  await sample('mounted',false);
  await p.click('[data-part="lid"]');
  const selected = await sample('selected',true);
  await p.resize(1500,1024);
  await sample('resized',true,selected);
  await p.clear();
  await sample('cleared',false);
  await p.click('[data-frame]:nth-of-type(2) canvas');
  const picked = await wait('top view pick', s => s.views.length === 3 &&
    s.views[1].frame.pickMs != null && s.views.every(v => v.frame.hit));
  assert.equal(picked.revision,revision);
  assert.equal(picked.selected,'lid');
  for (const {frame} of picked.views) {
    assert.deepEqual(frame.hit,picked.frame.hit);
    assert.equal(frame.uploaded,0);
  }
  samples.topPick = picked.views.map(({frame}) => ({hit:frame.hit,uploaded:frame.uploaded}));
}

// Opt in so the same driver can still replay earlier static releases.
async function assembly(p, root, result, filename) {
  await p.resize(1500,1000);
  await p.goto(`${root}/studio/?model=assembly&multi&debug`);
  const ready = revision => until('three assembly frames',async()=>{
    const s = await p.evaluate(state);
    if (s.failure) throw Error(s.status);
    return s.ready && s.views.length===3 && s.revision>revision && s;
  });
  const first=await ready(0);
  result.adapter=first.adapter;
  assert.equal(first.config.model_version,2);
  await p.click('#handles');
  await until('assembly handles',()=>p.evaluate(()=>document.querySelectorAll('[data-handle]').length>=6));
  await p.click('[data-instance="spacer-left"]');
  const action=async label=>{
    const buttons=await p.evaluate(()=>Array.from(document.querySelectorAll('.inputs button'),(b,i)=>{
      b.dataset.testAction=i;
      return b.textContent.trim();
    }));
    assert(buttons.includes(label),label);
    await p.click(`[data-test-action="${buttons.indexOf(label)}"]`);
  };
  await action('Attach');
  await until('anchor selection',()=>p.evaluate(()=>document.querySelector('#parent-anchor')?.value));
  await p.evaluate(()=>{
    for (const [id,value] of [['child-anchor','bottom_center'],['parent-anchor','left_hole']]) {
      const el=document.getElementById(id);
      el.value=value;
      el.dispatchEvent(new Event('change',{bubbles:true}));
    }
  });
  await action('Preview alignment');
  await until('locked preview',()=>p.evaluate(()=>document.querySelectorAll('[data-marker]').length===3 &&
    document.querySelector('#export').disabled && document.querySelector('#save').disabled));
  await action('Confirm attachment');
  const linked=await ready(first.revision);
  result.attachment=linked.config.parameters.instances[1].attachment;
  assert.deepEqual(result.attachment,{parent:'base',parent_anchor:'left_hole',child_anchor:'bottom_center'});
  await p.click('[data-instance="base"]');
  await p.click('#measure');
  await p.click('[data-measure="left_hole"]');
  await p.click('[data-measure="right_hole"]');
  result.measurement=await until('measurement',()=>p.evaluate(()=>{
    const text=document.querySelector('#distance')?.textContent;
    return text?.includes('48.000 mm') && text;
  }));
  assert.equal((await p.evaluate(state)).revision,linked.revision);
  fs.writeFileSync(`${filename}.png`,await p.screenshot());
}

fs.mkdirSync(out, {recursive:true});
const server = await serve();
try {
  const targets=process.env.GTK==='1'?{gtk:wpe}:{firefox,webkit:wpe};
  for (const [name,launch] of Object.entries(targets)) {
    const base = `${out}/compat-${name}`;
    const report = {};
    try {
      await launch(async (info,p) => {
        Object.assign(report, info);
        for (const [model,part] of Object.entries(models)) {
          const result = report[model] = {};
          try {
            await check(p, server.root, model, part, result, `${base}-${model}`);
            if (result.error) process.exitCode = 1;
            console.log(name, model, result.error || 'passed');
          } catch (e) {
            result.error = e.message;
            console.error(name, model, e);
            process.exitCode = 1;
          }
        }
        if (process.env.M3==='1') {
          report.assembly={};
          await assembly(p,server.root,report.assembly,`${base}-assembly`);
          console.log(name,'assembly passed');
        }
      });
    } catch (e) {
      report.error = e.message;
      console.error(name, e);
      process.exitCode = 1;
    }
    fs.writeFileSync(`${base}.json`, JSON.stringify(report,null,2)+'\n');
  }
} finally { server.close(); }
