// Real complete comparison data, plus presentation-only unknown/escaping cases.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
(async()=>{
 const native=read('test-output/possession-tactic-v1-observed-missed-draw.json');
 const retained=read('test-output/possession-tactic-v1-energy-explicit-alternative.json');
 const limited=read('test-output/possession-tactic-v1-critical-limited-budget.json');
 const report=native.tactic_review;assert(report.trials.some(t=>t.complete&&t.selected));
 const energy=retained.result.search.evaluations;
 const unselected={incumbent:energy[0],trials:[{complete:true,selected:false,utility:energy[1].worst_utility}]};
 const unknown={...report,trials:[{complete:false,selected:true,utility:999999,reason:'<img src=x onerror=alert(1)>'}]};
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1050,height:900}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:async n=>n==='discover_saves'?[]:'test'}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.waitForFunction(()=>typeof calculatorPreparationPossessionReview==='function');
  for(const [name,value,reused] of [['selected',report,false],['retained',unselected,false],['unknown',unknown,false],['limited',limited.tactic_review,false],['inherited',report,true]]){
   const text=await page.evaluate(({value,reused})=>{
    const node=document.createElement('main');node.id='proof';node.innerHTML=calculatorPreparationPossessionReview({follow:{possession_exit:value,reused_plan:reused}});document.body.replaceChildren(node);
    node.querySelector('details').open=true;return node.textContent;
   },{value,reused});
   assert.match(text,/Shots under pressure/);
   if(name==='selected')assert.match(text,/Selected after a full-match comparison/);
   else assert.doesNotMatch(text,/Selected after a full-match comparison/);
   if(name==='unknown'){assert.match(text,/unfinished/);assert.doesNotMatch(text,/999999|999,999/);assert.equal(await page.locator('#proof img, #proof script').count(),0);assert.match(text,/<img src=x/);}
   if(name==='limited')assert.match(text,/No additional comparison could finish/);
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2),name);
  }
  const policy=await page.evaluate(()=>({on:calculatorPreparationScoreTactics({possession_exit_review:true}),off:calculatorPreparationScoreTactics({})}));
  assert.match(policy.on,/stopped shot/);assert.equal(policy.off,'');
  const publicResult=read('test-output/possession-tactic-v1-public-output.json');
  for(const advice of publicResult.advice){
   await page.evaluate(r=>{
    calc.searchBusy=false;const mount=document.createElement('main');mount.id='proof';mount.style.cssText='width:100%;max-width:1000px';
    mount.innerHTML=calculatorPreparationResult(r);document.body.replaceChildren(mount);
    for(const details of mount.querySelectorAll('.calc-possession-comparisons'))details.open=true;
   },advice);
   assert.equal(await page.locator('.calc-preparation-lineup li').count(),advice.lineup.length);
   const header=await page.locator('.calc-preparation > p').nth(1).textContent();
   if(advice.selected.strategy.policy.possession_exit_review)assert.match(header,/stopped shot/);else assert.doesNotMatch(header,/stopped shot/);
   const reviewText=await page.locator('.calc-possession-comparisons').textContent();
   if(advice.follow.mode==='coordinated')assert.match(reviewText,/Selected after a full-match comparison/);
   if(advice.follow.mode==='broad')assert.match(reviewText,/unfinished/);
   if(advice.follow.mode==='reserves')assert.match(reviewText,/existing plan was retained/);
   for(const width of [1050,1440]){
    await page.setViewportSize({width,height:900});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   }
   assert(await page.locator('#calc-follow-match-plan').isEnabled());
  }
  const followed=await page.evaluate(r=>{
   const previous=render;render=()=>{};
   try{calc.searchBusy=false;calc.preparationMode=null;calc.preparation={result:r};calculatorFollowMatchPlan();return structuredClone(calc.matchPlan.plan);}
   finally{render=previous;}
  },publicResult.advice.at(-1));
  assert.equal(followed.policy.possession_exit_review,true,'Follow must preserve the native-tested runtime option');
  assert.deepEqual(errors,[]);
  console.log('PASS: actual selected/rejected tactic values, unknown results remain unscored, budget retention, inherited flags, escaped errors, and all three real public reports with named XI, policy explanation and follow controls at two widths.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
