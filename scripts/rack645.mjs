import assert from 'node:assert/strict';

// Each run starts in its own empty browser profile. No fixture imports.
export async function run(ui){
  const {open,make,press,click,button,choose,fill,apply,loc,dimensions,action,formula,
    ready,shot,reopen,engine,write,download,saved,backup,log,page}=ui;
  const task=process.argv[4];
  const start=Date.now();
  await open('&new');
  const counts=await page().evaluateHandle(()=>{
    window.counts={click:0,input:0,focusin:0,scroll:0,keydown:0};
    for(const k in counts)document.addEventListener(k,()=>counts[k]++,true);
    return counts;
  });
  let first;
  const box=(width,depth,height,name)=>make('Box',{width,depth,height},name);
  const move=(x,y,z,name)=>make('Translate',{x,y,z},name);
  const op=ui.operation;
  const row=async i=>{
    const button=loc('#row-f'+i);
    if(!await button.isVisible() && await button.count()){
      await button.locator('xpath=ancestor::details[1]/summary').click();
    }
    await press('row-f'+i);
  };
  const join=async (a,b,name,type='Union')=>{
    await row(a);await op(type);await choose('port-1','f'+b);await apply(name);
  };
  const subtract=async (target,tool,fields,name,repeat=false,profile)=>{
    await row(target);await op('Subtract');await choose('cutter',tool);
    if(tool==='Surface hole'){
      await loc('#hole-accept').check();
      if(repeat)await op('Construction settings');
      if(profile)await choose('hole-head',profile);
    }
    if(repeat)await loc('#repeat').check();
    await dimensions(fields);await apply(name);
  };
  const table=async fields=>{
    await op('Parameter table');
    for(const [i,[key,text]] of Object.entries(fields).entries()){
      await fill('symbol-'+i,key);await fill('expression-'+i,text);
    }
    await apply('named');
  };
  const edit=async(i,fields,name)=>{await row(i);await dimensions(fields);await apply(name);};
  const finish=async()=>{
    const design=(await engine()).manifest.configuration;
    await action('Undo','undo');await action('Redo','redo');
    assert.deepEqual((await engine()).manifest.configuration,design);
    await press('fit');first=await counts.jsonValue();await reopen('reopened');
    assert.deepEqual((await engine()).manifest.configuration,design);
    await download('save','part.json');
  };
  if(task==='holes'){
    await box('40mm','30mm','6mm','stock');
    await row(1);await op('Subtract');await choose('cutter','Surface hole');
    await choose('hole-head','sink');await fill('dim-mouth','3mm');
    assert(await loc('#part-apply').isDisabled());
    await loc('#hole-accept').check();await press('part-apply');
    await page().getByText(/shape.hole/).first().waitFor();
    assert(!(await engine()).can_export);
    await fill('dim-mouth','8mm');await shot('section');await apply('sink');
    await edit(2,{overrun:'2mm'},'overrun');
    await formula('p3','8mm','thicker');
    await edit(2,{mouth:'9mm'},'mouth');
    await edit(2,{diameter:'5mm'},'shaft');
    await edit(2,{angle:'60deg'},'angle');
    await row(2);await loc('#hole-bottom').check();await apply('bottom');
    await row(1);await op('Subtract');await choose('cutter','Surface hole');
    await loc('#hole-accept').check();await loc('#hole-blind').check();await choose('hole-head','bore');
    await dimensions({depth:'8mm'});await press('part-apply');
    await page().getByText(/shape.hole/).first().waitFor();
    await dimensions({depth:'4mm'});await apply('blind');
    await row(5);await loc('#hole-bottom').check();await apply('blindBottom');
    await finish();
  }else if(task==='vesa'){
    await box('125mm','125mm','8mm','stock');
    await table({inner:'75mm',outer:'100mm'});
    const square=p=>({x:`-${p} / 2`,y:`-${p} / 2`,pitch_x:p,pitch_y:p});
    await subtract(1,'Surface hole',{diameter:'5mm',...square('inner')},'inner',true);
    await subtract(5,'Surface hole',square('outer'),'both',true,'bore');
    await formula('p4','80mm','changed');await finish();
  }else if(task==='ear'){
    await box('60mm','30mm','4mm','foot');
    await box('width','4mm','30mm','wall');
    await move('0mm','13mm','0mm','web');
    await join(1,3,'angle');
    await subtract(4,'Obround',{width:'5mm',length:'12mm',height:'6mm',x:'-20mm',y:'-3mm',z:'-1mm',pitch_x:'40mm',count_y:'1'},'slots',true);
    await make('Cylinder',{diameter:'5mm',height:'6mm'},'bore');
    await op('Rotate');await choose('axis','X');await apply('turned');
    await move('0mm','16mm','20mm','axis');
    await join(8,11,'drilled','Subtract');
    await edit(6,{y:'-2mm'},'changed');await finish();
  }else if(task==='hex'){
    await box('30mm','30mm','8mm','stock');
    await table({flats:'10mm',gap:'0.2mm',pocket:'3mm',bore:'5mm'});
    await box('20mm','flats + 2 * gap','pocket + 1mm','strip');
    await move('0mm','0mm','height - pocket','placed');
    for(const angle of [60,120]){
      await row(3);await make('Rotate',{angle:angle+'deg'},'turn'+angle);
    }
    await join(3,4,'diamond','Intersection');await join(6,5,'hex','Intersection');
    await join(1,7,'socket','Subtract');
    await subtract(8,'Cylinder',{diameter:'bore',height:'height + 2mm',z:'-1mm'},'drilled');
    await formula('p4','11mm','changed');await finish();
  }else if(task==='carrier'){
    await box('123mm','119mm','4mm','base');
    await table({deviceX:'115mm',deviceY:'111mm',side:'1mm',wall:'3mm'});
    await edit(1,{width:'deviceX + 2 * (side + wall)',depth:'deviceY + 8mm'},'envelope');
    await box('wall','depth','9mm','wall');
    await move('deviceX / 2 + side + wall / 2','0mm','3mm','right');
    await op('Mirror');await choose('axis','X');await apply('left');
    await join(1,3,'one');await join(5,4,'guides');
    await subtract(6,'Cylinder',{diameter:'13.7mm',height:'6mm',x:'-47.5mm',y:'-45.4mm',z:'-1mm',pitch_x:'95mm',pitch_y:'90.8mm'},'feet',true);
    await subtract(10,'Box',{width:'30mm',depth:'15mm',height:'6mm',x:'12mm',y:'-20mm',z:'-1mm'},'opening');
    await formula('p4','117mm','wider');await formula('p5','112mm','longer');await finish();
  }else if(task==='case'){
    await box('80mm','50mm','30mm','stock');
    await table({wall:'2mm'});
    await subtract(1,'Box',{width:'width - 2 * wall',depth:'depth - 2 * wall',height:'height',z:'3mm'},'open');
    await formula('p4','3mm','changed');await finish();
  }else if(task==='rail'){
    await box('120mm','12mm','6mm','stock');
    await subtract(1,'Cylinder',{diameter:'4mm',height:'height + 2mm',x:'10mm - width / 2',z:'-1mm',pitch_x:'width - 20mm',count_y:'1'},'holes',true);
    await box('6mm','depth','10mm','stop');
    await move('width / 2 - 3mm','0mm','0mm','end');
    await join(5,7,'rail');
    await formula('p1','130mm','longer');await finish();
    await press('assembly-snapshot');await loc('#edit-component').waitFor();await ready();
    await op('Duplicate');await fill('insert-x','20');await press('confirm-insert');await ready();
    await download('save','collision.json');
    await loc('input[name=y]').fill('70');await op('Apply');await ready();
    await loc('[data-instance]').first().click();await loc('input[name=y]').fill('-70');await op('Apply');await ready();
    for(const [part,index] of [['carrier',1],['ear',2]]){
      await loc('#import').setInputFiles(`${ui.root}/../${part}/part.json`);
      await loc('#row-f1').waitFor();await ready();await saved();
      await press('projects');await loc('[data-document]').nth(1).click();await press('close-projects');
      await loc('#insert-'+index).waitFor();await ready();await press('insert-'+index);
      await fill('insert-x','0');await press('confirm-insert');await ready();
      if(part==='ear'){
        await loc('input[name=x]').fill('110');await op('Apply');await ready();
      }
    }
    await loc('[data-instance]').first().click();
    const original=(await engine()).manifest.configuration;
    for(const [scope,length,confirm] of [['shared',125,false],['shared',125,true],['fork',110,true]]){
      await press('edit-component');await press(scope+'-edit');await fill('component-p1',length+'mm');
      await press('preview-component');await loc('#confirm-component:enabled').waitFor({timeout:20000});
      assert(await loc('#export').isDisabled());await shot(scope+'-preview',true);
      await press(confirm?'confirm-component':'cancel-component');await ready();
      const m=(await engine()).manifest;
      if(!confirm)assert.deepEqual(m.configuration,original);
      else {
        assert.equal(m.parts.length,scope==='fork'?4:3);
        await op('Undo');await ready();await op('Redo');await ready();
        assert.deepEqual((await engine()).manifest.configuration,m.configuration);
        await download('save',scope+'.json');await saved();
      }
    }
    await backup('forked');const expected=(await engine()).manifest.configuration;
    await open();await saved();await ready();
    assert.deepEqual((await engine()).manifest.configuration,expected);
    await shot('assembly');
    for(const ext of ['step','stl','3mf']){
      await choose('format',ext);await download('export','assembly.'+ext);await ready();
    }
  }else throw Error(task);
  write('friction.json',{task,throughFit:first,elapsedMs:Date.now()-start,states:log.length});
}
