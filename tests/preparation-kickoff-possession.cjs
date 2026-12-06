// Opening-carrier evidence in the actual renderer, including legacy responses.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1200,height:1000}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:async name=>name==='app_version'?'test':name==='discover_saves'?[]:Promise.reject(Error(name))}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.waitForFunction(()=>typeof calculatorPreparationKickoff==='function');
  const checks=await page.evaluate(()=>{
   const r={club:'Our club',opponent:'Their club',selected:{matchup:{kickoff_possession:{ours:true,manage_id:9,name:'Szymanski',class:'CD'}}},baseline:{matchup:{kickoff_possession:{ours:true,manage_id:8,name:'Fukuda',class:'SW'}}}};
   const box=document.createElement('div');box.innerHTML=calculatorPreparationKickoff(r);
   const own=box.textContent;
   r.selected.matchup.kickoff_possession={ours:false,manage_id:9,name:'Opponent carrier',class:'MF'};
   box.innerHTML=calculatorPreparationKickoff(r);const opponent=box.textContent;
   r.selected.matchup.kickoff_possession.name='<img src=x onerror=alert(1)>';
   box.innerHTML=calculatorPreparationKickoff(r);const escaped=box.textContent,injected=box.querySelectorAll('img,script').length;
   delete r.selected.matchup.kickoff_possession;const legacy=calculatorPreparationKickoff(r);
   r.selected.matchup.kickoff_possession={ours:true,name:'Unknown identity'};const unknown=calculatorPreparationKickoff(r);
   return {own,opponent,escaped,injected,legacy,unknown};
  });
  assert.match(checks.own,/Opening ball: Szymanski \(CD\) · Our club/);
  assert.match(checks.own,/Comparison setup: Fukuda \(SW\)/);
  assert.match(checks.opponent,/Opponent carrier \(MF\) · Their club/);
  assert.equal(checks.injected,0);assert.match(checks.escaped,/<img src=x/);
  assert.equal(checks.legacy,'');assert.equal(checks.unknown,'');
  // Full layout uses retained real advice plus the new backend audit payload.
  // These are display checks, not a fresh product optimization result.
  const saved=JSON.parse(fs.readFileSync('test-output/fresh-oriented-v1-league_home-result.json','utf8'));
  const native=JSON.parse(fs.readFileSync('test-output/kickoff-possession-v1-metadata-result.json','utf8')).plans;
  const advice=saved.advice;
  advice.selected.matchup??={};advice.selected.matchup.kickoff_possession=native.find(p=>p.label==='proposal-1').kickoff_possession;
  if(advice.baseline){advice.baseline.matchup??={};advice.baseline.matchup.kickoff_possession=native.find(p=>p.label==='incumbent').kickoff_possession;}
  await page.evaluate(async ({advice,capture})=>{
   calculateScene=()=>{};readCalculatorPenaltyAdvice=async()=>{};state.page='calculator';
   await applyCalculatorLive({...capture,source:'Retained virtual renderer fixture',notices:[]});
   calc.preparation={result:advice};calc.panel='preparation';render();
  },{advice,capture:saved.state});
  const paragraph=page.locator('.calc-preparation-kickoff');assert.equal(await paragraph.count(),1);
  await paragraph.scrollIntoViewIfNeeded();assert(await paragraph.isVisible());
  const box=await paragraph.boundingBox();assert(box&&box.width>100);
  const screenshot=`test-output/${process.env.KICKOFF_UI_PREFIX||'kickoff-possession-v1'}-ui.png`;assert(!fs.existsSync(screenshot));
  await page.screenshot({path:screenshot});assert.deepEqual(errors,[]);
  console.log('PASS: named opening carrier and changed setup render; opponent, escaping, missing-data and full-layout contracts pass.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
