// Render the completed public proposal and its actual competing objective costs.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
(async()=>{
 const result=JSON.parse(fs.readFileSync(process.argv[2]||'test-output/wing-kickoff-production-v1-public.json','utf8'));
 const advice=result.advice.find(a=>a.follow?.wing_kickoff?.trials.some(t=>t.complete&&t.selected));
 assert(advice,'The actual public advisor must select a completed paired proposal');
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1050,height:950}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:async n=>n==='discover_saves'?[]:'test'}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.waitForFunction(()=>typeof calculatorPreparationWingKickoffReview==='function');
  await page.evaluate(r=>{
   calc.searchBusy=false;const mount=document.createElement('main');mount.id='wing-proof';mount.style.cssText='width:min(100%,1000px);margin:auto';
   mount.innerHTML=calculatorPreparationResult(r);document.body.replaceChildren(mount);
   mount.querySelector('.calc-wing-kickoff-comparisons').open=true;
  },advice);
  const text=await page.locator('.calc-wing-kickoff-comparisons').textContent();
  for(const phrase of ['Selected paired setup','Takac','Pietraszkiewicz','energy used 117 → 102','opponent shots 6 → 3','positional XP 117 → 109','tackles 6 → 3'])assert(text.includes(phrase),phrase);
  assert.equal(await page.locator('.calc-preparation-lineup li').count(),11);
  assert(await page.locator('#calc-follow-match-plan').isEnabled());
  for(const width of [1050,600]){
   await page.setViewportSize({width,height:950});
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
  }
  await page.setViewportSize({width:1050,height:950});
  await page.locator('.calc-wing-kickoff-comparisons').screenshot({path:'test-output/wing-kickoff-production-v1-ui.png'});
  const guards=await page.evaluate(r=>{
   const inherited=structuredClone(r);inherited.follow.reused_plan=true;
   const unknown=structuredClone(r);Object.assign(unknown.follow.wing_kickoff.trials[0],{complete:false,selected:true,utility:999999});
   return {inherited:calculatorPreparationWingKickoffReview(inherited),unknown:calculatorPreparationWingKickoffReview(unknown),legacy:calculatorPreparationWingKickoffReview({})};
  },advice);
  assert.doesNotMatch(guards.inherited,/Selected paired setup|energy used 117/);
  assert.match(guards.unknown,/unscored/);assert.doesNotMatch(guards.unknown,/999999|999,999|Selected paired setup/);
  assert.equal(guards.legacy,'');assert.deepEqual(errors,[]);
  console.log('PASS: actual selected named wing setup, resource/XP/tackle tradeoffs, full XI and Follow control, two widths, inherited/unknown report guards.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
