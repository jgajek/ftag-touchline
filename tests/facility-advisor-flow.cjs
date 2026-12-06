const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{pathToFileURL}=require('node:url');
const {chromium}=require('playwright');
const capture=JSON.parse(fs.readFileSync('test-output/facility-advisor-inputs.json','utf8').replace(/^\uFEFF/,''));
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1050,height:720}}),errors=[],calls=[],views=[];
 let live=structuredClone(capture);
 page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',async name=>{calls.push(name);
  if(name==='discover_saves')return [];if(name==='app_version')return 'test';
  if(name==='open_save')return structuredClone(live.snapshot);
  if(name==='load_visuals')return {logo:null,portraits:{}};
  if(name==='club_advisor_inputs')return structuredClone(live.inputs);
  if(name==='roster_flexibility_opponents')return {clubs:[],warnings:[],rng_settings:null};
  throw Error('Unexpected command: '+name);
 });
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(name,args)=>window.backendCall(name,args)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(file=>loadSave(file),live.snapshot.path);
 await page.locator('[data-page=facilities]').click();
 await page.locator('#fa-focus').waitFor();
 assert.equal(await page.getByRole('tab',{name:'Recommendations',exact:true}).getAttribute('aria-selected'),'true');
 const original=await page.evaluate(()=>JSON.stringify(state.save));
 const check=async label=>{
  const layout=await page.locator('#main').evaluate(e=>({w:e.clientWidth,h:e.clientHeight,sw:e.scrollWidth,sh:e.scrollHeight}));views.push({label,...layout});
  await page.screenshot({path:`test-output/facility-advisor-${label}.png`});
  assert(layout.sw<=layout.w+2,'no horizontal scrolling: '+JSON.stringify({label,...layout}));
  assert(layout.sh<=layout.h+2,'compact default view: '+JSON.stringify({label,...layout}));
 };
 for(const v of [{width:1050,height:720},{width:1366,height:900}]){
  await page.setViewportSize(v);await check('saved-'+v.width);
 }
 for(const focus of ['performance','development','balanced'])await page.locator('#fa-focus').selectOption(focus);
 assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),original,'priority changes never edit the save');
 assert.equal(calls.filter(n=>n==='club_advisor_inputs').length,1,'priority changes reuse captured inputs');
 await page.getByRole('tab',{name:'Edit levels',exact:true}).click();assert(await page.locator('#facilities-form').isVisible());
 await page.getByRole('tab',{name:'Recommendations',exact:true}).click();await page.locator('#fa-focus').waitFor();
 assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),original);
 // A funded bundle must name the follow-up staff and reserve both currencies.
 live=structuredClone(capture);live.snapshot.resources={money:1000000,glory:300,fans:100};live.inputs.resources=structuredClone(live.snapshot.resources);live.inputs.targets=[];
 await page.locator('#fa-reload').click();await page.waitForFunction(()=>!clubAdvisorState.loading&&state.original.resources.glory===300);
 for(const v of [{width:1050,height:720},{width:1366,height:900}]){await page.setViewportSize(v);await check('funded-'+v.width);}
 assert.match(await page.locator('.fa-workspace').textContent(),/Combined budget needed|RECOMMENDED NEXT/);
 // A normal-season squad with youth, fatigue and injuries still fits the compact view.
 live.snapshot.players.forEach((p,i)=>{p.age=i<8?18:25;p.energy=i<5?55:100;p.health.injured=i<2;});
 await page.locator('#fa-reload').click();await page.waitForFunction(()=>!clubAdvisorState.loading&&state.original.players[0].age===18);
 await page.locator('#fa-focus').selectOption('performance');
 for(const v of [{width:1050,height:720},{width:1366,height:900}]){await page.setViewportSize(v);await check('season-'+v.width);}
 await page.locator('#fa-budget').click();assert(await page.locator('#ca-budget-form').isVisible());
 assert(!calls.some(n=>/write_save|preview_edits|read_live_match|evaluate_turn/.test(n)));
 assert.deepEqual(errors,[]);
 fs.writeFileSync('test-output/facility-advisor-flow-result.json',JSON.stringify({passed:true,readonly:true,errors,views,calls},null,2));
 console.log(JSON.stringify({passed:true,views,readonly:true,errors}));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
