// A real selected formation+tactic plan must explain both benefits and losses.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
(async()=>{
 const prototype=process.argv.includes('--prototype');
 const source=process.argv[2]||'test-output/coordinated-tactics-production-v1-public.json';
 const result=JSON.parse(fs.readFileSync(source,'utf8'));
 const advice=result.advice.find(a=>a.follow?.mode==='coordinated'&&a.selected.strategy.policy.possession_exit_review);
 assert(advice,'A complete actual combined plan is required');
 assert(advice.follow.wing_kickoff.trials.some(t=>t.complete&&!t.selected));
 assert(advice.follow.possession_exit.trials.some(t=>t.complete&&t.selected));
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1050,height:1000}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:async n=>n==='discover_saves'?[]:'test'}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.waitForFunction(()=>typeof calculatorPreparationWingKickoffReview==='function');
  if(prototype)for(const name of ['calculator-preparation.js','calculator-preparation-wing.js'])
   await page.addScriptTag({path:path.resolve('research/experiments/normal-season/coordinated-tactics-v1/ui-prototype',name)});
  await page.evaluate(r=>{
   calc.searchBusy=false;const mount=document.createElement('main');mount.id='combined-proof';mount.style.cssText='width:min(100%,1000px);margin:auto';
   mount.innerHTML=calculatorPreparationResult(r);document.body.replaceChildren(mount);
   for(const details of mount.querySelectorAll('.calc-wing-kickoff-comparisons,.calc-possession-comparisons'))details.open=true;
  },advice);
  const wing=await page.locator('.calc-wing-kickoff-comparisons').textContent();
  for(const phrase of ['Paired positions retained with the selected tactics','Placement-only combined value','Takac','Pietraszkiewicz'])assert(wing.includes(phrase),phrase);
  assert.doesNotMatch(wing,/Alternative not selected|Selected paired setup/);
  const tactic=await page.locator('.calc-possession-comparisons').textContent();
  for(const phrase of ['Selected after a full-match comparison','goals 1 → 3','goals conceded 1 → 3','assists 1 → 3',
   'positional XP 109 → 89','energy used 102 → 118','opponent shots 3 → 5'])assert(tactic.includes(phrase),phrase);
  assert.equal(await page.locator('.calc-preparation-lineup li').count(),11);
  assert(await page.locator('#calc-follow-match-plan').isEnabled());
  for(const width of [1050,600]){
   await page.setViewportSize({width,height:1000});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
  }
  const guards=await page.evaluate(r=>{
   const old=structuredClone(r);old.follow.reused_plan=true;
   const unknown=structuredClone(r);for(const k of ['wing_kickoff','possession_exit'])
    Object.assign(unknown.follow[k].trials[0],{complete:false,selected:true,utility:999999});
   return {inherited:calculatorPreparationWingKickoffReview(old)+calculatorPreparationPossessionReview(old),
    unknown:calculatorPreparationWingKickoffReview(unknown)+calculatorPreparationPossessionReview(unknown)};
  },advice);
  assert.doesNotMatch(guards.inherited,/Selected after a full-match comparison|Paired positions retained|energy used 102/);
  assert.doesNotMatch(guards.unknown,/999999|999,999|Selected after a full-match comparison|Paired positions retained/);
  await page.setViewportSize({width:1050,height:1000});
  await page.evaluate(()=>{
   const box=document.createElement('main');box.style.cssText='width:680px;max-width:100%;padding:16px;box-sizing:border-box';box.id='combined-cards';
   for(const node of document.querySelectorAll('.calc-wing-kickoff-comparisons,.calc-possession-comparisons'))box.append(node.cloneNode(true));
   document.body.replaceChildren(box);
  });
  await page.locator('#combined-cards').screenshot({path:`test-output/coordinated-tactic-ui-${prototype?'prototype':'production'}-v1.png`});
  assert.deepEqual(errors,[]);
  console.log('PASS: actual combined plan retains named paired positions, labels placement-only value separately, shows all goal/assist/energy/XP/opponent-shot changes, preserves XI/Follow and two widths, suppresses inherited/unknown claims.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
