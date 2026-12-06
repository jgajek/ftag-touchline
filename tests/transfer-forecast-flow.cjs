const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{pathToFileURL}=require('node:url'),{chromium}=require('playwright');
const capture=JSON.parse(fs.readFileSync('tests/fixtures/club-advisor.json','utf8'));
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1050,height:720}}),errors=[],calls=[],views=[];page.on('pageerror',e=>errors.push(e.message));
 let fail=false,resolvePending=null;
 await page.exposeFunction('backendCall',async(name,args)=>{calls.push({name,args});
  if(name==='discover_saves')return [];if(name==='app_version')return 'test';if(name==='open_save')return structuredClone(capture.snapshot);if(name==='load_visuals')return {logo:null,portraits:{}};if(name==='club_advisor_inputs')return structuredClone(capture.inputs);
  if(name==='club_advisor_forecast'){
   if(fail)throw Error('The game advanced while reading offers. Leave it idle and retry');
   return {date:capture.snapshot.date,cash:1111,glory:50,steps:args.actions.map((a,i)=>({player_id:a.player_id,name:capture.snapshot.players.find(p=>p.id===a.player_id)?.name||capture.inputs.targets.find(t=>t.player.id===a.player_id)?.player.name,kind:a.kind,rolls:i?4:40,offers:a.kind==='inspect_sale'?[{cash:300,glory:0,cash_now:300,cash_later:0,buyer:'A buyer',cached:false},{cash:200,glory:10,cash_now:200,cash_later:0,buyer:'Another buyer',cached:false},{cash:600,glory:0,cash_now:300,cash_later:300,buyer:'Deferred buyer',cached:false}]:[],quote:a.kind==='enquire'?{cash:2000,glory:25,negotiation_glory:10,total_glory:35,cached:false}:null})),notices:[],rolls:44};
  }throw Error('Unexpected command '+name);
 });
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(name,args)=>window.backendCall(name,args)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);await page.evaluate(file=>loadSave(file),capture.snapshot.path);
 const before=await page.evaluate(()=>JSON.stringify(state.save));await page.getByRole('tab',{name:'Contracts & Transfers',exact:true}).click();await page.getByRole('heading',{name:'Recommended next actions',exact:true}).waitFor();
 await page.locator('[data-ca-tab=forecast]').click();assert(await page.getByRole('heading',{name:'Predict offers from the running game'}).isVisible());
 await page.locator('.ca-tabs [data-ca-tab=sales]').click();await page.locator('[data-ca-sale]').first().click();await page.locator('[data-ca-predict-sale]').click();await page.waitForFunction(()=>clubAdvisorState.forecast&&!clubAdvisorState.forecastLoading);
 assert.equal(calls.filter(c=>c.name==='club_advisor_forecast').length,1);assert(await page.getByText('300 cash now · 300 deferred',{exact:true}).isVisible());
 await page.locator('[data-ca-deal="0"]').selectOption('2');assert(await page.getByRole('heading',{name:'After selected deals · scenario'}).isVisible());
 for(const viewport of [{width:1050,height:720},{width:1366,height:900}]){await page.setViewportSize(viewport);const layout=await page.locator('#main').evaluate(e=>({w:e.clientWidth,h:e.clientHeight,sw:e.scrollWidth,sh:e.scrollHeight}));views.push({...viewport,...layout});await page.screenshot({path:'test-output/transfer-forecast-'+viewport.width+'.png'});}
 await page.locator('.ca-tabs [data-ca-tab=targets]').click();await page.locator('[data-ca-source=direct]').click();await page.locator('[data-ca-predict-enquiry]').first().click();await page.waitForFunction(()=>clubAdvisorState.forecast?.steps.length===2&&!clubAdvisorState.forecastLoading);
 assert.equal(await page.locator('[data-ca-inspection-remove]').count(),2);await page.locator('[data-ca-inspection-up="1"]').click();assert.equal(await page.evaluate(()=>clubAdvisorState.forecast),null,'reordering invalidates predictions');
 await page.locator('#ca-forecast-read').click();await page.waitForFunction(()=>clubAdvisorState.forecast&&!clubAdvisorState.forecastLoading);await page.locator('[data-ca-deal="0"]').selectOption('buy');assert(await page.getByText(/insufficient funds at this step/).isVisible());
 await page.locator('[data-ca-inspection-remove="1"]').click();assert.equal(await page.evaluate(()=>clubAdvisorState.forecast),null);
 fail=true;await page.locator('#ca-forecast-read').click();await page.waitForFunction(()=>clubAdvisorState.forecastError&&!clubAdvisorState.forecastLoading);assert(await page.getByRole('alert').isVisible());fail=false;await page.locator('#ca-forecast-read').click();await page.waitForFunction(()=>clubAdvisorState.forecast&&!clubAdvisorState.forecastLoading);
 await page.locator('#ca-forecast-clear').click();assert.equal(await page.evaluate(()=>clubAdvisorState.forecastActions.length),0);assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),before);assert(!calls.some(c=>/write_save|preview_edits/.test(c.name)));assert.deepEqual(errors,[]);assert.deepEqual(views.filter(v=>v.sw>v.w+2||v.sh>v.h+2),[],'offer forecast fits the screen');
 fs.writeFileSync('test-output/transfer-forecast-flow-result.json',JSON.stringify({passed:true,readonly:true,errors,views,calls},null,2));console.log(JSON.stringify({passed:true,views:views.length,readonly:true,order_invalidation:true,error_recovery:true}));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
