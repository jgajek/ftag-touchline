// Render actual integrated advisor responses, their targets and full-match costs.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const prefix='tactical-counterplay-product-v2';
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1050,height:1000}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:async name=>name==='app_version'?'test':name==='discover_saves'?[]:Promise.reject(Error(name))}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.waitForFunction(()=>typeof calculatorPreparationCounterplayTarget==='function');
  const proof=JSON.parse(fs.readFileSync(`test-output/${prefix}-verification.json`,'utf8'));
  let rendered=0,screenshots=0;
  for(const row of proof.rows){
   const r=JSON.parse(fs.readFileSync(`test-output/${row.output}`,'utf8'));
   if(r.status!=='verified')continue;
   const counter=r.advice.follow.formation.counterplay;
   if(!counter.trials.some(t=>t.proposal.suppressed_openings?.length))continue;
   await page.evaluate(async r=>{calculateScene=()=>{};readCalculatorPenaltyAdvice=async()=>{};state.page='calculator';await applyCalculatorLive({...r.state,source:'Verified tactical advisor fixture',notices:[]});calc.preparation={result:r.advice};calc.panel='preparation';render();},r);
   const details=page.locator('.calc-expert-comparisons');assert.equal(await details.count(),1);
   await details.locator('summary').click();assert.equal(await details.locator('summary').textContent(),'Tactical tradeoffs');
   assert.equal(await details.locator('tbody tr').count(),counter.trials.length);
   for(let i=0;i<counter.trials.length;i++){
    const trial=counter.trials[i],text=await details.locator('tbody tr').nth(i).textContent();
    assert(text.includes(trial.proposal.name));
    for(const opening of trial.proposal.suppressed_openings||[])for(const name of opening.players)assert(text.includes(name));
    if(!trial.complete){assert.match(text,/Unscored/);assert.doesNotMatch(text,/Combined priority score/);}
    if(trial.selected)assert.match(await page.locator('.calc-preparation p[role="status"]').last().textContent(),/Expert tactical response selected/);
   }
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));rendered++;
   if(screenshots<3){const image=`test-output/${prefix}-ui-${row.case}.png`;assert(!fs.existsSync(image));await details.screenshot({path:image});screenshots++;}
  }
  assert(rendered>=2,'Real advisor reports must exercise tactical response display');
  const boundary=await page.evaluate(()=>{
   const trial={complete:true,selected:true,proposal:{name:'<script>defender</script>',to:[3,2],screened_shooters:[],suppressed_openings:[{
    route:'head_play_super_l',players:['<img src=x onerror=alert(1)>'],before:45,after:35}]},
    comparison:{score_before:[1,0],score_after:[2,0],utility_delta:9,qualified_before:null,qualified_after:null,metrics_delta:{saves:3,tackles:-2,energy_spent:4}}};
   const box=document.createElement('div');box.innerHTML=calculatorPreparationCounterplayTradeoffs({trials:[trial]},1)+
    calculatorFollowRefinementControl({human_side:1,follow:{scored:true,completed:1,formation:{counterplay:{trials:[trial]}}}});
   return {text:box.textContent,injected:box.querySelectorAll('script,img').length,
    legacy:calculatorPreparationCounterplayTradeoffs({trials:[{...trial,proposal:{...trial.proposal,suppressed_openings:undefined,screened_shooters:['Legacy shooter']}}]},0),
    unknown:calculatorPreparationCounterplayTradeoffs({trials:[{...trial,complete:false}]},0)};
  });
  assert.equal(boundary.injected,0);assert.match(boundary.text,/<script>defender<\/script> at J4/);
  assert.match(boundary.text,/<img src=x/);assert.match(boundary.text,/crosses and headed finishes/);
  assert.match(boundary.text,/saves \+3/);assert.match(boundary.text,/tackles -2/);assert.match(boundary.text,/energy used \+4/);
  assert.match(boundary.legacy,/Screening tradeoffs/);assert.match(boundary.legacy,/Legacy shooter/);
  assert.match(boundary.unknown,/Unscored/);assert.doesNotMatch(boundary.unknown,/Combined priority score|saves \+3/);
  assert.deepEqual(errors,[]);
  console.log(`PASS: ${rendered} actual tactical reports render named combinations and tradeoffs; unknowns, legacy screens, escaping, away orientation and 1050px layout pass.`);
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
