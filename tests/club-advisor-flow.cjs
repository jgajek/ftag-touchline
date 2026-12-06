const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{pathToFileURL}=require('node:url');
const {chromium}=require('playwright');
const capture=JSON.parse(fs.readFileSync('tests/fixtures/club-advisor.json','utf8'));
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1050,height:720}}),errors=[],calls=[],views=[];
 page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',async(name)=>{calls.push(name);
  if(name==='discover_saves')return [];if(name==='app_version')return 'test';
  if(name==='open_save')return structuredClone(capture.snapshot);
  if(name==='load_visuals')return {logo:null,portraits:{}};
  if(name==='club_advisor_inputs')return structuredClone(capture.inputs);
  if(name==='roster_flexibility_opponents')return {...capture.inputs,clubs:[],rng_settings:null};
  throw Error('Unexpected command: '+name);
 });
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(name,args)=>window.backendCall(name,args)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(file=>loadSave(file),capture.snapshot.path);
 const baseline=await page.evaluate(()=>JSON.stringify(state.save));
 await page.getByRole('tab',{name:'Contracts & Transfers',exact:true}).click();
 await page.getByRole('heading',{name:'Recommended next actions',exact:true}).waitFor();
 assert.equal(calls.filter(n=>n==='club_advisor_inputs').length,1);
 for(const viewport of [{width:1050,height:720},{width:1366,height:900}]){
  await page.setViewportSize(viewport);
  for(const tab of ['actions','contracts','sales','targets','investment','budget']){
   await page.locator('.ca-tabs [data-ca-tab='+tab+']').click();
   const layout=await page.locator('#main').evaluate(e=>({w:e.clientWidth,h:e.clientHeight,sw:e.scrollWidth,sh:e.scrollHeight}));views.push({tab,width:viewport.width,...layout});
   await page.screenshot({path:`test-output/club-advisor-${tab}-${viewport.width}.png`});
  }
 }
 await page.locator('[name=project]').selectOption(capture.inputs.investments[0].id);
 await page.locator('[name=cashReserve]').fill('0');await page.locator('[name=gloryReserve]').fill('0');
 await page.getByRole('button',{name:'Update recommendations',exact:true}).click();
 assert.equal(await page.evaluate(()=>clubAdvisorState.options.cashReserve),0);
 await page.locator('.ca-tabs [data-ca-tab=targets]').click();await page.locator('[data-ca-source=direct]').click();
 assert(await page.getByText('Enquiry targets add tactical options.',{exact:false}).isVisible());
 await page.locator('.ca-tabs [data-ca-tab=sales]').click();await page.locator('[data-ca-sale]').first().click();
 assert(await page.locator('#ca-sales-back').isVisible());await page.locator('#ca-sales-back').click();
 assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),baseline,'advice and controls are read-only');
 assert(!calls.some(n=>/write_save|preview_edits|read_live_match|evaluate_turn/.test(n)));
 await page.locator('#ca-reload').click();await page.waitForFunction(()=>!clubAdvisorState.loading&&clubAdvisorState.plan&&clubAdvisorState.original===state.original);
 assert.equal(calls.filter(n=>n==='club_advisor_inputs').length,2,'reloading invalidates cached advice');
 assert.equal(await page.evaluate(()=>clubAdvisorState.options.cashReserve),0,'same-campaign reload preserves budget choices');
 assert.equal(await page.evaluate(()=>clubAdvisorState.options.project),capture.inputs.investments[0].id);
 // The default shared portfolio must show funded facilities beside recruitment
 // without requiring a manually chosen project, and still fit small screens.
 capture.inputs.resources={money:100000,glory:100,fans:100};capture.snapshot.resources=structuredClone(capture.inputs.resources);
 capture.snapshot.facilities.improvements.infirmary=10;
 capture.inputs.facility_upgrades=[{id:'massagist',name:'Physiotherapist',current:0,cost:{cash:100,glory:1},benefit:'Reduces injury risk.'}];
 await page.evaluate(()=>{clubAdvisorState.options={priority:'balanced',project:'',cashReserve:0,gloryReserve:0};});
 await page.locator('#ca-reload').click();await page.waitForFunction(()=>!clubAdvisorState.loading&&clubAdvisorState.plan?.projectAutomatic);
 assert(await page.evaluate(()=>clubAdvisorState.plan.projectFunded));
 for(const viewport of [{width:1050,height:720},{width:1366,height:900}]){
  await page.setViewportSize(viewport);
  for(const tab of ['actions','budget']){
   await page.locator('.ca-tabs [data-ca-tab='+tab+']').click();
   const layout=await page.locator('#main').evaluate(e=>({w:e.clientWidth,h:e.clientHeight,sw:e.scrollWidth,sh:e.scrollHeight}));views.push({tab:'funded-'+tab,width:viewport.width,...layout});
   await page.screenshot({path:`test-output/club-portfolio-${tab}-${viewport.width}.png`});
  }
 }
 assert.deepEqual(errors,[]);
 fs.writeFileSync('test-output/club-advisor-flow-result.json',JSON.stringify({readonly:true,errors,views,calls},null,2));
 assert.deepEqual(views.filter(v=>v.sw>v.w+2||v.sh>v.h+2),[],'default advice panels fit the screen');
 console.log(JSON.stringify({passed:true,views:views.length,readonly:true,reloads:true}));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
