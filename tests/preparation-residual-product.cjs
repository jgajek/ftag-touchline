const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const crypto=require('crypto');
const prefix='residual-finishing-product-v1',clone=x=>JSON.parse(JSON.stringify(x));
(async()=>{
 const proof=JSON.parse(fs.readFileSync(`test-output/${prefix}-verification.json`,'utf8'));
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  for(const row of proof.rows){
   const r=JSON.parse(fs.readFileSync(`test-output/${row.output}`,'utf8')),live={...clone(r.state),source:'Verified product residual review fixture',notices:[]};
   const page=await browser.newPage({viewport:{width:1050,height:1000}}),errors=[],calls=[];let reviewed=0;
   page.on('pageerror',e=>errors.push(e.message));
   await page.exposeFunction('backendCall',async(name,args)=>{
    calls.push(name);if(name==='app_version')return 'test';if(name==='discover_saves')return [];
    if(name==='read_live_match')return clone(live);
    if(name==='advise_match_preparation'){
     assert.equal(args.followRefinement,'coordinated');assert.equal(args.healthCandidate,true);
     return clone(reviewed++?r.cached_coordinated:r.coordinated);
    }
    throw Error('Unexpected backend call '+name);
   });
   await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
   await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
   await page.waitForFunction(()=>typeof calculatorPreparationAttackTradeoffs==='function');
   await page.evaluate(async({live,advice})=>{
    calculateScene=()=>{};readCalculatorPenaltyAdvice=async()=>{};state.page='calculator';
    await applyCalculatorLive(live);calc.searchPriority='balanced';calc.preparation={result:advice};calc.panel='preparation';render();
   },{live,advice:r.broad});
   await page.locator('#calc-refine-coordinated').click();await page.waitForFunction(()=>!calc.searchBusy);
   const details=page.locator('.calc-finishing-comparisons');assert.equal(await details.count(),1);
   await details.locator('summary').click();const text=await details.textContent();
   const trial=r.coordinated.follow.formation.finishing_reserve.trial;
   for(const m of trial.proposal.members)assert(text.includes(m.name));
   const oldRemoved=r.coordinated.follow.formation.directed_attack.trial.proposal.removed;
   for(const id of oldRemoved.filter(id=>!trial.proposal.removed.includes(id))){
    const name=r.coordinated.follow.formation.finishing_reserve.incumbent.outcomes[0].metrics.players.find(p=>p.manage_id===id)?.name;
    if(name)assert(text.includes(name));
   }
   assert.match(text,/Proposed shape/);
   if(trial.selected)assert.match(text,/Selected setup/);else assert.doesNotMatch(text,/Selected setup/);
   assert.match(text,/best completed plan after coordinated review/);
   await details.screenshot({path:`test-output/${prefix}-ui-${row.case}.png`});
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   await page.locator('#calc-refine-coordinated').click();await page.waitForFunction(()=>!calc.searchBusy);
   assert(await page.evaluate(()=>calc.preparation.result.cache_hit));
   assert.equal(calls.filter(n=>n==='advise_match_preparation').length,2);
   assert(!calls.some(n=>/write_save|preview_edits|preview_player_action/.test(n)));assert.deepEqual(errors,[]);await page.close();
  }
  assert.equal(proof.rows.length,2);
  const evidence=`test-output/${prefix}-ui-verification.json`;assert(!fs.existsSync(evidence));
  fs.writeFileSync(evidence,JSON.stringify({contexts:2,frontend_sha256:crypto.createHash('sha256').update(fs.readFileSync('src/calculator-preparation.js')).digest('hex')}));
  console.log('PASS: two actual product review and cache flows, selected/rejected finishing tradeoffs, named participants and retained players, read-only commands and responsive layout.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
