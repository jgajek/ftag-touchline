// Explain actual complete counterexamples without scoring unfinished trials.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1050,height:900}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:async name=>name==='app_version'?'test':name==='discover_saves'?[]:Promise.reject(Error(name))}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.waitForFunction(()=>typeof calculatorPreparationCounterplayTradeoffs==='function');
  for(const name of ['barcelona_paris_home','barcelona_paris_away']){
   const r=JSON.parse(fs.readFileSync(`test-output/expert-tradeoffs-v1-${name}-result.json`,'utf8'));
   await page.evaluate(async r=>{calculateScene=()=>{};readCalculatorPenaltyAdvice=async()=>{};state.page='calculator';await applyCalculatorLive({...r.state,source:'Verified virtual fixture',notices:[]});calc.preparation={result:r.advice};calc.panel='preparation';render();},r);
   const details=page.locator('.calc-expert-comparisons');assert.equal(await details.count(),1);
   await details.locator('summary').click();
   assert.equal(await details.locator('tbody tr').count(),2);
   const text=await details.textContent();assert.match(text,/Urbina/);assert.match(text,/full-match outcomes/);
   if(name.endsWith('away')){
    assert.match(text,/Cup qualification lost/);assert.match(text,/Combined priority score unchanged/);
    assert.match(text,/positional XP -58/);assert.match(text,/opponent shots -1/);assert.match(text,/energy used \+2/);
    assert.doesNotMatch(await page.locator('.calc-preparation p[role="status"]').last().textContent(),/higher-scoring plan/);
   }else{
    const unfinished=await details.locator('tbody tr').nth(1).textContent();
    assert.match(unfinished,/Comparison did not finish/);assert.match(unfinished,/Unscored/);
    assert.doesNotMatch(unfinished,/priority score|positional XP|Score \d/);
   }
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   const image=`test-output/expert-tradeoffs-ui-v1-${name}.png`;assert(!fs.existsSync(image));
   await details.screenshot({path:image});
  }
  const boundaries=await page.evaluate(()=>{
   const trial={complete:true,selected:true,proposal:{name:'<script>defender</script>',to:[3,2],screened_shooters:['<img src=x>']},
    comparison:{score_before:[1,0],score_after:[2,0],utility_delta:10,qualified_before:null,qualified_after:null,metrics_delta:{goals_scored:1}}};
   const box=document.createElement('div');box.innerHTML=calculatorPreparationCounterplayTradeoffs({trials:[trial]},1);
   return {injected:box.querySelectorAll('script,img').length,text:box.textContent,
    legacy:calculatorPreparationCounterplayTradeoffs({trials:[{...trial,comparison:undefined}]},0),
    empty:calculatorPreparationCounterplayTradeoffs({trials:[]},0),
    unscored:calculatorPreparationCounterplayTradeoffs({trials:[{...trial,complete:false}]},0)};
  });
  assert.equal(boundaries.injected,0);assert.match(boundaries.text,/<script>defender<\/script> at J4/);
  assert.match(boundaries.text,/<img src=x>/);assert.match(boundaries.text,/Selected\./);assert.match(boundaries.text,/goals \+1/);
  assert.doesNotMatch(boundaries.text,/Cup qualification/);assert.equal(boundaries.empty,'');
  assert.match(boundaries.legacy,/details unavailable/);assert.match(boundaries.unscored,/Unscored/);
  assert.doesNotMatch(boundaries.unscored,/priority score|goals \+1/);
  assert.deepEqual(errors,[]);
  console.log('PASS: two actual product reports explain three completed tradeoffs, qualification loss, equal utility with lost XP, and an unscored native trial; legacy data, escaping, away orientation and 1050px layout pass.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
