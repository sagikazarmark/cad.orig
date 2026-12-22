// Same local DOM sequence on stock Firefox (WebDriver) and WPE (Playwright).
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {setTimeout as delay} from 'node:timers/promises';
import {execFileSync} from 'node:child_process';

export async function prepare(run,navigate,narrow,key,download,expected){
  async function until(label,fn,...args){
    for(let i=0;i<240;i++){
      if(await run(fn,...args))return;
      await delay(100);
    }
    throw Error(`Timeout: ${label} · ${await run(()=>document.body.innerText.slice(-600))}`);
  }
  const ready=selector=>until(selector,s=>document.querySelector(s)?.disabled===false,selector);
  const click=async selector=>{
    await ready(selector);
    await run(s=>document.querySelector(s).click(),selector);
  };
  const button=text=>run(s=>[...document.querySelectorAll('button')].find(el=>el.textContent.trim()===s).click(),text);
  const saved=()=>until('commit',()=>document.querySelector('#save-status')?.textContent==='Saved locally');
  const poses=()=>run(()=>[...document.querySelectorAll('.prep-copy')].map(n=>n.getAttribute('style')));
  if(expected){
    await navigate('');
    await saved();await click('#prepare');await ready('#copy-4');
    assert.deepEqual(await poses(),expected);
    await ready('#export-plate');
    const file=await download();
    execFileSync(process.env.PYTHON||'python3',['scripts/cross55.py',file],{stdio:'inherit'});
    await narrow();
    await until('narrow',()=>innerWidth<520 && document.querySelector('.prepare').scrollWidth<=document.querySelector('.prepare').clientWidth);
    const width=await run(()=>innerWidth);
    await button('← Design');await click('#cell-0-1');await button('Height +');
    await saved();await click('#prepare');
    await until('stale refusal',()=>document.querySelector('#workspace')?.innerText.includes('Source changed'));
    assert.ok(await run(()=>document.querySelector('#export-plate').disabled && document.querySelector('#export-plates').disabled));
    console.log('Prepare import, keyboard, collision, undo, save, restart, 3MF, stale refusal passed at width',width);
    return;
  }
  await navigate('?model=washer');
  await ready('#prepare');
  await run(text=>{
    window.confirm=()=>true;
    const transfer=new DataTransfer();
    transfer.items.add(new File([text],'ps1.json',{type:'application/json'}));
    const input=document.querySelector('#import');
    input.files=transfer.files;
    input.dispatchEvent(new Event('change',{bubbles:true}));
  },fs.readFileSync('examples/gridfinity-layout.json','utf8'));
  await until('grid import',()=>!!document.querySelector('#cell-0-1'));
  await click('#prepare');await click('#arrange');await click('#copy-4');
  const first=await poses();
  assert.equal(first.length,5);
  await key('ArrowRight');
  await until('gap error',()=>document.querySelector('#workspace').innerText.includes('collision'));
  assert.ok(await run(()=>document.querySelector('#export-plate').disabled && document.querySelector('#export-plates').disabled));
  await click('#plan-undo');assert.deepEqual(await poses(),first);
  await key('ArrowUp');await ready('#export-plate');
  const changed=await poses();
  assert.notDeepEqual(first,changed);
  await click('#save-plan');await saved();
  return changed;
}
