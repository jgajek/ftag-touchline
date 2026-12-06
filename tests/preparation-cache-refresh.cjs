// Render actual independently replayed cached/learned-plan advice. This checks
// presentation contracts only; the native workflow harness proves outcomes.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const fixtures=[];
  for(const version of ['v2','v3']){
   const verification=`test-output/follow-context-cache-${version}-verification.json`;
   if(!fs.existsSync(verification))continue;
   for(const row of read(verification).rows.filter(r=>r.arm==='refresh'&&r.known)){
    const result=read(`test-output/follow-context-cache-${version}-${row.case}-refresh.json`);
    for(const advice of result.advice.slice(version==='v2'?-1:-2))fixtures.push({name:`${version}-${row.case}-${advice.priority}`,advice});
   }
  }
  assert(fixtures.length>=2);
  for(const {name,advice} of fixtures){
   const page=await browser.newPage({viewport:{width:1050,height:1000}}),errors=[];
   page.on('pageerror',e=>errors.push(e.message));
   await page.addInitScript(()=>window.__TAURI__={core:{invoke:async n=>n==='discover_saves'?[]:'test'}});
   await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
   await page.waitForFunction(()=>typeof calculatorPreparationResult==='function');
   await page.evaluate(r=>{
    calc.searchBusy=false;const mount=document.createElement('main');mount.id='cache-proof';
    mount.style.cssText='width:100%;max-width:1000px';mount.innerHTML=calculatorPreparationResult(r);
    document.body.replaceChildren(mount);
   },advice);
   const box=page.locator('#cache-proof');
   assert.equal(await box.locator('.calc-preparation-lineup li').count(),advice.lineup.length,name);
   for(const player of advice.lineup)assert((await box.locator('.calc-preparation-lineup').textContent()).includes(player.name),name);
   assert(await box.locator('#calc-follow-match-plan').isEnabled(),name);
   const text=await box.textContent();assert.doesNotMatch(text,/NaN|undefined|priority_transfer|estimated_utility/,name);
   if(advice.follow.reused_plan)assert.match(text,/Kept a better plan found in an earlier refinement/,name);
   assert.match(text,new RegExp(`${advice.follow.completed} completed plans`),name);
   for(const metric of ['Simulated result','Goals','Assists','Saves','Tackles','Positional XP','Energy used','Red cards','Opponent shots'])
    assert(await box.getByRole('rowheader',{name:metric,exact:true}).isVisible(),name);
   for(const width of [1050,1440]){
    await page.setViewportSize({width,height:1000});
    assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2),name);
   }
   assert.deepEqual(errors,[],name);await page.close();
  }
  console.log(`PASS: ${fixtures.length} real cached/learned-plan reports render named lineups, objective metrics, retained-plan status and follow controls at two widths.`);
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
