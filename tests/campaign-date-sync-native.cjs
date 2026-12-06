// Isolated preview only. Replace a disposable file after opening its old data;
// the user's game/save are read-only and the game's date is never advanced.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require('playwright');
(async()=>{
 const browser=await chromium.connectOverCDP('http://127.0.0.1:'+process.argv[2]);
 const current=path.resolve('test-output/completed-match-current-save.original');
 const stale=path.resolve('test-output/planning-date-stale-fixture');
 const working=path.resolve('test-output/planning-date-sync-working');
 try{
  const page=browser.contexts()[0].pages()[0];
  // The user may be playing while this test runs. Keep real native open_save
  // calls and disk parsing; use the previously captured preparation metadata
  // for the game-read command so this test never needs a planning-screen pause.
  const observed=JSON.parse(fs.readFileSync('test-output/completed-match-planning-native-result.json','utf8'));
  assert(observed.capture);
  await page.evaluate(capture=>{
   const originalInvoke=window.__TAURI__.core.invoke;
   const testInvoke=async(name,args)=>{
    if(name!=='capture_campaign_preparation')return originalInvoke(name,args);
    if(state.original.date!=='2026-07-26')throw Error('The campaign date differs from the loaded save. Game: 2026-07-26; save: '+state.original.date+'.');
    return structuredClone(capture);
   };
   window.__TAURI__={...window.__TAURI__,core:{...window.__TAURI__.core,invoke:testInvoke}};
   if(window.__TAURI__.core.invoke!==testInvoke)throw Error('Test could not replace the isolated capture dependency');
  },observed.capture);
  const prepare=async()=>{
   fs.copyFileSync(stale,working);
   await page.evaluate(file=>{calc.preparationMode=null;return loadSave(file,{discard:true});},working);
   await page.evaluate(()=>{calc.preparationMode=null;calc.contactContext=null;calc.matchPlan=null;go('calculator');});
  };
  await prepare();fs.copyFileSync(current,working);
  await page.locator('#calc-plan-campaign').click();
  await page.waitForFunction(()=>!state.busy&&!!calc.campaignPreparation&&!calc.campaignPreparation.loading);
  assert.equal(await page.locator('#calc-campaign-plan-form').count(),1,JSON.stringify(await page.evaluate(()=>({date:state.original.date,error:calc.campaignPreparation?.error}))));
  assert.match(await page.locator('#main').innerText(),/Updated from the latest saved campaign/);
  assert.equal(await page.evaluate(()=>calc.campaignPreparation.error),'');
  await prepare();
  await page.locator('#calc-plan-campaign').click();
  await page.waitForFunction(()=>!state.busy&&!!calc.campaignPreparation&&!calc.campaignPreparation.loading);
  assert.match(await page.locator('#calc-campaign-error').innerText(),/Game: 2026-07-26; save: 2026-07-25/);
  assert(await page.getByRole('button',{name:'I’ve saved — read again',exact:true}).isEnabled());
  fs.copyFileSync(current,working);
  await page.getByRole('button',{name:'I’ve saved — read again',exact:true}).click();
  await page.waitForFunction(()=>!state.busy&&!!calc.campaignPreparation&&!calc.campaignPreparation.loading);
  assert(await page.locator('#calc-campaign-plan-form button[type=submit]').isEnabled());
  const report={automatic_disk_refresh:true,unsaved_game_dates_visible:true,one_click_recovery:true,
   native_save_reads:true,recorded_planning_capture:true,live_game_accessed:false};
  fs.writeFileSync('test-output/campaign-date-sync-native-result.json',JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report));
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
