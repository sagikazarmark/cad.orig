// Local, visible browser benchmark. Open the printed URL in the target browser.
import {serve} from './browser05.mjs';
import {mkdirSync,mkdtempSync,rmSync,symlinkSync,writeFileSync} from 'node:fs';
import {resolve} from 'node:path';

async function benchmark() {
  const frame = document.querySelector('iframe');
  const text = document.querySelector('pre');
  const tick = ()=>new Promise(resolve=>requestAnimationFrame(resolve));
  const rows = [];
  const read = async prev=>{
    const end = performance.now()+30000;
    while (performance.now()<end) {
      await tick();
      const doc = frame.contentDocument;
      const engine = JSON.parse(doc.querySelector('main')?.dataset.engine || 'null');
      const views = [...doc.querySelectorAll('section')].map(e=>JSON.parse(e.dataset.frame||'null'));
      if (engine?.can_export && engine.accepted>prev && views.length===3 &&
          views.every(f=>f?.revision===engine.accepted)) return {engine,views};
    }
    throw Error('No matching scene; check the console and worker or graphics diagnostics');
  };
  try {
    frame.src = 'parts/customizer/?model=assembly&multi&debug';
    let before = await read(0);
    const doc = frame.contentDocument;
    for (let i=1;i<=20;i++) {
      for (const [name,n] of [['x',i/10],['rotation',17*i/20]]) {
        const el = doc.querySelector(`input[name="${name}"]`);
        el.value=String(n);
        el.dispatchEvent(new frame.contentWindow.InputEvent('input',{bubbles:true,inputType:'insertText',data:String(n)}));
      }
      await tick();
      const start = frame.contentWindow.performance.now();
      doc.querySelector('button[type=submit]').click();
      const next = await read(before.engine.accepted);
      const {cache,instances} = next.engine.manifest;
      const {translation,rotation} = instances[0].pose;
      if (translation[0]!==i/10 || rotation[2]!==17*i/20 || cache.solid_builds ||
          next.views.some((v,j)=>v.total.geometry.uploads!==before.views[j].total.geometry.uploads)) {
        throw Error('Unexpected pose, solid rebuild or immutable upload');
      }
      rows.push({ms:Math.max(...next.views.map(v=>v.submitted))-start,views:next.views});
      before = next;
      text.textContent = `Verified ${i}/20 placements`;
    }
    const times = rows.map(x=>x.ms).sort((a,b)=>a-b);
    const result = {browser:navigator.userAgent,adapter:doc.querySelector('.adapter').textContent,
      dpr:devicePixelRatio,median:(times[9]+times[10])/2,p95:times[18],rows};
    text.textContent = JSON.stringify(result,null,2);
    text.dataset.done = 'true';
  } catch(e) {
    text.textContent = String(e);
    throw e;
  }
}
mkdirSync('out',{recursive:true});
const dir = mkdtempSync('out/display-');
symlinkSync(resolve(process.argv[2] || 'dist'),dir+'/parts');
writeFileSync(dir+'/index.html',`<!doctype html><meta charset="utf-8"><link rel="icon" href="data:,"><title>Three-view placement test</title>
<iframe style="width:100%;height:78vh;border:0" title="Customizer"></iframe>
<pre>Keep this page visible until 20 placements finish.</pre><script>(${benchmark})()</script>`);
const server = await serve(dir);
console.log(server.root+'/');
process.on('SIGINT',()=>{ server.close(); rmSync(dir,{recursive:true}); });
