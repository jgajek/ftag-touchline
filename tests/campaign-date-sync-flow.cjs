const fs=require('fs'),path=require('path'),assert=require('node:assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const save=JSON.parse(fs.readFileSync('test-output/saved-preparation-snapshot.json','utf8').replace(/^\uFEFF/,''));
const mismatch='The campaign date differs from the loaded save. Game: 2026-07-26; save: 2026-07-19.';
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{for(const mode of ['updated disk','updated disk defaults','unsaved game','staged edits','wrong campaign','read failure','navigation changed']){
  const page=await browser.newPage(),errors=[],calls=[];let opens=0,reads=0,saved=false,release;
  page.on('pageerror',e=>errors.push(e.message));
  await page.exposeFunction('backendCall',async(name,args)=>{
   calls.push(name);
   if(name==='app_version')return 'test';if(name==='discover_saves')return [];
   if(name==='forecast_campaign_kickoff')throw Error('Opening unavailable in this wiring test');
   if(name==='load_visuals')return {logo:null,portraits:{}};
   if(name==='open_save'){opens++;assert.equal(args.path,save.path);if(mode==='read failure')throw Error('Save file is busy; retry');return structuredClone(save);}
   if(name==='capture_campaign_preparation'){
    reads++;
    if(mode==='navigation changed')await new Promise(r=>release=r);
    if(mode==='wrong campaign')throw Error('The loaded save belongs to a different campaign');
    if(!opens||mode==='unsaved game'&&(!saved||opens<2))throw Error(mismatch);
    return {capture:'current',fingerprint:'current',club:'Polonia Bytom',opponent:'Gwardia Koszalin',date:{year:2026,month:7,day:26},competition_hint:'amateur',clubs:[],fixture:{weather:'normal',competition:'amateur',date:{year:2026,month:7,day:26},human_home:false,league_round:1}};
   }
   throw Error('Unexpected command '+name);
  });
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.evaluate(({save,staged})=>{
   state.original=structuredClone(save);state.save=structuredClone(save);state.page='calculator';
   if(staged)state.save.players[0].name='Keep this edit';
   calc.campaignPreparation={draft:{priority:'energy',action_seed:999,global_seed:771,tour:1,weather:'normal',competition:'auto',manager_decisions:false,use_observed_fixture:false,cup:calculatorSavedCupDefaults()}};render();
  },{save,staged:mode==='staged edits'});
  if(mode==='updated disk defaults')await page.evaluate(()=>calc.campaignPreparation=null);
  await page.locator('#calc-plan-campaign').click();
  if(mode==='navigation changed'){
   await page.waitForFunction(()=>calc.campaignPreparation?.loading);await page.evaluate(()=>go('overview'));release();
  }
  await page.waitForFunction(()=>!calc.campaignPreparation?.loading&&!state.busy);
  if(mode==='updated disk defaults'){
   assert.equal(opens,1);assert.equal(reads,2);assert.equal(await page.evaluate(()=>calc.campaignPreparation.draft.use_observed_fixture),true);
  }else if(mode==='updated disk'){
   assert.equal(opens,1);assert.equal(reads,2);
   assert(await page.locator('#calc-campaign-plan-form').isVisible());
   const draft=await page.evaluate(()=>calc.campaignPreparation.draft);
   assert.equal(draft.priority,'energy');assert.equal(draft.action_seed,999);assert.equal(draft.manager_decisions,true);assert.equal(draft.use_observed_fixture,true);
   assert(await page.getByRole('button',{name:'Find match plan',exact:true}).isVisible());
  }else if(mode==='unsaved game'){
   assert.equal(opens,1);assert.equal(reads,2);
   assert.match(await page.locator('#main').innerText(),/Save the current career in FTG, then refresh from game/);
   saved=true;await page.getByRole('button',{name:'Refresh from game',exact:true}).click();
   await page.waitForFunction(()=>!!calc.campaignPreparation&&!calc.campaignPreparation.loading&&!state.busy);
   assert(await page.locator('#calc-campaign-plan-form').isVisible());assert.equal(opens,2);assert.equal(reads,4);
  }else if(mode==='staged edits'){
   assert.equal(opens,0);assert.equal(await page.evaluate(()=>state.save.players[0].name),'Keep this edit');
   await page.locator('#calc-campaign-reload').click();
   assert(await page.locator('#confirm-dialog').isVisible());assert.equal(opens,0);
   await page.locator('#keep-editing').click();assert.equal(await page.evaluate(()=>state.save.players[0].name),'Keep this edit');
  }else if(mode==='read failure'){
   assert.equal(opens,1);assert.equal(reads,1);assert(await page.locator('#calc-campaign-read').isEnabled());
   assert.match(await page.locator('#toast').innerText(),/Save file is busy/);
  }else assert.equal(opens,0);
  assert(!calls.some(n=>/write_save|advise_campaign/.test(n)));assert.deepEqual(errors,[]);
  await page.close();console.log('PASS:',mode);
 }}finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
