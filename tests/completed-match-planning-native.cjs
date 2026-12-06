// Read-only end-to-end check against the game left on Squad > Opponent.
// Run only against our isolated preview and a disposable current-save copy.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require('playwright');
(async()=>{
 const browser=await chromium.connectOverCDP('http://127.0.0.1:'+process.argv[2]);
 try{
  const page=browser.contexts()[0].pages()[0];
  const ended=await page.evaluate(()=>invoke('read_live_match').then(()=>'',e=>e.message||String(e)));
  // Saving/returning to campaign can dispose the completed tactical object.
  assert.match(ended,/match has ended|Open a match and leave it at a planning turn/);
  // The preceding compact-layout check stages disposable squad edits in this
  // isolated preview. Explicitly discard those when loading our next fixture.
  await page.evaluate(file=>loadSave(file,{discard:true}),path.resolve('test-output/completed-match-current-save.original'));
  await page.evaluate(()=>{
   calc.preparationMode=null;calc.contactContext=null;calc.matchPlan=null;go('calculator');
   // Retain stale live data without rerendering the entry controls. The actual
   // packaged capture handler must discard it when it reads the next fixture.
   calc.contactContext={turn_state:{period:2,terminated:true}};
   calc.matchPlan={clubs:{human:'Previous club',opponent:'Previous opponent'}};
   calc.recommendations={stale:true};
  });
  await page.locator('#calc-plan-campaign').click();
  await page.waitForFunction(()=>!calc.campaignPreparation?.loading);
  const result=await page.evaluate(()=>({error:calc.campaignPreparation.error,capture:calc.campaignPreparation.capture,
   stale_live_cleared:!calc.contactContext&&!calc.matchPlan&&!calc.recommendations}));
  if(result.error){
   // The user can be on the next date before saving the campaign. Preserve the
   // independent save-binding guard; it must no longer report an active match.
   assert.match(result.error,/campaign date differs from the loaded save/);
   result.false_active_match_block_removed=true;
   result.current_save_required=true;
   result.next_match_comparison_enabled=false;
   fs.writeFileSync('test-output/completed-match-planning-native-result.json',JSON.stringify(result,null,2)+'\n');
   console.log(JSON.stringify(result));return;
  }
  assert.equal(result.error,'');assert(result.capture);
  assert.equal(result.capture.club,'Polonia Bytom');
  assert.equal(result.capture.opponent,'Gwardia Koszalin');
  assert.deepEqual(result.capture.date,{year:2026,month:7,day:26});
  assert(result.stale_live_cleared);
  assert(await page.locator('#calc-campaign-plan-form button[type=submit]').isEnabled());
  result.live_read_rejects_completed_match=true;
  result.next_match_comparison_enabled=true;
  fs.writeFileSync('test-output/completed-match-planning-native-result.json',JSON.stringify(result,null,2)+'\n');
  console.log(JSON.stringify(result));
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
