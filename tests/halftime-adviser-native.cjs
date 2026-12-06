// Isolated packaged preview, read-only against a game paused at halftime.
const assert=require('node:assert/strict'),fs=require('node:fs'),{chromium}=require('playwright');
(async()=>{const browser=await chromium.connectOverCDP('http://127.0.0.1:'+process.argv[2]);
 try{
  const page=browser.contexts()[0].pages()[0],errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.evaluate(()=>{calc.preparationMode=null;calc.halftimeAdvice=null;calc.contactContext=null;calc.matchPlan=null;go('calculator');});
  await page.locator('#calc-evaluate').click();
  await page.getByRole('heading',{name:'Half-time advice',exact:true}).waitFor();
  await page.waitForFunction(()=>!calc.searchBusy);
  const result=await page.evaluate(()=>({period:calc.contactContext.turn_state.period,terminated:calc.contactContext.turn_state.terminated,
   advice:calc.halftimeAdvice,has_move_recommendations:!!calc.recommendations}));
  assert.equal(result.period,1);assert(result.terminated);assert(result.advice);assert(!result.has_move_recommendations);
  assert(result.advice.substitutions.length<=result.advice.changes_left);
  assert(await page.getByRole('heading',{name:'Manager talk',exact:true}).isVisible());
  assert(await page.locator('#calc-evaluate').isEnabled());
  await page.screenshot({path:'test-output/halftime-adviser-native.png'});
  assert.deepEqual(errors,[]);
  fs.writeFileSync('test-output/halftime-adviser-native-result.json',JSON.stringify({...result,live_game_read:true,game_not_advanced:true,errors},null,2)+'\n');
  console.log(JSON.stringify({period:result.period,substitutions:result.advice.substitutions.length,changes_left:result.advice.changes_left,manager_options:result.advice.manager_options.length,live_game_read:true,game_not_advanced:true,errors}));
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
