// Actual AI attempts must stay distinct from latent formation threats.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const prefix=process.env.OPPONENT_OBSERVATION_UI_PREFIX||'opponent-observation-v1-ui';
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1050,height:1000}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:async name=>name==='app_version'?'test':name==='discover_saves'?[]:Promise.reject(Error(name))}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.waitForFunction(()=>typeof calculatorPreparationOpponentActions==='function');
  const r=JSON.parse(fs.readFileSync('test-output/opponent-observation-v1-product-result.json','utf8'));
  const profile=r.advice.follow.formation.counterplay.observed_opponent;
  assert.equal(profile.attempts.cross||0,0);
  await page.evaluate(async r=>{calculateScene=()=>{};readCalculatorPenaltyAdvice=async()=>{};state.page='calculator';await applyCalculatorLive({...r.state,source:'Verified observational advisor fixture',notices:[]});calc.preparation={result:r.advice};calc.panel='preparation';render();},r);
  const details=page.locator('.calc-opponent-observed');assert.equal(await details.count(),1);
  await details.locator('summary').click();
  const text=await details.textContent();assert.match(text,/AI play before tactical changes/);
  assert.match(text,/Most frequent attacking actions/);assert.match(text,/lofted passes 5/);assert.match(text,/not counts of successful attacks/);
  assert.match(text,/Changing formation can change/);
  assert.match(await page.locator('.calc-formation-matchup').textContent(),/crosses and headed finishes/);
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
  const image=`test-output/${prefix}.png`;assert(!fs.existsSync(image));await details.screenshot({path:image});
  const boundary=await page.evaluate(()=>{
   const p={logical_team:1,attempts:{precision:7,cross:2,tackle:8,penalty_aim:3,'<img src=x>':9}};
   const box=document.createElement('div');box.innerHTML=calculatorPreparationOpponentActions({observed_opponent:p});
   return {text:box.textContent,injected:box.querySelectorAll('script,img').length,
    wrongTeam:calculatorPreparationOpponentActions({observed_opponent:{...p,logical_team:0}}),
    missing:calculatorPreparationOpponentActions({}),empty:calculatorPreparationOpponentActions({observed_opponent:{logical_team:1,attempts:{}}})};
  });
  assert.equal(boundary.injected,0);assert.match(boundary.text,/precision shots 7/);assert.match(boundary.text,/crossing attempts 2/);
  assert.doesNotMatch(boundary.text,/tackle|penalty_aim|<img/);assert.equal(boundary.wrongTeam,'');assert.equal(boundary.missing,'');
  assert.match(boundary.empty,/No listed attacking actions/);assert.deepEqual(errors,[]);
  console.log('PASS: the actual completed incumbent profile renders separately from latent heading threats; attempts, controller identity, legacy absence, empty profiles, escaping and 1050px layout pass.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
