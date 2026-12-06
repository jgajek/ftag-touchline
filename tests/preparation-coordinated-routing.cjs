const assert=require('assert/strict'),path=require('path');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage();
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:async n=>n==='discover_saves'?[]:'test'}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.waitForFunction(()=>typeof calculatorFollowRefinementControl==='function');
  const calls=await page.evaluate(()=>{
   const calls=[];
   evaluateCalculatorPreparation=(formation,mode)=>calls.push(['live',formation,mode]);
   evaluateCalculatorSavedPreparation=(formation,mode)=>calls.push(['save',formation,mode]);
   evaluateCalculatorCampaignPreparation=(formation,mode)=>calls.push(['campaign',formation,mode]);
   for(const mode of ['live','save','campaign']){
    const advice={human_side:0,follow:{scored:true,completed:1,formation_candidate:mode!=='live'}};
    calc.preparationMode=mode;calc.preparation={result:advice};calc.savedPreparation={result:{advice}};calc.campaignPreparation={result:{advice}};calc.searchBusy=false;
    document.body.innerHTML=calculatorFollowRefinementControl(advice);bindCalculatorMatchPlanControls();
    document.querySelector('#calc-refine-coordinated').click();
   }
   calc.searchBusy=true;
   document.body.innerHTML=calculatorFollowRefinementControl({human_side:0,follow:{scored:true,completed:1}});
   bindCalculatorMatchPlanControls();document.querySelector('#calc-refine-coordinated').click();
   return calls;
  });
  assert.deepEqual(calls,[['live',false,'coordinated'],['save',true,'coordinated'],['campaign',true,'coordinated']]);
  console.log('PASS: coordinated review routes through live, saved and campaign planners, preserves formation mode, and remains disabled while busy.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
