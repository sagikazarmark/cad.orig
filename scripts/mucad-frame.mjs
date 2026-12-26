// Wait for the accepted viewport revision, including when switching between
// models that both start at revision 1.
export async function displayedMesh(page,model,after=0){
  const ready=await page.waitForFunction(({model,after})=>{
    const root=document.querySelector('main')?.dataset;
    const view=JSON.parse(document.querySelector('section[data-frame]')?.dataset.frame || 'null');
    return document.querySelector(`[data-model="${model}"]`) && root?.current==='true' &&
      view?.revision===Number(root.revision) && view.revision>after &&
      {revision:view.revision,points:JSON.parse(root.positions)};
  },{model,after});
  try {return await ready.jsonValue();}
  finally {await ready.dispose();}
}
