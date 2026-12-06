const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const prefix='coordinated-review-v1',clone=x=>JSON.parse(JSON.stringify(x));
const pilot=process.argv.includes('--pilot');
(async()=>{
 const proof=pilot?{rows:fs.readdirSync('test-output').filter(n=>n.startsWith(prefix+'-')&&n.endsWith('-verified.json')).map(n=>JSON.parse(fs.readFileSync('test-output/'+n,'utf8')))}:JSON.parse(fs.readFileSync(`test-output/${prefix}-verification.json`,'utf8'));
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  let rendered=0;const priorities=new Set();
  for(const row of proof.rows){
   if(row.status!=='verified')continue;
   const r=JSON.parse(fs.readFileSync(`test-output/${row.output}`,'utf8'));
   const request=JSON.parse(fs.readFileSync(`test-output/${prefix}-${row.case}-request.json`,'utf8'));
   priorities.add(request.priority);
   const live={...clone(r.state),source:'Recorded coordinated-review rendering fixture',notices:[]};
   const page=await browser.newPage({viewport:{width:1050,height:1000}}),errors=[],calls=[];
   page.on('pageerror',e=>errors.push(e.message));
   await page.exposeFunction('backendCall',async(name,args)=>{
    calls.push(name);
    if(name==='app_version')return 'test';if(name==='discover_saves')return [];
    if(name==='read_live_match')return clone(live);
    if(name==='advise_match_preparation'){
     assert.equal(args.followRefinement,'coordinated');assert.equal(args.priority,request.priority);
     assert.equal(args.healthCandidate,true);return clone(r.coordinated);
    }
    throw Error('Unexpected backend call: '+name);
   });
   await page.addInitScript(()=>window.__TAURI__={core:{invoke:(name,args)=>window.backendCall(name,args)}});
   await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
   await page.waitForFunction(()=>typeof calculatorPreparationAttackTradeoffs==='function');
   await page.evaluate(async({live,advice,priority})=>{
    calculateScene=()=>{};readCalculatorPenaltyAdvice=async()=>{};state.page='calculator';
    await applyCalculatorLive(live);calc.searchPriority=priority;calc.preparation={result:advice};calc.panel='preparation';render();
   },{live,advice:r.broad,priority:request.priority});
   assert(await page.locator('#calc-refine-coordinated').isEnabled());
   await page.locator('#calc-refine-coordinated').click();await page.waitForFunction(()=>!calc.searchBusy);
   assert.equal(await page.evaluate(()=>calc.preparation.result.follow.mode),'coordinated');
   assert.equal(calls.filter(n=>n==='advise_match_preparation').length,1);
   const t=r.coordinated.follow.formation?.directed_attack?.trial;
   if(t){
    const details=page.locator('.calc-attack-comparisons');assert.equal(await details.count(),1);await details.locator('summary').click();
    const text=await details.textContent();for(const m of t.proposal.members)assert(text.includes(m.name));
    if(!t.comparison){assert.match(text,/Unscored/);assert.doesNotMatch(text,/Combined priority score/);}
    if(t.selected&&!r.coordinated.follow.reused_plan)assert.match(text,/Selected setup/);
    await details.screenshot({path:`test-output/${prefix}-ui-${pilot?'pilot-':''}${row.case}.png`});
   }
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   if(rendered===0)await page.screenshot({path:`test-output/${prefix}-page-${pilot?'pilot-':''}${row.case}.png`,fullPage:true});
   assert(!calls.some(n=>/write_save|preview_edits|preview_player_action/.test(n)));
   assert.deepEqual(errors,[]);rendered++;await page.close();
  }
  assert(rendered>=(pilot?1:4),'Exercise actual advisor reports across priorities');
  if(!pilot)assert.deepEqual([...priorities].sort(),['balanced','energy','positional_xp','win']);
  const page=await browser.newPage();await page.addInitScript(()=>window.__TAURI__={core:{invoke:async n=>n==='discover_saves'?[]:'test'}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  const boundary=await page.evaluate(()=>{
   const review={trial:{selected:true,proposal:{route:'flank_run_l',members:[{name:'<img src=x onerror=alert(1)>',to:[1,8],from:null}],shape_before:[1,5,2,3],shape_after:[1,5,1,4]},
    comparison:{score_before:[1,1],score_after:[2,0],utility_delta:2.4,qualified_before:true,qualified_after:true,metrics_delta:{positional_xp:-49,energy_spent:17,opponent_shots:1}}}};
   const box=document.createElement('div');box.innerHTML=calculatorPreparationAttackTradeoffs(review,1);
   const retained=calculatorPreparationAttackTradeoffs(review,1,true);
   const unscored=calculatorPreparationAttackTradeoffs({...review,trial:{...review.trial,comparison:null}},1);
   const missing=calculatorFollowRefinementControl({human_side:0});
   return {text:box.textContent,injected:box.querySelectorAll('img,script').length,retained,unscored,disabled:missing.includes('id="calc-refine-coordinated" disabled')};
  });
  assert.equal(boundary.injected,0);assert.match(boundary.text,/<img src=x/);assert.match(boundary.text,/positional XP -49/);assert.match(boundary.text,/energy used \+17/);
  assert.doesNotMatch(boundary.retained,/Selected setup/);assert.match(boundary.unscored,/Unscored/);assert.doesNotMatch(boundary.unscored,/Combined priority score/);assert(boundary.disabled);
  await page.close();console.log(`PASS: ${rendered} actual coordinated review flows (${pilot?'pilot subset':'all priorities'}), named/escaped tradeoffs, home/away, cache inheritance, unknown results, read-only commands and responsive layout.`);
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
